//! The library, search and picking a song, through the user's own Spotify developer app (PKCE, so no secret).
use crate::engine::DEVICE;
use lucid::*;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{CloseHandle, LocalFree, HANDLE};
use windows_sys::Win32::Security::Cryptography::*;
use windows_sys::Win32::System::Threading::{CreateMutexW, ReleaseMutex, WaitForSingleObject};

/// A build can bring its own Client ID. Without one the window asks for it.
const BUILT_IN: Option<&str> = option_env!("LUCID_CLIENT_ID");
const SCOPES: &str = "playlist-read-private playlist-read-collaborative user-library-read user-library-modify user-follow-read user-read-playback-state user-modify-playback-state";

pub fn agent() -> ureq::Agent {
    let tls = native_tls::TlsConnector::new().expect("Windows TLS");
    ureq::AgentBuilder::new().tls_connector(std::sync::Arc::new(tls)).timeout(Duration::from_secs(15)).build()
}

fn saved() -> PathBuf { folder("APPDATA").join("login.bin") }
fn client_path() -> PathBuf { folder("APPDATA").join("client.txt") }

/// The Spotify app lucid signs in through: the one entered in the window, or else the build's own.
pub fn client() -> Option<String> {
    std::fs::read_to_string(client_path()).ok().as_deref().and_then(client_id).or_else(|| BUILT_IN.and_then(client_id))
}

/// Keeps a Client ID. True if it is a new one, which ends the sign-in made through the old one.
pub fn set_client(id: &str) -> Result<bool, Fail> {
    if client().as_deref() == Some(id) { return Ok(false); }
    write_whole(&client_path(), id.as_bytes()).map_err(|e| Fail::Other(format!("The Client ID could not be saved: {e}")))?;
    forget()?;
    Ok(true)
}

/// Deletes the sign-in and everything Spotify said while it was good.
pub fn forget() -> Result<(), Fail> {
    let _gate = Gate::enter()?;
    disk::forget();
    match std::fs::remove_file(saved()) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(Fail::Other(format!("The sign-in could not be deleted: {e}"))),
        _ => Ok(()),
    }
}

/// Puts a whole file in place, or leaves the old one alone.
fn write_whole(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() { std::fs::create_dir_all(dir)?; }
    let part = path.with_extension("part");
    let mut f = std::fs::File::create(&part)?;
    f.write_all(bytes)?;
    f.sync_all()?;
    drop(f);
    std::fs::rename(&part, path)
}

/// What Spotify said last time, kept on disk so the window has something to show at once.
pub mod disk {
    use super::*;
    static ONE: Mutex<()> = Mutex::new(());
    fn path(name: &str) -> PathBuf { folder("LOCALAPPDATA").join(name).with_extension("json") }
    pub fn load(name: &str) -> Option<Value> {
        let _one = ONE.lock().unwrap();
        serde_json::from_slice(&std::fs::read(path(name)).ok()?).ok()
    }
    /// Losing this copy only costs a slower start, so a full disk is not worth a message.
    pub fn save(name: &str, v: &Value) {
        let _one = ONE.lock().unwrap();
        let _ = write_whole(&path(name), v.to_string().as_bytes());
    }
    pub fn forget() {
        let _one = ONE.lock().unwrap();
        for name in ["library", "liked"] { let _ = std::fs::remove_file(path(name)); }
    }
}

/// Held while the stored sign-in is used up and replaced: Spotify kills the old one each time,
/// so a second lucid doing the same would sign both out.
struct Gate(HANDLE);
impl Gate {
    fn enter() -> Result<Gate, Fail> {
        let name: Vec<u16> = "Local\\lucid-login\0".encode_utf16().collect();
        unsafe {
            let gate = Gate(CreateMutexW(std::ptr::null(), 0, name.as_ptr()));
            // 0 is ours, 0x80 is ours because the last owner died. No request takes longer than 15 s.
            match if gate.0.is_null() { 0 } else { WaitForSingleObject(gate.0, 40_000) } { 0 | 0x80 => Ok(gate), _ => Err(Fail::Offline) }
        }
    }
}
impl Drop for Gate {
    fn drop(&mut self) { unsafe { if !self.0.is_null() { ReleaseMutex(self.0); CloseHandle(self.0); } } }
}

