//! One conversation with the engine over its WebSocket, and what it leaves for the page to show.
//! Nothing in here needs Windows, so all of it is tested on the Mac.
use crate::{now_ms, Player};
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tungstenite::protocol::Role;
use tungstenite::{Message, WebSocket};

pub struct Shared {
    pub player: Player,
    pub trouble: String,
    /// True until the engine has answered for the first time, so the page does not ask for setup too early.
    pub starting: bool,
    /// The engine will not start before the user has given it an API key.
    pub no_key: bool,
    /// This device's volume, and since when it still has to be saved.
    pub volume: Option<u32>,
    unsaved: Option<Instant>,
    /// The engine says "signed out" until its saved sign-in is through; it only counts from here on.
    signed_out_at: Option<Instant>,
    /// `trouble` is a refused command, shown until then.
    error_until: Option<Instant>,
    /// `trouble` is a refused sign-in, shown until one works.
    refused: bool,
    /// When we last asked something ourselves: a refusal right after it is not the user's business.
    asked: Option<Instant>,
}

impl Default for Shared {
    fn default() -> Shared {
        Shared { player: Player::default(), trouble: String::new(), starting: true, no_key: false, volume: None, unsaved: None, signed_out_at: None, error_until: None, refused: false, asked: None }
    }
}

const SAVE_AFTER: Duration = Duration::from_millis(600);
const SHOW_ERROR: Duration = Duration::from_secs(6);

impl Shared {
    /// Something is wrong with the engine itself. The song stays on screen, paused.
    pub fn stopped(&mut self, trouble: &str) {
        self.player.pause(now_ms());
        self.trouble = trouble.to_string();
        self.error_until = None;
        self.signed_out_at = None;
        self.refused = false;
    }

    /// Spotify did not let the engine in, and the engine suspects its API key. It goes on running and waits for the next try.
    pub fn refused(&mut self) {
        // While it is signed in, this is only the network coming back.
        if self.player.logged_in && self.signed_out_at.is_none() { return; }
        self.trouble = "Spotify turned the sign-in down. Make sure the API key is right.".into();
        self.error_until = None;
        self.refused = true;
    }

    /// When `tidy` next has something to do.
    fn next(&self) -> Option<Instant> {
        [self.unsaved.map(|t| t + SAVE_AFTER), self.signed_out_at, self.error_until].into_iter().flatten().min()
    }

    /// Does what has come due. Returns whether the page should hear of it, and a volume to save.
    fn tidy(&mut self, now: Instant) -> (bool, Option<u32>) {
        let mut tell = false;
        if self.signed_out_at.is_some_and(|t| now >= t) {
            self.signed_out_at = None;
            self.starting = false;
            self.player.apply(&json!({"type":"auth_state","logged_in":false}), now_ms());
            tell = true;
        }
        if self.error_until.is_some_and(|t| now >= t) {
            self.error_until = None;
            self.trouble.clear();
            tell = true;
        }
        let mut save = None;
        if self.unsaved.is_some_and(|t| now >= t + SAVE_AFTER) { self.unsaved = None; save = self.volume; }
        (tell, save)
    }
}

