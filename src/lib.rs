//! Everything that can be tested without Windows: what the engine and the Web API say.
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub mod link;
pub mod notes;
pub mod signed;
pub mod swap;

/// lucid's own folder under one of Windows' (`APPDATA`, `LOCALAPPDATA`).
pub fn folder(var: &str) -> PathBuf { folder_in(Path::new(&std::env::var_os(var).unwrap_or_default())) }

/// lucid was called Needle at first. A folder from then stays in use, so nobody has to sign in again.
/// scripts/update-soloist.ps1 picks the same way.
fn folder_in(base: &Path) -> PathBuf {
    let first = base.join("Needle");
    if first.is_dir() { first } else { base.join("lucid") }
}

pub fn now_ms() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64) }

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Track { pub uri: String, pub name: String, pub artists: String, pub album: String, pub cover: String, pub duration_ms: u64 }

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Player {
    pub logged_in: bool,
    /// The sound comes from here, not from the phone.
    pub active: bool,
    pub playing: bool,
    pub track: Track,
    /// Where the song was at `stamp_ms` on this PC's clock.
    pub position_ms: u64,
    pub stamp_ms: u64,
    /// The engine's own position and time, to tell a repeated message from a new one.
    said: (u64, u64),
    pub speed: f64,
    pub volume: u32,
    pub shuffle: bool,
    pub repeat: String,
    pub queue: Vec<Track>,
}

fn text(v: &Value) -> String { v.as_str().unwrap_or_default().to_string() }

/// The engine wraps every track, album and playlist the same way.
pub fn entity(v: &Value) -> Track {
    let d = &v["decorations"];
    let artists = d["creators"].as_array().map(|a| a.iter().map(|c| text(&c["entity"]["decorations"]["identity"]["name"])).filter(|n| !n.is_empty()).collect::<Vec<_>>().join(", ")).unwrap_or_default();
    let covers = |d: &Value| d["visual_identity"]["cover"].as_array().and_then(|c| {
        ["large", "default", "xlarge", "small"].iter().find_map(|s| c.iter().find(|i| i["size"] == *s)).or(c.first()).map(|i| text(&i["url"]))
    });
    let uri = if v["uri"].is_string() { text(&v["uri"]) } else { text(&v["id"]) };
    Track {
        uri,
        name: text(&d["identity"]["name"]),
        artists,
        album: text(&d["parent"]["entity"]["decorations"]["identity"]["name"]),
        cover: covers(d).or_else(|| covers(&d["parent"]["entity"]["decorations"])).unwrap_or_default(),
        duration_ms: d["playback"]["duration_ms"].as_u64().unwrap_or(0),
    }
}