/// The sign-in is stored encrypted for this Windows account.
fn protect(data: &[u8], encrypt: bool) -> Option<Vec<u8>> {
    unsafe {
        let input = CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr() as *mut u8 };
        let mut out: CRYPT_INTEGER_BLOB = std::mem::zeroed();
        let none = std::ptr::null();
        let ok = if encrypt { CryptProtectData(&input, none as _, none as _, none as _, none as _, 0, &mut out) }
                 else { CryptUnprotectData(&input, std::ptr::null_mut(), none as _, none as _, none as _, 0, &mut out) };
        if ok == 0 { return None; }
        let v = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        LocalFree(out.pbData as _);
        Some(v)
    }
}

/// `unsaved` means `refresh` is newer than the stored one, because writing it failed.
struct Tokens { access: String, expires: Instant, refresh: String, scope: String, unsaved: bool }

pub struct Web {
    agent: ureq::Agent,
    /// The Client ID this sign-in was made with. It works with no other.
    client: String,
    tokens: Mutex<Tokens>,
    me: Mutex<Option<Value>>,
    device: Mutex<Option<String>>,
    trouble: Mutex<Option<String>>,
}

impl Web {
    fn new(client: String, refresh: String) -> Web {
        let tokens = Tokens { access: String::new(), expires: Instant::now(), refresh, scope: String::new(), unsaved: false };
        Web { agent: agent(), client, tokens: Mutex::new(tokens), me: Mutex::default(), device: Mutex::default(), trouble: Mutex::default() }
    }

    fn stored() -> std::io::Result<Option<String>> {
        let bytes = std::fs::read(saved())?;
        Ok(protect(&bytes, false).and_then(|b| String::from_utf8(b).ok()))
    }

    pub fn load() -> Option<Web> { Some(Web::new(client()?, Web::stored().ok()??)) }

    /// Something the user should hear about once, though the request itself worked.
    pub fn trouble(&self) -> Option<String> { self.trouble.lock().unwrap().take() }

    /// Call only inside the `Gate`.
    fn token(&self, t: &mut Tokens, form: &[(&str, &str)]) -> Result<(), Fail> {
        // An hour apart, a kept connection would be dead by now, so each of these opens its own.
        let r = match agent().post("https://accounts.spotify.com/api/token").send_form(form) {
            Ok(r) => r,
            Err(ureq::Error::Status(429, r)) => return Err(Fail::Slow(retry_after(&r))),
            Err(ureq::Error::Status(c, r)) => return Err(if login_dead(c, &r.into_string().unwrap_or_default()) { Fail::SignedOut } else { Fail::Status(c) }),
            Err(_) => return Err(Fail::Offline),
        };
        let v = r.into_string().ok().and_then(|b| reply("GET", &b)).ok_or(Fail::Offline)?;
        t.access = v["access_token"].as_str().ok_or(Fail::Offline)?.to_string();
        t.expires = Instant::now() + Duration::from_secs(v["expires_in"].as_u64().unwrap_or(3600).saturating_sub(60));
        if let Some(s) = v["scope"].as_str() { t.scope = s.to_string(); }
        if let Some(r) = v["refresh_token"].as_str() { t.refresh = r.to_string(); t.unsaved = true; }
        if t.unsaved {
            let wrote = match protect(t.refresh.as_bytes(), true) {
                Some(bytes) => write_whole(&saved(), &bytes).map_err(|e| e.to_string()),
                None => Err("Windows would not encrypt it".to_string()),
            };
            match wrote {
                Ok(()) => t.unsaved = false,
                Err(e) => *self.trouble.lock().unwrap() = Some(format!("Your Spotify sign-in could not be saved, so lucid may ask for it again: {e}")),
            }
        }
        Ok(())
    }

