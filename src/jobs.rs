//! The things the page asks for that take time: Spotify's Web API and playback.
use crate::app::{wide, Msg};
use crate::engine::Order;
use crate::web::{self, disk, Web};
use lucid::*;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tao::event_loop::EventLoopProxy;
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

/// True while the browser sign-in is open, so an update does not restart the app under it.
pub(crate) static SIGNING_IN: AtomicBool = AtomicBool::new(false);
/// How many sign-ins are still winding up; `SIGNING_IN` follows it.
static SIGN_INS: Mutex<u32> = Mutex::new(0);

/// Hands out numbers, so that only the newest request of a kind still counts.
struct Newest(AtomicU64);
impl Newest {
    const fn new() -> Newest { Newest(AtomicU64::new(0)) }
    fn next(&self) -> u64 { self.0.fetch_add(1, Ordering::SeqCst) + 1 }
    fn is(&self, n: u64) -> bool { self.0.load(Ordering::SeqCst) == n }
}
static ACCOUNT: Newest = Newest::new();
static CLICK: Newest = Newest::new();
static ATTEMPT: Newest = Newest::new();
static HEART: Newest = Newest::new();

/// One song is started at a time, and one heart changed at a time.
static PLAYING: Mutex<()> = Mutex::new(());
static HEARTS: Mutex<()> = Mutex::new(());
/// The newest heart click per song that Spotify has not answered yet.
static WANTED: Mutex<Option<HashMap<String, u64>>> = Mutex::new(None);

fn wanted(uri: &str) -> Option<u64> { WANTED.lock().unwrap().as_ref().and_then(|w| w.get(uri).copied()) }

/// Shows a page in the user's browser.
fn open(page: &str) {
    unsafe { ShellExecuteW(std::ptr::null_mut(), wide("open").as_ptr(), wide(page).as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL as i32); }
}

/// Asks the web for things off the window's thread.
#[derive(Clone)]
pub(crate) struct Jobs {
    pub(crate) web: Arc<Mutex<Option<Arc<Web>>>>,
    pub(crate) proxy: EventLoopProxy<Msg>,
    pub(crate) engine: Sender<Order>,
    pub(crate) latest: Arc<AtomicU64>,
}

impl Jobs {
    fn say(&self, v: Value) { let _ = self.proxy.send_event(Msg::Page(v)); }
    fn web(&self) -> Option<Arc<Web>> { self.web.lock().unwrap().clone() }
    fn toast(&self, text: impl std::fmt::Display) { self.say(json!({"type":"toast","text":text.to_string()})); }
    pub(crate) fn engine(&self, v: Value) { let _ = self.engine.send(Order::Say(v)); }

    /// Tells the user what went wrong, and drops a sign-in Spotify no longer takes.
    fn failed(&self, web: &Arc<Web>, e: &Fail) {
        if *e == Fail::Cancelled { return; }
        if *e == Fail::SignedOut {
            let mut now = self.web.lock().unwrap();
            // Several requests can find out at once, and a new sign-in may already be in.
            if !now.as_ref().is_some_and(|w| Arc::ptr_eq(w, web)) { return; }
            *now = None;
            drop(now);
            ACCOUNT.next();
            disk::forget();
            self.say(json!({"type":"account","state":"none"}));
        }
        self.toast(e);
    }

    /// What the window needs to know to ask for a Client ID. The engine says by itself when it has no key.
    fn setup(&self) { self.say(json!({"type":"setup","client":web::client(),"redirect":REDIRECT})); }

    /// Nobody is signed in any more, whoever it was.
    fn signed_out(&self) {
        *self.web.lock().unwrap() = None;
        ACCOUNT.next();
        self.say(json!({"type":"account","state":"none"}));
    }

    /// Takes the Client ID the user entered and goes straight on to signing in.
    fn client(&self, mine: u64, id: &str) {
        let Some(id) = client_id(id) else { return self.toast("A Client ID is 32 letters and digits. Spotify shows it in your app's settings.") };
        match web::set_client(&id) {
            Ok(changed) => if changed { self.signed_out(); },
            Err(e) => return self.toast(e),
        }
        self.setup();
        self.sign_in(mine);
    }