/// Runs until `woken` closes: turns bursts of events into one `changed` call and does what is due later.
pub fn housekeeping(shared: &Mutex<Shared>, woken: Receiver<()>, mut changed: impl FnMut(), save_volume: impl Fn(u32)) {
    loop {
        let next = shared.lock().unwrap().next();
        let event = match next {
            Some(at) => woken.recv_timeout(at.saturating_duration_since(Instant::now())),
            None => woken.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        if event == Err(RecvTimeoutError::Disconnected) { return; }
        if event.is_ok() {
            // One song change is five messages within a millisecond.
            std::thread::sleep(Duration::from_millis(10));
            while woken.try_recv().is_ok() {}
        }
        let (tell, save) = shared.lock().unwrap().tidy(Instant::now());
        if event.is_ok() || tell { changed(); }
        if let Some(v) = save { save_volume(v); }
    }
}

/// One side of the socket. Reading answers pings, so both sides write, and they take turns a whole message at a time.
struct Half { socket: Arc<TcpStream>, turn: Arc<Mutex<()>> }

impl Read for Half {
    fn read(&mut self, into: &mut [u8]) -> std::io::Result<usize> { (&*self.socket).read(into) }
}
impl Write for Half {
    fn write(&mut self, from: &[u8]) -> std::io::Result<usize> {
        let _turn = self.turn.lock().unwrap();
        (&*self.socket).write_all(from)?;
        Ok(from.len())
    }
    fn flush(&mut self) -> std::io::Result<()> { Ok(()) }
}

/// Where commands go. Without a connection they are dropped: an old click must not act minutes later.
#[derive(Default)]
pub struct Outlet(Mutex<Option<WebSocket<Half>>>);

impl Outlet {
    pub fn send(&self, mut command: Value) -> bool {
        command["type"] = json!("command");
        let mut to = self.0.lock().unwrap();
        let sent = to.as_mut().is_some_and(|ws| ws.send(Message::Text(command.to_string())).is_ok());
        if !sent { *to = None; }
        sent
    }
}

pub struct Timing {
    pub handshake: Duration,
    /// The first question comes sooner, because the position in the engine's own first message is wrong.
    pub first_beat: Duration,
    pub beat: Duration,
    /// How long "signed out" may be the engine still signing in.
    pub grace: Duration,
}
pub const TIMING: Timing = Timing { handshake: Duration::from_secs(5), first_beat: Duration::from_secs(2), beat: Duration::from_secs(15), grace: Duration::from_secs(8) };
/// This many questions in a row without a word back mean the engine hangs.
const MISSES: u32 = 3;

pub struct Session<'a> {
    pub shared: &'a Mutex<Shared>,
    pub outlet: &'a Outlet,
    pub timing: Timing,
    /// Wakes `housekeeping`.
    pub wake: &'a (dyn Fn() + Sync),
    pub log: &'a (dyn Fn(&str) + Sync),
    /// Ends an engine that stopped answering. This also ends the read below: Windows does not wake it on `shutdown`.
    pub hung: &'a (dyn Fn() + Sync),
}