impl Player {
    /// The engine stamps positions with Spotify's clock, which is not this PC's, so a position counts from when it
    /// arrives. One that is only repeated keeps running from where it was.
    fn anchor(&mut self, p: &Value, now: u64) {
        let Some(ms) = p["position_ms"].as_u64() else { return };
        let stamp = p["timestamp_ms"].as_u64().unwrap_or(0);
        self.speed = p["speed"].as_f64().unwrap_or(0.0);
        if stamp > 0 && self.said == (ms, stamp) { return; }
        self.said = (ms, stamp);
        (self.position_ms, self.stamp_ms) = (ms, now);
    }
    fn options(&mut self, o: &Value) {
        if let Some(b) = o["shuffle"].as_bool() { self.shuffle = b; }
        if let Some(r) = o["repeat"].as_str() { self.repeat = r.to_string(); }
    }
    /// The bar stops, or goes on, exactly where it is.
    fn set_playing(&mut self, on: bool, now: u64) {
        if on == self.playing { return; }
        (self.position_ms, self.stamp_ms) = (self.position(now), now);
        self.playing = on;
    }
    fn status(&mut self, v: &Value, now: u64) { self.set_playing(matches!(v["status"].as_str(), Some("playing" | "buffering")), now); }
    pub fn pause(&mut self, now: u64) { self.set_playing(false, now); }
    fn set_track(&mut self, item: &Value, now: u64) {
        let track = entity(item);
        if track.uri != self.track.uri { (self.position_ms, self.stamp_ms) = (0, now); }
        self.track = track;
    }
    /// Takes one event from the engine, which arrived at `now` on this PC's clock.
    pub fn apply(&mut self, v: &Value, now: u64) {
        if let Some(b) = v["is_active"].as_bool() { self.active = b; }
        match v["type"].as_str().unwrap_or_default() {
            "auth_state" => {
                self.logged_in = v["logged_in"].as_bool().unwrap_or(false);
                if !self.logged_in { *self = Player { volume: self.volume, ..Player::default() }; }
            }
            "playback_state" => {
                self.logged_in = true;
                self.status(v, now);
                self.set_track(&v["item"], now);
                self.anchor(&v["position"], now);
                self.options(&v["options"]);
                if let Some(n) = v["volume"].as_u64() { self.volume = n as u32; }
            }
            "track_changed" => self.set_track(&v["item"], now),
            "playback_changed" => self.status(v, now),
            "volume_changed" => if let Some(n) = v["volume"].as_u64() { self.volume = n as u32; },
            "options_changed" => self.options(&v["options"]),
            "position_sync" => self.anchor(&v["position"], now),
            // Every entry stays, even one without a name: the page skips to a song by its place in this list.
            "queue_changed" => self.queue = list(&v["upcoming"]).iter().map(|e| {
                let t = entity(&e["item"]);
                if t.name.is_empty() { Track { name: "Unknown song".into(), ..t } } else { t }
            }).collect(),
            _ => {}
        }
    }
    /// Where the song is now, worked out from the last position the engine sent.
    pub fn position(&self, now_ms: u64) -> u64 {
        let ran = if self.playing && self.stamp_ms > 0 { (now_ms.saturating_sub(self.stamp_ms) as f64 * self.speed) as u64 } else { 0 };
        (self.position_ms + ran).min(self.track.duration_ms)
    }
}

fn list(v: &Value) -> &[Value] { v.as_array().map_or(&[], |a| a.as_slice()) }
fn names(v: &Value) -> String { list(v).iter().map(|a| text(&a["name"])).filter(|n| !n.is_empty()).collect::<Vec<_>>().join(", ") }

/// Spotify lists pictures biggest first. `small` picks the list thumbnail, otherwise the big one.
pub fn image(images: &Value, small: bool) -> String {
    let all = list(images);
    let pick = if small { all.iter().rev().find(|i| i["width"].as_u64().is_none_or(|w| w >= 200)).or(all.first()) } else { all.first() };
    pick.map(|i| text(&i["url"])).unwrap_or_default()
}

/// One row of a track list, from a Web API track. `album` stands in when the track does not carry its own.
pub fn song(t: &Value, album: &Value) -> Option<Value> {
    let uri = t["uri"].as_str()?;
    if !uri.starts_with("spotify:track:") || t["is_local"] == true { return None; }
    let a = if t["album"].is_object() { &t["album"] } else { album };
    Some(json!({ "uri": uri, "name": text(&t["name"]), "artists": names(&t["artists"]), "album": text(&a["name"]), "album_uri": text(&a["uri"]),
        "cover": image(&a["images"], true), "art": image(&a["images"], false), "duration_ms": t["duration_ms"].as_u64().unwrap_or(0) }))
}

/// The songs of one page, whichever of the three shapes the endpoint uses.
pub fn songs(page: &Value, album: &Value) -> Vec<Value> {
    list(&page["items"]).iter().filter_map(|e| {
        let t = if e["item"].is_object() { &e["item"] } else if e["track"].is_object() { &e["track"] } else { e };
        song(t, album)
    }).collect()
}

fn group(uri: &str, kind: &str, name: String, sub: String, by: String, images: &Value) -> Value {
    json!({ "key": uri, "uri": uri, "kind": kind, "name": name, "sub": sub, "by": by, "cover": image(images, true), "art": image(images, false) })
}

pub fn playlist(p: &Value) -> Option<Value> {
    let n = p["items"]["total"].as_u64().or(p["tracks"]["total"].as_u64());
    let owner = text(&p["owner"]["display_name"]);
    let sub = n.map_or_else(|| if owner.is_empty() { "Playlist".into() } else { owner.clone() }, |n| format!("{n} song{}", if n == 1 { "" } else { "s" }));
    let mut g = group(p["uri"].as_str()?, "Playlist", text(&p["name"]), sub, owner, &p["images"]);
    g["count"] = json!(n.unwrap_or(0));
    Some(g)
}