    fn access(&self) -> Result<String, Fail> {
        let mut t = self.tokens.lock().unwrap();
        if Instant::now() >= t.expires {
            let _gate = Gate::enter()?;
            // Another lucid may have replaced it since this one last looked.
            if !t.unsaved {
                match Web::stored() {
                    Ok(Some(r)) => t.refresh = r,
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Err(Fail::SignedOut),
                    _ => {}
                }
            }
            let refresh = t.refresh.clone();
            let done = self.token(&mut t, &[("grant_type", "refresh_token"), ("refresh_token", &refresh), ("client_id", &self.client)]);
            if done == Err(Fail::SignedOut) { let _ = std::fs::remove_file(saved()); }
            done?;
        }
        Ok(t.access.clone())
    }

    /// True when the sign-in predates something the window now does.
    pub fn outdated(&self) -> Result<bool, Fail> {
        self.access()?;
        let granted = self.tokens.lock().unwrap().scope.clone();
        Ok(SCOPES.split(' ').any(|s| !granted.split(' ').any(|g| g == s)))
    }

    /// Opens Spotify's own consent page in the browser and waits for it to come back.
    /// `current` turns false once a newer attempt wants the port.
    pub fn sign_in(open: impl Fn(&str), current: &dyn Fn() -> bool) -> Result<Web, Fail> {
        let odd = |e: std::io::Error| Fail::Other(e.to_string());
        let client = client().ok_or(Fail::Other("Enter your Client ID first. It is in the settings, under Set up.".into()))?;
        let mut random = [0u8; 48];
        getrandom::getrandom(&mut random).map_err(|e| Fail::Other(e.to_string()))?;
        let (verifier, state) = (base64url(&random[..32]), base64url(&random[32..]));
        let challenge = base64url(&Sha256::digest(verifier.as_bytes()));
        // The attempt this one replaces needs a moment to let go of the port.
        let mut tries = 0;
        let listener = loop {
            match TcpListener::bind("127.0.0.1:8898") {
                Ok(l) => break l,
                Err(_) if !current() => return Err(Fail::Cancelled),
                Err(e) if tries == 50 => return Err(Fail::Other(format!("Sign-in port is busy: {e}"))),
                Err(_) => { tries += 1; std::thread::sleep(Duration::from_millis(100)); }
            }
        };
        listener.set_nonblocking(true).map_err(odd)?;
        open(&format!("https://accounts.spotify.com/authorize?response_type=code&client_id={client}&redirect_uri={}&scope={}&state={state}&code_challenge_method=S256&code_challenge={challenge}", encode(REDIRECT), encode(SCOPES)));
        let until = Instant::now() + Duration::from_secs(300);
        let code = loop {
            if !current() { return Err(Fail::Cancelled); }
            if Instant::now() >= until { return Err(Fail::Other(format!("The sign-in took too long. If the browser showed an error, check the Client ID and that your Spotify app has {REDIRECT} as a redirect address."))); }
            let Ok((mut stream, _)) = listener.accept() else { std::thread::sleep(Duration::from_millis(100)); continue };
            let _ = stream.set_nonblocking(false);
            let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
            let mut line = String::new();
            let mut reader = BufReader::new(&stream);
            let _ = reader.read_line(&mut line);
            // The rest is read too: closing on unread data can lose the answer.
            let mut rest = String::new();
            while reader.read_line(&mut rest).is_ok_and(|n| n > 2) && rest.len() < 64 << 10 { }
            let (code, refused) = (redirect_code(&line, &state), redirect_error(&line, &state));
            let page = if code.is_some() { "lucid is connected. You can close this tab." }
                else if refused.is_some() { "lucid was not connected. You can close this tab." }
                else { "That did not work. Try again from lucid." };
            let _ = write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{page}", page.len());
            if let Some(e) = refused {
                return Err(Fail::Other(if e == "access_denied" { "Spotify was not connected.".into() } else { format!("Spotify refused the sign-in ({e}).") }));
            }
            if let Some(code) = code { break code; }
        };
        drop(listener);
        let web = Web::new(client, String::new());
        {
            let _gate = Gate::enter()?;
            web.token(&mut web.tokens.lock().unwrap(), &[("grant_type", "authorization_code"), ("code", &code), ("redirect_uri", REDIRECT), ("client_id", &web.client), ("code_verifier", &verifier)])
                .map_err(|e| if e == Fail::SignedOut { Fail::Other("Spotify did not accept the sign-in. Try again.".into()) } else { e })?;
        }
        Ok(web)
    }