    fn disconnect(&self) {
        let gone = web::forget();
        self.signed_out();
        self.toast(match gone { Ok(()) => "Disconnected. Your sign-in and the saved lists are deleted.".to_string(), Err(e) => e.to_string() });
    }

    /// The key goes to the engine and nowhere else.
    fn key(&self, key: &str) {
        match api_key(key) {
            Some(k) => { let _ = self.engine.send(Order::Key(k.to_string())); }
            None => self.toast("That is not an API key. It is one piece, without spaces."),
        }
    }

    /// Shows the saved account and library, then keeps asking until Spotify has given the current ones.
    fn account(&self) {
        let mine = ACCOUNT.next();
        self.setup();
        let Some(web) = self.web() else { disk::forget(); return self.say(json!({"type":"account","state":"none"})) };
        let (mut account, mut library) = (Value::Null, Value::Null);
        if let Some(mut saved) = disk::load("library").filter(|s| s["account"]["me"].is_object() && s["library"]["playlists"].is_array()) {
            (account, library) = (saved["account"].take(), saved["library"].take());
            self.say(account.clone());
            self.say(json!({"type":"library","library":library}));
        }
        let mut tries = 0;
        while let Err(e) = self.refresh(mine, &web, &mut account, &mut library) {
            if !ACCOUNT.is(mine) { return; }
            if tries == 0 || !e.temporary() { self.failed(&web, &e); }
            if e == Fail::SignedOut { return; }
            if !e.temporary() {
                if account.is_null() { self.say(json!({"type":"account","state":"ok"})); }
                return;
            }
            // Sent again once it works, which makes the page reload the list that failed meanwhile.
            account = Value::Null;
            std::thread::sleep(Duration::from_secs(e.wait(tries)));
            if !ACCOUNT.is(mine) { return; }
            tries += 1;
        }
    }

    /// `account` and `library` are what the page shows now.
    fn refresh(&self, mine: u64, web: &Web, account: &mut Value, library: &mut Value) -> Result<(), Fail> {
        let state = if web.outdated()? { "old" } else { "ok" };
        let now = json!({"type":"account","state":state,"me":web.me()?});
        if !ACCOUNT.is(mine) { return Err(Fail::Cancelled); }
        if disk::load("library").is_some_and(|s| s["account"]["me"]["id"] != now["me"]["id"]) { disk::forget(); }
        if *account != now { self.say(now.clone()); *account = now; }
        let now = web.library()?;
        if !ACCOUNT.is(mine) { return Err(Fail::Cancelled); }
        if *library != now { self.say(json!({"type":"library","library":now})); *library = now; }
        disk::save("library", &json!({"account":account,"library":library}));
        Ok(())
    }

    /// `mine` is the newest number of `latest` unless another list was picked since, which stops this one.
    fn tracks(&self, mine: u64, key: &str, kind: &str, uri: &str) {
        let Some(web) = self.web() else { return };
        let current = || self.latest.load(Ordering::SeqCst) == mine;
        let mut first = true;
        let mut show = |songs: Vec<Value>| {
            if current() { self.say(json!({"type":"tracks","key":key,"songs":songs,"first":std::mem::take(&mut first),"done":false})); }
            current()
        };
        let result = if kind == "Liked" { self.liked_songs(&web, &mut show) } else { web.tracks(kind, uri, &mut show).map(|_| None) };
        if !current() { return; }
        let (songs, error) = match result {
            // A whole new list replaces the saved one on screen.
            Ok(Some(all)) => { first = true; (all, None) }
            Ok(None) => (Vec::new(), None),
            Err(e) => (Vec::new(), Some(e)),
        };
        // A list cut off half way stays "not done", so opening it again loads it properly.
        let done = matches!(error, None | Some(Fail::Cut(_)));
        let text = error.as_ref().map(|e| e.to_string()).unwrap_or_default();
        self.say(json!({"type":"tracks","key":key,"songs":songs,"first":first,"done":done,"error":text}));
        if error == Some(Fail::SignedOut) { self.failed(&web, &Fail::SignedOut); }
    }