impl Session<'_> {
    /// Talks to the engine until the connection ends, and says why it did.
    pub fn run(&self, port: u16) -> String {
        let r = self.talk(port);
        *self.outlet.0.lock().unwrap() = None;
        r.err().unwrap_or_default()
    }

    fn talk(&self, port: u16) -> Result<(), String> {
        let words = |e: std::io::Error| e.to_string();
        let socket = TcpStream::connect_timeout(&([127, 0, 0, 1], port).into(), self.timing.handshake).map_err(words)?;
        socket.set_nodelay(true).map_err(words)?;
        socket.set_read_timeout(Some(self.timing.handshake)).map_err(words)?;
        socket.set_write_timeout(Some(self.timing.handshake)).map_err(words)?;
        let (socket, turn) = (Arc::new(socket), Arc::new(Mutex::new(())));
        let half = || Half { socket: socket.clone(), turn: turn.clone() };
        let (mut ws, _) = tungstenite::client(format!("ws://127.0.0.1:{port}/"), half()).map_err(|e| format!("no handshake: {e}"))?;
        socket.set_read_timeout(None).map_err(words)?;
        *self.outlet.0.lock().unwrap() = Some(WebSocket::from_raw_socket(half(), Role::Client, None));

        let heard = AtomicU64::new(0);
        let (over, ended) = channel::<()>();
        std::thread::scope(|s| {
            s.spawn(|| self.beat(&heard, ended));
            let mut signed_in = false;
            let end = loop {
                match ws.read() {
                    Ok(m) => {
                        heard.fetch_add(1, Ordering::Relaxed);
                        if let Message::Text(t) = m { if let Ok(v) = serde_json::from_str(&t) { self.take(&v, &mut signed_in); } }
                    }
                    Err(e) => break Err(e.to_string()),
                }
            };
            drop(over);
            end
        })
    }

    fn ask(&self, question: Value) -> bool {
        self.shared.lock().unwrap().asked = Some(Instant::now());
        self.outlet.send(question)
    }

    /// Asks a question now and then. Its answer also puts the position right.
    fn beat(&self, heard: &AtomicU64, ended: Receiver<()>) {
        let (mut wait, mut last, mut misses) = (self.timing.first_beat, 0, 0);
        while ended.recv_timeout(wait) == Err(RecvTimeoutError::Timeout) {
            // Counted in questions, not in time, so waking the PC from sleep is not mistaken for a hang.
            let count = heard.load(Ordering::Relaxed);
            misses = if count == last { misses + 1 } else { 0 };
            (last, wait) = (count, self.timing.beat);
            let question = if self.shared.lock().unwrap().player.logged_in { "get_state" } else { "get_auth_state" };
            if misses >= MISSES || !self.ask(json!({ "command": question })) {
                (self.log)("lucid: the engine stopped answering");
                return (self.hung)();
            }
        }
    }

    fn take(&self, v: &Value, signed_in: &mut bool) {
        let kind = v["type"].as_str().unwrap_or_default();
        let mut s = self.shared.lock().unwrap();
        let before = (s.player.clone(), s.starting, s.trouble.clone());
        let inside = match kind {
            "auth_state" => v["logged_in"] == true,
            "playback_state" => true,
            _ => false,
        };
        let signs_in = inside && !*signed_in;
        if inside { s.refused = false; }
        if kind == "error" {
            let text = v["message"].as_str().unwrap_or("unknown error");
            let ours = s.asked.is_some_and(|t| t.elapsed() < Duration::from_secs(1));
            if !ours { (self.log)(&format!("lucid: the engine refused: {text}")); }
            // Before the sign-in is through, a refusal says nothing the page doesn't show already.
            if !ours && *signed_in && (s.trouble.is_empty() || s.error_until.is_some()) {
                s.trouble = format!("Spotify's engine: {text}");
                s.error_until = Some(Instant::now() + SHOW_ERROR);
            }
        } else {
            if s.error_until.is_none() && !s.refused { s.trouble.clear(); }
            if kind == "auth_state" && v["logged_in"] == false && !*signed_in {
                // Its saved sign-in takes a moment. Until then the page keeps what it shows.
                if s.signed_out_at.is_none() && (s.starting || s.player.logged_in) { s.signed_out_at = Some(Instant::now() + self.timing.grace); }
            } else {
                s.player.apply(v, now_ms());
            }
        }
        if signs_in { *signed_in = true; s.starting = false; s.signed_out_at = None; }
        if kind == "auth_state" && v["logged_in"] == false { *signed_in = false; }
        if let ("playback_state" | "volume_changed", Some(n)) = (kind, v["volume"].as_u64()) {
            if s.volume != Some(n as u32) { s.volume = Some(n as u32); s.unsaved = Some(Instant::now()); }
        }
        let news = before != (s.player.clone(), s.starting, s.trouble.clone()) || s.next().is_some();
        drop(s);
        // Later changes are broadcast.
        if signs_in { self.ask(json!({"command":"get_queue","limit":10})); }
        if news { (self.wake)(); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::sync::atomic::AtomicU32;
    use std::sync::mpsc::{sync_channel, Sender};

    const QUICK: Timing = Timing { handshake: Duration::from_millis(300), first_beat: Duration::from_millis(60), beat: Duration::from_millis(60), grace: Duration::from_millis(250) };
    const CALM: Timing = Timing { handshake: Duration::from_secs(2), first_beat: Duration::from_secs(60), beat: Duration::from_secs(60), grace: Duration::from_millis(250) };
    type Server = WebSocket<TcpStream>;

    /// A made-up engine: `play` is its side of the conversation, which ends when it returns.
    struct Rig { shared: Arc<Mutex<Shared>>, outlet: Arc<Outlet>, changes: Arc<AtomicU32>, hung: Arc<AtomicU32>, saved: Arc<Mutex<Vec<u32>>>, over: Receiver<String> }
    fn rig(timing: Timing, play: impl FnOnce(Server) + Send + 'static) -> Rig {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let plug: Arc<Mutex<Option<TcpStream>>> = Arc::default();
        let p = plug.clone();
        std::thread::spawn(move || {
            let (socket, _) = listener.accept().unwrap();
            *p.lock().unwrap() = Some(socket.try_clone().unwrap());
            play(tungstenite::accept(socket).unwrap());
            // The spare handle would keep the connection open.
            let _ = p.lock().unwrap().take().unwrap().shutdown(std::net::Shutdown::Both);
        });
        let (shared, outlet, changes, hung, saved) = (Arc::<Mutex<Shared>>::default(), Arc::<Outlet>::default(), Arc::<AtomicU32>::default(), Arc::<AtomicU32>::default(), Arc::<Mutex<Vec<u32>>>::default());
        let (wake, woken) = sync_channel(1);
        let (s, c, v) = (shared.clone(), changes.clone(), saved.clone());
        std::thread::spawn(move || housekeeping(&s, woken, || { c.fetch_add(1, Ordering::SeqCst); }, |n| v.lock().unwrap().push(n)));
        let (done, over): (Sender<String>, _) = channel();
        let (s, o, h) = (shared.clone(), outlet.clone(), hung.clone());
        std::thread::spawn(move || {
            let kill = || { h.fetch_add(1, Ordering::SeqCst); if let Some(s) = plug.lock().unwrap().as_ref() { let _ = s.shutdown(std::net::Shutdown::Both); } };
            let _ = done.send(Session { shared: &s, outlet: &o, timing, wake: &|| { let _ = wake.try_send(()); }, log: &|_| {}, hung: &kill }.run(port));
        });
        Rig { shared, outlet, changes, hung, saved, over }
    }
    fn until(what: &str, f: impl Fn() -> bool) {
        let began = Instant::now();
        while !f() { assert!(began.elapsed() < Duration::from_secs(5), "never happened: {what}"); std::thread::sleep(Duration::from_millis(2)); }
    }
    fn say(ws: &mut Server, v: Value) { ws.send(Message::Text(v.to_string())).unwrap(); }
    fn hear(ws: &mut Server) -> Value { loop { if let Message::Text(t) = ws.read().unwrap() { return serde_json::from_str(&t).unwrap(); } } }
    fn auth(on: bool) -> Value { json!({"type":"auth_state","logged_in":on,"is_active":false}) }
    fn state(n: u32) -> Value {
        json!({"type":"playback_state","status":"playing","volume":n,"is_active":true,"item":{"uri":format!("spotify:track:{n}"),"decorations":{"identity":{"name":"x"},"playback":{"duration_ms":200_000}}},
            "position":{"position_ms":1000,"timestamp_ms":n,"speed":1.0}})
    }

    #[test]
    fn commands_reach_only_a_live_engine() {
        let r = rig(CALM, |mut ws| {
            say(&mut ws, auth(true));
            assert_eq!(hear(&mut ws)["command"], "get_queue");
            let got = hear(&mut ws);
            assert_eq!((got["type"].as_str(), got["command"].as_str(), got["position_ms"].as_u64()), (Some("command"), Some("seek"), Some(5)));
            // The song changes again and again; nobody asks for the queue again.
            for n in 1..5 { say(&mut ws, json!({"type":"track_changed","item":{"uri":format!("t{n}")}})); say(&mut ws, state(n)); }
            assert_eq!(hear(&mut ws)["command"], "pause");
        });
        until("signed in", || r.shared.lock().unwrap().player.logged_in);
        assert!(r.outlet.send(json!({"command":"seek","position_ms":5})));
        until("the last song", || r.shared.lock().unwrap().player.track.uri == "spotify:track:4");
        assert!(r.outlet.send(json!({"command":"pause"})));
        r.over.recv_timeout(Duration::from_secs(5)).unwrap();
        // Clicks between two engines are gone, not kept for the next one.
        assert!(!r.outlet.send(json!({"command":"play"})));
        assert_eq!(r.hung.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn nothing_waits_for_the_next_engine() {
        let outlet = Outlet::default();
        assert!(!outlet.send(json!({"command":"skip_next"})));
    }

    #[test]
    fn pongs_and_commands_do_not_mix() {
        const N: usize = 1500;
        let r = rig(CALM, |mut ws| {
            say(&mut ws, auth(true));
            let (mut pongs, mut texts) = (0, 0);
            for i in 0..N as u32 {
                ws.send(Message::Ping(i.to_le_bytes().to_vec())).unwrap();
                while texts < i as usize / 2 { match ws.read().expect("a whole frame") { Message::Pong(_) => pongs += 1, Message::Text(t) => { serde_json::from_str::<Value>(&t).unwrap(); texts += 1; } _ => {} } }
            }
            while pongs < N || texts < N + 1 { match ws.read().expect("a whole frame") { Message::Pong(_) => pongs += 1, Message::Text(t) => { serde_json::from_str::<Value>(&t).unwrap(); texts += 1; } _ => {} } }
        });
        until("signed in", || r.shared.lock().unwrap().player.logged_in);
        for _ in 0..N { assert!(r.outlet.send(json!({"command":"seek","position_ms":123456,"filler":"x".repeat(300)}))); }
        r.over.recv_timeout(Duration::from_secs(20)).unwrap();
    }

    #[test]
    fn waits_for_the_saved_sign_in() {
        let (go, wait) = channel::<()>();
        let r = rig(CALM, move |mut ws| {
            say(&mut ws, auth(false));
            wait.recv().unwrap();
            say(&mut ws, auth(true));
            wait.recv().unwrap();
            // Signed out for real, in the middle of it.
            say(&mut ws, auth(false));
            let _ = wait.recv();
        });
        std::thread::sleep(Duration::from_millis(80));
        assert!(r.shared.lock().unwrap().starting, "one early \"signed out\" is not the answer");
        go.send(()).unwrap();
        until("signed in", || { let s = r.shared.lock().unwrap(); s.player.logged_in && !s.starting });
        std::thread::sleep(Duration::from_millis(300));
        assert!(r.shared.lock().unwrap().player.logged_in);
        go.send(()).unwrap();
        until("signed out", || !r.shared.lock().unwrap().player.logged_in);
    }

    #[test]
    fn really_signed_out() {
        let (_go, wait) = channel::<()>();
        let r = rig(CALM, move |mut ws| { say(&mut ws, auth(false)); let _ = wait.recv(); });
        until("the setup note may show", || !r.shared.lock().unwrap().starting);
        until("the page heard", || r.changes.load(Ordering::SeqCst) > 0);
        assert!(!r.shared.lock().unwrap().player.logged_in);
    }

    #[test]
    fn a_restart_keeps_the_song_on_screen() {
        let mut s = Shared::default();
        s.player.apply(&state(7), now_ms());
        s.starting = false;
        s.stopped("Restarting the engine…");
        assert!(s.player.logged_in && !s.player.playing && s.player.track.name == "x");
        // The next engine first says it is signed out.
        let shared = Mutex::new(s);
        let (outlet, mut signed_in) = (Outlet::default(), false);
        let session = Session { shared: &shared, outlet: &outlet, timing: QUICK, wake: &|| {}, log: &|_| {}, hung: &|| {} };
        session.take(&auth(false), &mut signed_in);
        assert!(shared.lock().unwrap().player.logged_in && shared.lock().unwrap().trouble.is_empty());
        // And if it stays that way, the page hears it.
        let later = Instant::now() + QUICK.grace;
        assert!(shared.lock().unwrap().tidy(later).0 && !shared.lock().unwrap().player.logged_in);
    }

    #[test]
    fn a_silent_engine_is_ended() {
        let r = rig(QUICK, |mut ws| { say(&mut ws, auth(true)); while ws.read().is_ok() {} });
        let why = r.over.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(r.hung.load(Ordering::SeqCst), 1, "{why}");
    }

    #[test]
    fn a_quiet_engine_that_answers_stays() {
        let r = rig(QUICK, |mut ws| {
            say(&mut ws, auth(true));
            for n in 0..12 {
                let q = hear(&mut ws)["command"].as_str().unwrap().to_string();
                // Nothing is playing, so it refuses: that is an answer, and nothing for the page.
                if q == "get_state" { say(&mut ws, json!({"type":"error","message":format!("no playback {n}")})); }
            }
        });
        let why = r.over.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(r.hung.load(Ordering::SeqCst), 0, "{why}");
        assert_eq!(r.shared.lock().unwrap().trouble, "");
    }

    #[test]
    fn no_handshake_no_wait() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let (shared, outlet) = (Mutex::default(), Outlet::default());
        let began = Instant::now();
        let session = |port| Session { shared: &shared, outlet: &outlet, timing: QUICK, wake: &|| {}, log: &|_| {}, hung: &|| {} }.run(port);
        assert!(session(port).contains("handshake"));
        assert!(began.elapsed() < Duration::from_secs(2));
        drop(listener);
        assert!(!session(port).is_empty());
    }

    #[test]
    fn a_refused_command_shows_and_goes() {
        let shared = Mutex::new(Shared::default());
        let (outlet, mut signed_in) = (Outlet::default(), false);
        let session = Session { shared: &shared, outlet: &outlet, timing: CALM, wake: &|| {}, log: &|_| {}, hung: &|| {} };
        let refused = json!({"type":"error","message":"seek failed"});
        session.take(&refused, &mut signed_in);
        assert_eq!(shared.lock().unwrap().trouble, "", "not before the sign-in");
        session.take(&auth(true), &mut signed_in);
        session.take(&refused, &mut signed_in);
        assert_eq!(shared.lock().unwrap().trouble, "", "right after our own question");
        shared.lock().unwrap().asked = None;
        session.take(&refused, &mut signed_in);
        session.take(&state(1), &mut signed_in);
        assert_eq!(shared.lock().unwrap().trouble, "Spotify's engine: seek failed");
        assert_eq!(shared.lock().unwrap().tidy(Instant::now()), (false, None));
        assert_eq!(shared.lock().unwrap().tidy(Instant::now() + SHOW_ERROR), (true, Some(1)));
        assert_eq!(shared.lock().unwrap().trouble, "");
    }

    #[test]
    fn a_refused_sign_in_stays_until_one_works() {
        let shared = Mutex::new(Shared::default());
        let (outlet, mut signed_in) = (Outlet::default(), false);
        let session = Session { shared: &shared, outlet: &outlet, timing: QUICK, wake: &|| {}, log: &|_| {}, hung: &|| {} };
        let trouble = || shared.lock().unwrap().trouble.clone();
        session.take(&auth(false), &mut signed_in);
        shared.lock().unwrap().refused();
        session.take(&auth(false), &mut signed_in);
        assert!(shared.lock().unwrap().tidy(Instant::now() + QUICK.grace).0);
        assert!(trouble().contains("API key"), "still there when the engine only says that it is signed out");
        session.take(&auth(true), &mut signed_in);
        assert_eq!(trouble(), "");
        shared.lock().unwrap().refused();
        assert_eq!(trouble(), "", "signed in, so it was the network");
        // With another key a new engine starts, and it gets a clean slate.
        session.take(&auth(false), &mut signed_in);
        shared.lock().unwrap().refused();
        assert!(!trouble().is_empty());
        shared.lock().unwrap().stopped("Restarting the engine…");
        session.take(&auth(false), &mut signed_in);
        assert_eq!(trouble(), "");
    }

    #[test]
    fn bursts_are_one_change_and_the_volume_is_saved_once() {
        let (_go, wait) = channel::<()>();
        let r = rig(CALM, move |mut ws| { say(&mut ws, auth(true)); for n in 1..=60 { say(&mut ws, state(n)); } let _ = wait.recv(); });
        until("the last event", || r.shared.lock().unwrap().volume == Some(60));
        until("the volume is saved", || !r.saved.lock().unwrap().is_empty());
        assert_eq!(*r.saved.lock().unwrap(), [60]);
        let n = r.changes.load(Ordering::SeqCst);
        assert!((1..15).contains(&n), "{n} updates of the page for 61 events");
    }
}