    fn call(&self, method: &str, path: &str, body: Option<&Value>) -> Result<Value, Fail> {
        let (mut renewed, mut again, mut waited) = (false, false, 0);
        loop {
            let access = self.access()?;
            let request = self.agent.request(method, &format!("https://api.spotify.com/v1{path}")).set("Authorization", &format!("Bearer {access}"));
            let answer = match body {
                Some(b) => request.set("Content-Type", "application/json").send_string(&b.to_string()),
                // Spotify refuses a PUT or DELETE that does not say how long it is.
                None if method != "GET" => request.set("Content-Length", "0").call(),
                None => request.call(),
            };
            match answer {
                Ok(r) => match r.into_string() {
                    Ok(text) => if let Some(v) = reply(method, &text) { return Ok(v); },
                    // The status already said the change was made.
                    Err(_) if method != "GET" => return Ok(Value::Null),
                    Err(_) => {}
                },
                Err(ureq::Error::Status(401, _)) if !renewed => {
                    renewed = true;
                    let mut t = self.tokens.lock().unwrap();
                    // Unless another thread already has a new one.
                    if t.access == access { t.expires = Instant::now(); }
                    continue;
                }
                Err(ureq::Error::Status(429, r)) => {
                    let wait = retry_after(&r);
                    let quota = r.into_string().is_ok_and(|b| b.contains("QUOTA_EXCEEDED"));
                    if quota || wait > 10 || waited == 3 { return Err(Fail::Slow(wait)); }
                    waited += 1;
                    std::thread::sleep(Duration::from_secs(wait));
                    continue;
                }
                Err(ureq::Error::Status(c, _)) => return Err(Fail::Status(c)),
                Err(ureq::Error::Transport(t)) => if !cut_off(&t) { return Err(Fail::Offline); },
            }
            // The connection died part way, often because it was an old one. Everything asked here is safe to repeat.
            if std::mem::replace(&mut again, true) { return Err(Fail::Offline); }
        }
    }

    fn get(&self, path: &str) -> Result<Value, Fail> { self.call("GET", path, None) }

    /// Whose sign-in this is. Asked once, since it cannot change.
    pub fn me(&self) -> Result<Value, Fail> {
        let mut me = self.me.lock().unwrap();
        if let Some(me) = &*me { return Ok(me.clone()); }
        let v = self.get("/me")?;
        Ok(me.insert(json!({ "id": v["id"], "name": v["display_name"], "image": image(&v["images"], true) })).clone())
    }

    /// Every page of a list from row `from` on. A list longer than `most` ends in `Fail::Cut`.
    fn pages(&self, path: &str, size: usize, from: usize, most: usize, each: &mut dyn FnMut(&Value) -> bool) -> Result<(), Fail> {
        for offset in (from..most).step_by(size) {
            let join = if path.contains('?') { '&' } else { '?' };
            let v = self.get(&format!("{path}{join}limit={size}&offset={offset}"))?;
            if !each(&v) || v["next"].is_null() { return Ok(()); }
        }
        Err(Fail::Cut(most))
    }