    /// Shows the saved Liked Songs at once. If they changed since, returns the whole new list when it is in.
    fn liked_songs(&self, web: &Arc<Web>, show: &mut dyn FnMut(Vec<Value>) -> bool) -> Result<Option<Vec<Value>>, Fail> {
        let mut saved = disk::load("liked");
        let old = saved.as_mut().map(|s| s["songs"].take()).and_then(|s| match s { Value::Array(a) => Some(a), _ => None });
        if let Some(old) = &old { if !show(old.clone()) { return Err(Fail::Cancelled); } }
        let owner = web.me()?["id"].clone();
        let (top, total, more) = web.liked_top()?;
        let keep = |songs: &[Value], cut: bool| {
            // Not if the user signed out or changed account while it was loading.
            if self.web().is_some_and(|w| Arc::ptr_eq(&w, web)) { disk::save("liked", &json!({"id":owner,"total":total,"cut":cut,"songs":songs})); }
        };
        if let (Some(s), Some(old)) = (&saved, &old) {
            if s["id"] == owner && s["cut"] != true {
                if let Some(songs) = merge_liked(old, s["total"].as_u64().unwrap_or(u64::MAX), &top, total) {
                    if songs.len() == old.len() { return Ok(None); }
                    keep(&songs, false);
                    return Ok(Some(songs));
                }
            }
        }
        let streaming = old.is_none();
        if streaming && !show(top.clone()) { return Err(Fail::Cancelled); }
        let mut all = top;
        let mut stopped = false;
        if more {
            let result = web.liked_rest(&mut |songs| {
                // Until the list is whole the saved one stays up; an empty message only asks whether to go on.
                all.extend(songs.iter().cloned());
                stopped = !show(if streaming { songs } else { Vec::new() });
                !stopped
            });
            if stopped { return Err(Fail::Cancelled); }
            if let Err(e) = result {
                if matches!(e, Fail::Cut(_)) { keep(&all, true); }
                return Err(e);
            }
        }
        keep(&all, false);
        Ok(if streaming { None } else { Some(all) })
    }

    fn search(&self, key: &str, q: &str) {
        let Some(web) = self.web() else { return };
        let (songs, error) = match web.search(q) {
            Ok(s) => (s, String::new()),
            Err(e) => { if e == Fail::SignedOut { self.failed(&web, &e); } (Vec::new(), e.to_string()) }
        };
        self.say(json!({"type":"tracks","key":key,"songs":songs,"first":true,"done":true,"error":error}));
    }

    /// Plays one song and lets its list carry on. Without the Web API only that song plays: the engine's one
    /// way of lining more up is the manual queue, which stays in front of every list until it has played out.
    /// Clicks wait for the one before them, and only the newest of those waiting is played.
    fn play(&self, mine: u64, context: Option<&str>, track: Option<&str>, uris: &[String]) {
        let _turn = PLAYING.lock().unwrap();
        let current = || CLICK.is(mine);
        if !current() { return; }
        // Becoming the active device first, so a click works even after the phone took over.
        self.engine(json!({"command":"activate"}));
        let Some(track) = track else {
            if let Some(c) = context { self.engine(json!({"command":"play","uri":c})); }
            return;
        };
        let mut why = None;
        if let Some(web) = self.web() {
            match web.play(&play_bodies(context, track, uris), &current) {
                Ok(()) => return,
                Err(Fail::SignedOut) => self.failed(&web, &Fail::SignedOut),
                Err(e) => why = Some(if web.outdated() == Ok(true) { "Press Reconnect Spotify in your library to play on through a list.".to_string() } else { e.to_string() }),
            }
        }
        if !current() { return; }
        self.engine(json!({"command":"play","uri":track}));
        if let Some(text) = why { self.toast(text); }
    }

    /// Whether a song is liked, unless the user is changing just that.
    fn liked(&self, uri: &str) {
        let Some(web) = self.web() else { return };
        let _turn = HEARTS.lock().unwrap();
        let answer = web.liked(uri);
        if wanted(uri).is_some() { return; }
        match answer {
            Ok(on) => self.say(json!({"type":"liked","uri":uri,"on":on})),
            Err(e) => if e == Fail::SignedOut { self.failed(&web, &e); },
        }
    }