pub fn album(a: &Value) -> Option<Value> {
    let by = names(&a["artists"]);
    Some(group(a["uri"].as_str()?, "Album", text(&a["name"]), by.clone(), by, &a["images"]))
}

pub fn artist(a: &Value) -> Option<Value> {
    Some(group(a["uri"].as_str()?, "Artist", text(&a["name"]), "Artist".into(), String::new(), &a["images"]))
}

/// The last part of a `spotify:kind:id` address, only if it is safe to put in a request path.
pub fn id_of(uri: &str) -> Option<&str> {
    uri.rsplit(':').next().filter(|i| !i.is_empty() && i.bytes().all(|b| b.is_ascii_alphanumeric()))
}

/// What to ask Spotify so that `track` plays and the list carries on after it.
pub fn play_bodies(context: Option<&str>, track: &str, uris: &[String]) -> Vec<Value> {
    let mut bodies = Vec::new();
    if let Some(c) = context { bodies.push(json!({ "context_uri": c, "offset": { "uri": track } })); }
    bodies.push(if uris.first().map(String::as_str) == Some(track) { json!({ "uris": uris }) } else { json!({ "uris": [track] }) });
    bodies
}

pub fn base64url(data: &[u8]) -> String {
    const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::new();
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..c.len() + 1 { out.push(A[(n >> (18 - 6 * i) & 63) as usize] as char); }
    }
    out
}

pub fn encode(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// Where Spotify sends the browser back to after signing in. The user enters it in their Spotify app.
pub const REDIRECT: &str = "http://127.0.0.1:8898/login";

/// The Client ID of a Spotify app as it gets pasted, or None if it is something else.
pub fn client_id(s: &str) -> Option<String> {
    let s = s.trim();
    (s.len() == 32 && s.bytes().all(|b| b.is_ascii_hexdigit())).then(|| s.to_ascii_lowercase())
}

/// A Soloist API key as it gets pasted, or None if `soloist setup-api-key` would not take it.
pub fn api_key(s: &str) -> Option<&str> {
    let s = s.trim();
    ((1..=4096).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_graphic())).then_some(s)
}

/// The pages lucid opens in the browser. The window only says which one.
pub fn address(what: &str, uri: &str) -> Option<String> {
    Some(match what {
        "dashboard" => "https://developer.spotify.com/dashboard".into(),
        "soloist" => "https://developer.spotify.com/dashboard/soloist".into(),
        "privacy" => "https://github.com/fvtr/lucid/blob/main/PRIVACY.md".into(),
        "song" if uri.starts_with("spotify:track:") => format!("https://open.spotify.com/track/{}", id_of(uri)?),
        _ => return None,
    })
}

/// The `code` from the browser's redirect, only if the `state` is the one we sent.
pub fn redirect_code(request_line: &str, state: &str) -> Option<String> {
    let query = request_line.split_whitespace().nth(1)?.strip_prefix("/login?")?;
    let get = |k: &str| query.split('&').find_map(|p| p.strip_prefix(k)?.strip_prefix('='));
    if get("state")? != state { return None; }
    get("code").map(str::to_string)
}

/// What the shelf's update channel says is newest.
#[derive(Debug, PartialEq)]
pub struct Release { pub url: String, pub sha256: String, pub size: u64, pub version: Option<Version> }

pub type Version = [u32; 3];

/// "0.3.1", also with a "v" in front or a "-beta" behind.
pub fn version(s: &str) -> Option<Version> {
    let s = s.trim().trim_start_matches('v');
    let mut parts = s[..s.find(|c: char| c != '.' && !c.is_ascii_digit()).unwrap_or(s.len())].split('.').map(|p| p.parse().ok());
    let v = [parts.next()??, parts.next()??, parts.next()??];
    parts.next().is_none().then_some(v)
}

/// `channel` is the address the answer came from; the download must be on the same server.
pub fn release(channel: &str, v: &Value) -> Option<Release> {
    let origin = &channel[..channel.find("/u/")?];
    let (path, sha256, size) = (v["url"].as_str()?, v["sha256"].as_str()?, v["size"].as_u64()?);
    let sane = path.starts_with("/u/") && sha256.len() == 64 && (100_000..50_000_000).contains(&size);
    sane.then(|| Release { url: format!("{origin}{path}"), sha256: sha256.to_lowercase(), size, version: v["version"].as_str().and_then(version) })
}