    /// One part after another: Spotify limits bursts, and the saved copy is on screen meanwhile.
    pub fn library(&self) -> Result<Value, Fail> {
        let (mut playlists, mut albums, mut artists) = (Vec::new(), Vec::new(), Vec::new());
        let rows = |v: &Value| v["items"].as_array().cloned().unwrap_or_default();
        match self.pages("/me/playlists", 50, 0, 5000, &mut |v| { playlists.extend(rows(v).iter().filter_map(playlist)); true }) { Err(Fail::Cut(_)) => {} r => r? }
        // A sign-in from before these were asked for still gets its playlists.
        let refused = |r| match r { Err(Fail::Cut(_)) => Ok(()), Err(Fail::Status(c)) if c < 500 => Ok(()), r => r };
        refused(self.pages("/me/albums", 50, 0, 5000, &mut |v| { albums.extend(rows(v).iter().filter_map(|i| album(&i["album"]))); true }))?;
        let mut after = String::new();
        for _ in 0..100 {
            let v = match self.get(&format!("/me/following?type=artist&limit=50{after}")) { Ok(v) => v, Err(e) => { refused(Err(e))?; break } };
            artists.extend(rows(&v["artists"]).iter().filter_map(artist));
            match v["artists"]["cursors"]["after"].as_str() { Some(a) => after = format!("&after={}", encode(a)), None => break }
        }
        Ok(json!({ "playlists": playlists, "albums": albums, "artists": artists }))
    }

    /// The newest Liked Songs, how many there are in all, and whether more follow.
    pub fn liked_top(&self) -> Result<(Vec<Value>, u64, bool), Fail> {
        let v = self.get("/me/tracks?limit=50&offset=0")?;
        Ok((songs(&v, &Value::Null), v["total"].as_u64().unwrap_or(0), !v["next"].is_null()))
    }

    /// The Liked Songs after `liked_top`.
    pub fn liked_rest(&self, each: &mut dyn FnMut(Vec<Value>) -> bool) -> Result<(), Fail> {
        self.pages("/me/tracks", 50, 50, 20_000, &mut |v| each(songs(v, &Value::Null)))
    }

    /// An album comes with its first 50 songs. Its rows carry no cover or album name, so those come from the album.
    fn album_songs(&self, a: &Value, each: &mut dyn FnMut(Vec<Value>) -> bool) -> Result<bool, Fail> {
        let mut wanted = each(songs(&a["tracks"], a));
        if let (true, false, Some(id)) = (wanted, a["tracks"]["next"].is_null(), a["uri"].as_str().and_then(id_of)) {
            self.pages(&format!("/albums/{id}/tracks"), 50, 50, 2000, &mut |v| { wanted = each(songs(v, a)); wanted })?;
        }
        Ok(wanted)
    }

    /// Sends a list's songs as they arrive. `each` returns false once nobody is waiting for them.
    pub fn tracks(&self, kind: &str, uri: &str, each: &mut dyn FnMut(Vec<Value>) -> bool) -> Result<(), Fail> {
        let id = if kind == "Liked" { "liked" } else { id_of(uri).ok_or(Fail::Other("That is not a list Spotify knows.".into()))? };
        match kind {
            "Liked" => {
                let (top, _, more) = self.liked_top()?;
                if each(top) && more { self.liked_rest(each) } else { Ok(()) }
            }
            "Playlist" => {
                let fields = encode("next,items(item(uri,name,is_local,duration_ms,artists(name),album(uri,name,images)))");
                self.pages(&format!("/playlists/{id}/items?fields={fields}"), 100, 0, 20_000, &mut |v| each(songs(v, &Value::Null))).map_err(|e| match e {
                    Fail::Status(404) => Fail::Other("Spotify does not list the songs of the playlists it makes itself. Press play to hear this one.".into()),
                    Fail::Status(403) => Fail::Other("Spotify will not list the songs of this playlist. Press play to hear it.".into()),
                    e => e,
                })
            }
            "Album" => self.album_songs(&self.get(&format!("/albums/{id}"))?, each).map(|_| ()),
            "Artist" => {
                let releases = self.get(&format!("/artists/{id}/albums?include_groups=album,single&limit=10"))?;
                // One by one: new client IDs can no longer ask for several albums at once.
                for id in releases["items"].as_array().into_iter().flatten().filter_map(|r| r["uri"].as_str().and_then(id_of)).take(6) {
                    if !self.album_songs(&self.get(&format!("/albums/{id}"))?, each)? { break; }
                }
                Ok(())
            }
            _ => Err(Fail::Other("Nothing to list.".into())),
        }
    }