    /// Clicks on one song's heart: only the newest counts, and the page then hears how it really ended.
    fn like(&self, mine: u64, uri: &str, on: bool) {
        let _turn = HEARTS.lock().unwrap();
        if wanted(uri) != Some(mine) { return; }
        let Some(web) = self.web() else {
            if let Some(w) = WANTED.lock().unwrap().as_mut() { w.remove(uri); }
            return;
        };
        let result = web.like(uri, on);
        let real = match &result { Ok(()) => on, Err(_) => web.liked(uri).unwrap_or(!on) };
        if result.is_ok() && !on { self.unsave(uri); }
        if let Err(e) = &result { self.failed(&web, e); }
        let mut waiting = WANTED.lock().unwrap();
        let Some(waiting) = waiting.as_mut() else { return };
        // A newer click will send its own answer.
        if waiting.get(uri) != Some(&mine) { return; }
        waiting.remove(uri);
        self.say(json!({"type":"liked","uri":uri,"on":real}));
    }

    /// Takes a song out of the saved Liked Songs, so the next look needs one page and not all of them.
    fn unsave(&self, uri: &str) {
        let Some(mut saved) = disk::load("liked") else { return };
        let total = saved["total"].as_u64().unwrap_or(0);
        let Some(songs) = saved["songs"].as_array_mut() else { return };
        let before = songs.len();
        songs.retain(|s| s["uri"] != uri);
        if songs.len() + 1 == before { saved["total"] = json!(total.saturating_sub(1)); disk::save("liked", &saved); }
    }

    fn sign_in(&self, mine: u64) {
        let count = |by: i32| { let mut n = SIGN_INS.lock().unwrap(); *n = n.saturating_add_signed(by); SIGNING_IN.store(*n > 0, Ordering::SeqCst); };
        count(1);
        let result = Web::sign_in(open, &|| ATTEMPT.is(mine));
        match result {
            Ok(web) => {
                // An attempt started in the last moment is no longer needed.
                ATTEMPT.next();
                let web = Arc::new(web);
                // It may be someone else now.
                disk::forget();
                *self.web.lock().unwrap() = Some(web.clone());
                count(-1);
                if let Some(t) = web.trouble() { self.toast(t); }
                self.account();
            }
            Err(e) => {
                count(-1);
                if e != Fail::Cancelled { self.toast(e); }
            }
        }
    }

    /// One message from the page.
    pub(crate) fn run(&self, v: Value) {
        let jobs = self.clone();
        // Numbered here, in the order the user clicked; the threads may start in another.
        let mine = match v["do"].as_str().unwrap_or_default() {
            "tracks" => self.latest.fetch_add(1, Ordering::SeqCst) + 1,
            "play" => CLICK.next(),
            // Each of these ends a sign-in that is still waiting in the browser.
            "signin" | "client" | "disconnect" => ATTEMPT.next(),
            "like" => {
                let n = HEART.next();
                WANTED.lock().unwrap().get_or_insert_default().insert(v["uri"].as_str().unwrap_or_default().to_string(), n);
                n
            }
            _ => 0,
        };
        std::thread::spawn(move || {
            let s = |k: &str| v[k].as_str().unwrap_or_default();
            match s("do") {
                "library" => jobs.account(),
                "tracks" => jobs.tracks(mine, s("key"), s("kind"), s("uri")),
                "search" => jobs.search(s("key"), s("q")),
                "liked" => jobs.liked(s("uri")),
                "like" => jobs.like(mine, s("uri"), v["on"] == true),
                "play" => {
                    let uris: Vec<String> = v["uris"].as_array().into_iter().flatten().filter_map(|u| u.as_str().map(str::to_string)).collect();
                    jobs.play(mine, v["context"].as_str(), v["track"].as_str(), &uris);
                }
                "signin" => jobs.sign_in(mine),
                "client" => jobs.client(mine, s("id")),
                "disconnect" => jobs.disconnect(),
                "key" => jobs.key(s("key")),
                "open" => if let Some(page) = address(s("what"), s("uri")) { open(&page); },
                _ => {}
            }
            if let Some(t) = jobs.web().and_then(|w| w.trouble()) { jobs.toast(t); }
        });
    }
}