pub fn hex(data: &[u8]) -> String { data.iter().map(|b| format!("{b:02x}")).collect() }

pub fn clock(ms: u64) -> String { format!("{}:{:02}", ms / 60000, ms / 1000 % 60) }

/// A key that only counts when pressed twice within two seconds.
#[derive(Default)]
pub struct DoublePress(Option<Instant>);
impl DoublePress {
    /// True on the second press of a pair, which is then used up.
    pub fn press(&mut self, now: Instant) -> bool {
        let second = self.0.take().is_some_and(|t| now.saturating_duration_since(t) <= Duration::from_secs(2));
        if !second { self.0 = Some(now); }
        second
    }
}

#[cfg(test)]
mod double_press {
    use super::*;

    #[test]
    fn only_a_quick_second_press_counts() {
        let (mut k, t) = (DoublePress::default(), Instant::now());
        let at = |ms| t + Duration::from_millis(ms);
        assert!(!k.press(at(0)));
        assert!(k.press(at(1500)));
        assert!(!k.press(at(1600)));
        assert!(!k.press(at(4000)));
        assert!(k.press(at(6000)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn item() -> Value {
        let cover = json!([{"url":"s","size":"small"},{"url":"l","size":"large"}]);
        let album = json!({"visual_identity": {"cover": cover}});
        let artist = json!({"entity": {"decorations": {"identity": {"name": "The Late Ferries"}}}});
        json!({"uri": "spotify:track:x", "decorations": {"identity": {"name": "Nine Lit Windows"}, "playback": {"duration_ms": 251000},
            "creators": [artist], "parent": {"entity": {"decorations": album}}}})
    }
    #[test]
    fn state_and_position() {
        let mut p = Player::default();
        p.apply(&json!({"type":"playback_state","status":"playing","item":item(),"volume":40,"options":{"shuffle":true,"repeat":"context"},
            "position":{"position_ms":1000,"timestamp_ms":77,"speed":1.0}}), 5000);
        assert_eq!((p.track.name.as_str(), p.track.artists.as_str(), p.track.cover.as_str()), ("Nine Lit Windows", "The Late Ferries", "l"));
        assert_eq!(p.position(7000), 3000);
        assert!(p.logged_in && p.shuffle && p.repeat == "context");
        p.apply(&json!({"type":"auth_state","logged_in":false}), 9000);
        assert!(!p.logged_in && p.track.name.is_empty() && p.volume == 40);
    }
    fn playing(at: u64) -> Player {
        let mut p = Player::default();
        p.apply(&json!({"type":"playback_state","status":"playing","item":item(),"position":{"position_ms":1000,"timestamp_ms":77,"speed":1.0}}), at);
        p
    }
    #[test]
    fn pausing_keeps_the_place() {
        let mut p = playing(5000);
        p.apply(&json!({"type":"playback_changed","status":"paused"}), 9000);
        assert_eq!((p.position(9000), p.position(60_000)), (5000, 5000));
        // The engine's own word on it follows.
        p.apply(&json!({"type":"position_sync","position":{"position_ms":4980,"timestamp_ms":4077,"speed":0.0}}), 9010);
        assert_eq!(p.position(60_000), 4980);
        p.apply(&json!({"type":"playback_changed","status":"playing"}), 60_000);
        assert_eq!(p.position(61_000), 4980);
        p.apply(&json!({"type":"position_sync","position":{"position_ms":4980,"timestamp_ms":59_077,"speed":1.0}}), 60_100);
        assert_eq!(p.position(61_100), 5980);
    }
    #[test]
    fn positions_count_from_arrival() {
        // Spotify's clock an hour ahead or behind makes no difference.
        for stamp in [1, 3_600_000 * 3] {
            let mut p = playing(3_600_000);
            p.apply(&json!({"type":"position_sync","position":{"position_ms":2000,"timestamp_ms":stamp,"speed":1.0}}), 3_600_000);
            assert_eq!(p.position(3_601_000), 3000);
        }
        // The same message again (a new audio quality, say) doesn't throw the bar back.
        let mut p = playing(5000);
        let again = json!({"type":"playback_state","status":"playing","item":item(),"position":{"position_ms":1000,"timestamp_ms":77,"speed":1.0}});
        p.apply(&again, 25_000);
        assert_eq!(p.position(25_000), 21_000);
        // The song that is already on doesn't start over, a new one does.
        p.apply(&json!({"type":"track_changed","item":item()}), 26_000);
        assert_eq!(p.position(26_000), 22_000);
        let mut other = item();
        other["uri"] = json!("spotify:track:y");
        p.apply(&json!({"type":"track_changed","item":other}), 27_000);
        assert_eq!(p.position(27_000), 0);
        // Never past the end.
        assert_eq!(p.position(9_000_000), 251_000);
    }
    #[test]
    fn queue_keeps_every_place() {
        let mut p = playing(5000);
        p.apply(&json!({"type":"queue_changed","upcoming":[{"item":item()},{"item":{"uri":"spotify:track:gone"}},{},{"item":item()}]}), 5000);
        assert_eq!(p.queue.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), ["Nine Lit Windows", "Unknown song", "Unknown song", "Nine Lit Windows"]);
        assert_eq!(p.queue[1].uri, "spotify:track:gone");
        p.apply(&json!({"type":"queue_changed"}), 5000);
        assert!(p.queue.is_empty());
    }
    #[test]
    fn web_lists() {
        let images = json!([{"url":"big","width":640},{"url":"mid","width":300},{"url":"tiny","width":64}]);
        assert_eq!((image(&images, true), image(&images, false)), ("mid".to_string(), "big".to_string()));
        let track = json!({"uri":"spotify:track:1","name":"n","artists":[{"name":"a"},{"name":"b"}],"duration_ms":5,"album":{"name":"al","images":images}});
        let page = json!({"items":[{"item":track},{"track":track},track,null,{"item":{"uri":"spotify:local:x","is_local":true}}]});
        let rows = songs(&page, &Value::Null);
        assert_eq!(rows.len(), 3);
        assert_eq!((rows[0]["artists"].as_str(), rows[0]["album"].as_str(), rows[0]["cover"].as_str()), (Some("a, b"), Some("al"), Some("mid")));
        assert_eq!(playlist(&json!({"uri":"u","name":"n","items":{"total":1}})).unwrap()["sub"], "1 song");
        assert!(playlist(&Value::Null).is_none());
        assert_eq!(id_of("spotify:album:abc12"), Some("abc12"));
        assert_eq!(id_of("spotify:album:../me"), None);
        let uris = vec!["spotify:track:1".to_string(), "spotify:track:2".to_string()];
        assert_eq!(play_bodies(Some("c"), "spotify:track:1", &uris).len(), 2);
        assert_eq!(play_bodies(None, "spotify:track:9", &uris)[0]["uris"], json!(["spotify:track:9"]));
    }
    #[test]
    fn update_channel() {
        let sha = "A".repeat(64);
        let v = json!({"url":"/u/lucid/t/f/a/b/lucid.exe","sha256":sha,"size":1_000_000});
        let r = release("https://host/u/lucid/t/windows.json", &v).unwrap();
        assert_eq!((r.url.as_str(), r.sha256), ("https://host/u/lucid/t/f/a/b/lucid.exe", "a".repeat(64)));
        assert!(release("https://host/u/x", &json!({"url":"https://evil/x","sha256":sha,"size":1_000_000})).is_none());
        assert_eq!(hex(&[0, 255]), "00ff");
        assert_eq!(r.version, None);
        let with = json!({"url":"/u/x","sha256":sha,"size":1_000_000,"version":"0.3.10"});
        assert_eq!(release("https://host/u/x", &with).unwrap().version, Some([0, 3, 10]));
    }
    #[test]
    fn versions() {
        assert_eq!((version("v0.3.1"), version("1.20.3-beta.2"), version(" 1.2.3 ")), (Some([0, 3, 1]), Some([1, 20, 3]), Some([1, 2, 3])));
        for odd in ["", "1", "1.2", "1.2.3.4", "1..2", "x", "1.2.99999999999"] { assert_eq!(version(odd), None, "{odd}"); }
        assert!(version("0.10.0") > version("0.9.9"));
    }
    #[test]
    fn login_helpers() {
        assert_eq!(base64url(b"hello"), "aGVsbG8");
        assert_eq!(encode("a b:c"), "a%20b%3Ac");
        assert_eq!(redirect_code("GET /login?code=abc&state=s1 HTTP/1.1", "s1").as_deref(), Some("abc"));
        assert_eq!(redirect_code("GET /login?code=abc&state=bad HTTP/1.1", "s1"), None);
        assert_eq!(clock(251000), "4:11");
    }
    #[test]
    fn codes() {
        let id = "0123456789abcdef0123456789ABCDEF";
        assert_eq!(client_id(&format!(" {id}\r\n")).as_deref(), Some("0123456789abcdef0123456789abcdef"));
        for odd in ["", "abc", &id[1..], &format!("{id}0"), &id.replace('a', "g"), &id.replace("ab", "é")] { assert_eq!(client_id(odd), None, "{odd}"); }
        assert_eq!(api_key(" AQ_key-1.x~\n"), Some("AQ_key-1.x~"));
        for odd in ["", "  ", "two words", "a\nb", "schlüssel", &"k".repeat(4097)] { assert_eq!(api_key(odd), None, "{odd}"); }
    }
    #[test]
    fn only_these_pages_open() {
        assert_eq!(address("song", "spotify:track:2fFl").as_deref(), Some("https://open.spotify.com/track/2fFl"));
        for (what, uri) in [("song", "spotify:album:2fFl"), ("song", "spotify:track:../x"), ("song", "spotify:track:"), ("song", ""), ("https://example.com", ""), ("", "")] {
            assert_eq!(address(what, uri), None, "{what} {uri}");
        }
        for what in ["dashboard", "soloist", "privacy"] { assert!(address(what, "").unwrap().starts_with("https://")); }
    }
    #[test]
    fn the_first_folder_stays() {
        let base = std::env::temp_dir().join(format!("lucid-folder-{}", std::process::id()));
        std::fs::create_dir_all(&base).unwrap();
        assert_eq!(folder_in(&base), base.join("lucid"));
        std::fs::create_dir(base.join("lucid")).unwrap();
        assert_eq!(folder_in(&base), base.join("lucid"));
        std::fs::create_dir(base.join("Needle")).unwrap();
        assert_eq!(folder_in(&base), base.join("Needle"));
        std::fs::remove_dir_all(&base).unwrap();
    }
}

/// Why Spotify's Web API did not do what was asked.
#[derive(Clone, Debug, PartialEq)]
pub enum Fail {
    /// The sign-in no longer works; only signing in again helps.
    SignedOut,
    /// Nothing, or only part of an answer, came back.
    Offline,
    Status(u16),
    /// Too many requests; the number is how many seconds Spotify asks us to wait.
    Slow(u64),
    /// The list goes on past this many rows.
    Cut(usize),
    /// Something newer took over, so nobody needs to hear about it.
    Cancelled,
    Other(String),
}

impl std::fmt::Display for Fail {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Fail::SignedOut => f.write_str("Spotify signed you out. Press Connect Spotify to sign in again."),
            Fail::Offline => f.write_str("Could not reach Spotify."),
            Fail::Status(c) => write!(f, "Spotify said {c}."),
            Fail::Slow(s) if *s > 120 => write!(f, "Spotify is asking us to slow down. Try again in {} minutes.", s.div_ceil(60)),
            Fail::Slow(_) => f.write_str("Spotify is asking us to slow down. Try again in a minute."),
            Fail::Cut(n) => write!(f, "Only the first {n} songs are shown."),
            Fail::Cancelled => f.write_str("Cancelled."),
            Fail::Other(s) => f.write_str(s),
        }
    }
}