    pub fn search(&self, q: &str) -> Result<Vec<Value>, Fail> {
        let mut found = Vec::new();
        for offset in [0, 10, 20] {
            let v = self.get(&format!("/search?type=track&limit=10&offset={offset}&q={}", encode(q)))?;
            found.extend(songs(&v["tracks"], &Value::Null));
            if v["tracks"]["next"].is_null() { break; }
        }
        Ok(found)
    }

    pub fn liked(&self, uri: &str) -> Result<bool, Fail> {
        Ok(self.get(&format!("/me/library/contains?uris={}", encode(uri)))?[0] == true)
    }

    pub fn like(&self, uri: &str, on: bool) -> Result<(), Fail> {
        self.call(if on { "PUT" } else { "DELETE" }, &format!("/me/library?uris={}", encode(uri)), None).map(|_| ())
    }

    /// The id Spotify gives this PC's player, once it shows up.
    fn find_device(&self, current: &dyn Fn() -> bool) -> Result<String, Fail> {
        for _ in 0..6 {
            if !current() { return Err(Fail::Cancelled); }
            let v = self.get("/me/player/devices")?;
            let mine: Vec<&Value> = v["devices"].as_array().into_iter().flatten().filter(|d| d["name"] == DEVICE).collect();
            if let Some(id) = mine.iter().find(|d| d["is_active"] == true).or(mine.first()).and_then(|d| d["id"].as_str()) { return Ok(id.to_string()); }
            std::thread::sleep(Duration::from_millis(400));
        }
        Err(Fail::Other("This PC's player has not shown up at Spotify yet.".into()))
    }

    /// Tries each way of asking in turn.
    fn play_on(&self, id: &str, bodies: &[Value], current: &dyn Fn() -> bool) -> Result<(), Fail> {
        let mut last = Fail::Cancelled;
        for body in bodies {
            if !current() { return Err(Fail::Cancelled); }
            match self.call("PUT", &format!("/me/player/play?device_id={}", encode(id)), Some(body)) {
                Ok(_) => return Ok(()),
                Err(e) => last = e,
            }
            if !matches!(last, Fail::Status(_)) { break; }
        }
        Err(last)
    }

    /// Plays on this PC. `current` turns false once a newer click makes this one pointless.
    pub fn play(&self, bodies: &[Value], current: &dyn Fn() -> bool) -> Result<(), Fail> {
        let known = self.device.lock().unwrap().clone();
        if let Some(id) = known {
            match self.play_on(&id, bodies, current) {
                // The id may have changed; ask for it again.
                Err(Fail::Status(_)) => *self.device.lock().unwrap() = None,
                done => return done,
            }
        }
        let id = self.find_device(current)?;
        self.play_on(&id, bodies, current)?;
        *self.device.lock().unwrap() = Some(id);
        Ok(())
    }
}

fn retry_after(r: &ureq::Response) -> u64 { r.header("Retry-After").and_then(|s| s.parse().ok()).unwrap_or(2) }

/// True when a working connection broke, as opposed to there being none or no answer in time.
fn cut_off(t: &ureq::Transport) -> bool {
    use std::io::ErrorKind::*;
    let cause = std::error::Error::source(t).and_then(|e| e.downcast_ref::<std::io::Error>());
    t.kind() == ureq::ErrorKind::Io && cause.is_some_and(|e| !matches!(e.kind(), TimedOut | WouldBlock))
}