impl Fail {
    /// True when the same request may well work later.
    pub fn temporary(&self) -> bool { matches!(self, Fail::Offline | Fail::Slow(_) | Fail::Status(500..=599)) }
    /// Seconds to wait before try number `tries` + 1: 2, 4, 8 and so on up to a minute, or longer if Spotify says so.
    pub fn wait(&self, tries: u32) -> u64 {
        let ours = 2u64 << tries.min(5);
        match self { Fail::Slow(s) => ours.min(60).max(*s), _ => ours.min(60) }
    }
}

/// True when the token endpoint says the saved sign-in is dead, rather than just being unwell.
pub fn login_dead(status: u16, body: &str) -> bool {
    status == 400 && serde_json::from_str::<Value>(body).is_ok_and(|v| v["error"] == "invalid_grant")
}

/// A complete answer. Only a change may come back without one; a list must be readable.
pub fn reply(method: &str, body: &str) -> Option<Value> {
    match serde_json::from_str(body) {
        Ok(v) => Some(v),
        Err(_) if method != "GET" => Some(Value::Null),
        Err(_) => None,
    }
}

/// What Spotify's redirect says went wrong, only if the `state` is the one we sent.
pub fn redirect_error(request_line: &str, state: &str) -> Option<String> {
    let query = request_line.split_whitespace().nth(1)?.strip_prefix("/login?")?;
    let get = |k: &str| query.split('&').find_map(|p| p.strip_prefix(k)?.strip_prefix('='));
    if get("state")? != state { return None; }
    get("error").map(|e| e.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_').take(40).collect())
}

/// Liked Songs from the saved copy and Spotify's newest page, or None if only loading all of it will do.
/// New songs go on top, so the copy still holds when the page is just some new ones followed by its own start.
pub fn merge_liked(old: &[Value], old_total: u64, top: &[Value], total: u64) -> Option<Vec<Value>> {
    let new = usize::try_from(total.checked_sub(old_total)?).ok()?;
    let known = top.get(new..)?;
    if known.is_empty() && !old.is_empty() { return None; }
    let same = known.len() <= old.len() && known.iter().zip(old).all(|(a, b)| a["uri"] == b["uri"]);
    same.then(|| top[..new].iter().chain(old).cloned().collect())
}

#[cfg(test)]
mod web_tests {
    use super::*;
    fn rows(names: &str) -> Vec<Value> { names.chars().map(|c| json!({ "uri": c.to_string() })).collect() }
    #[test]
    fn failures() {
        assert!(login_dead(400, r#"{"error":"invalid_grant","error_description":"Refresh token revoked"}"#));
        assert!(!login_dead(400, r#"{"error":"invalid_client"}"#) && !login_dead(503, r#"{"error":"invalid_grant"}"#) && !login_dead(400, "<html>"));
        assert!(Fail::Offline.temporary() && Fail::Status(502).temporary() && Fail::Slow(5).temporary());
        assert!(!Fail::Status(403).temporary() && !Fail::SignedOut.temporary());
        assert_eq!([0, 1, 4, 5, 90].map(|n| Fail::Offline.wait(n)), [2, 4, 32, 60, 60]);
        assert_eq!((Fail::Slow(3600).wait(0), Fail::Slow(1).wait(0)), (3600, 2));
    }
    #[test]
    fn answers() {
        assert_eq!((reply("GET", ""), reply("GET", r#"{"items":[1"#)), (None, None));
        assert_eq!((reply("PUT", ""), reply("DELETE", "odd")), (Some(Value::Null), Some(Value::Null)));
        assert_eq!(reply("GET", "[true]"), Some(json!([true])));
        assert_eq!(redirect_error("GET /login?error=access_denied&state=s HTTP/1.1", "s").as_deref(), Some("access_denied"));
        assert_eq!(redirect_error("GET /login?error=access_denied&state=x HTTP/1.1", "s"), None);
        assert_eq!(redirect_error("GET /login?code=c&state=s HTTP/1.1", "s"), None);
    }
    #[test]
    fn liked_copy() {
        let merged = |old: &str, was, top: &str, now| merge_liked(&rows(old), was, &rows(top), now).map(|v| v.iter().map(|r| r["uri"].as_str().unwrap().to_string()).collect::<String>());
        assert_eq!(merged("abcde", 5, "abc", 5).as_deref(), Some("abcde"));
        assert_eq!(merged("abcde", 5, "xya", 7).as_deref(), Some("xyabcde"));
        assert_eq!(merged("abcde", 5, "xyz", 8), None); // no overlap left
        assert_eq!(merged("abcde", 5, "abc", 4), None); // something further down is gone
        assert_eq!(merged("abcde", 5, "xab", 5), None); // one gone, one new
        assert_eq!(merged("abcde", 5, "xya", 6), None); // one gone, two new
        assert_eq!(merged("", 0, "", 0).as_deref(), Some(""));
        assert_eq!(merged("", 0, "ab", 2).as_deref(), Some("ab"));
        assert_eq!(merged("", 0, "abc", 90), None);
    }
}
