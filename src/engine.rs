//! Runs Spotify's Soloist out of sight and keeps it running; `lucid::link` does the talking.
use crate::update::home;
use lucid::folder;
use lucid::link::{housekeeping, Outlet, Session, TIMING};
use lucid::notes::{note, stamped};
use serde_json::Value;
use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, sync_channel, Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::ERROR_SHARING_VIOLATION;
use windows_sys::Win32::System::JobObjects::*;

pub use lucid::link::Shared;

/// What Spotify calls this PC in its list of devices.
pub const DEVICE: &str = "lucid";
/// Spotify wants the same one at every start, so lucid's first name stays here.
const INTEGRATOR: &str = "Needle";

/// What the window wants from the engine.
pub enum Order {
    /// For the engine as it is, if one is running.
    Say(Value),
    /// The user's Soloist API key, for the engine to keep.
    Key(String),
}

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
/// Travels inside the exe, so the weekly task on the PC gets a new one with each update of lucid.
const SCRIPT: &str = include_str!("../scripts/update-soloist.ps1");
const LOG_SIZE: u64 = 128 << 10;

fn local() -> PathBuf { PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()) }
fn exe() -> PathBuf { local().join("Programs/Soloist/soloist.exe") }
/// Where the engine keeps its key and its own sign-in.
fn data() -> PathBuf { local().join("soloist/data") }
fn log_path() -> PathBuf { home().join("engine.log") }
fn log(line: &str) { stamped(&log_path(), LOG_SIZE, line); }
fn volume_path() -> PathBuf { folder("APPDATA").join("volume.txt") }

/// The engine must never outlive the window, even if lucid is killed.
unsafe fn tie(child: &Child) {
    static JOB: OnceLock<usize> = OnceLock::new();
    let job = *JOB.get_or_init(|| {
        let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        SetInformationJobObject(job, JobObjectExtendedLimitInformation, &info as *const _ as *const _, std::mem::size_of_val(&info) as u32);
        job as usize
    });
    AssignProcessToJobObject(job as _, child.as_raw_handle() as _);
}

/// A file only one program can have open. update-soloist.ps1 opens the same ones; a crash lets go of them too.
/// `None` means the script has it.
fn hold(name: &str) -> Option<Option<File>> {
    match OpenOptions::new().read(true).write(true).create(true).truncate(false).share_mode(0).open(home().join(name)) {
        Ok(f) => Some(Some(f)),
        Err(e) if e.raw_os_error() == Some(ERROR_SHARING_VIOLATION as i32) => None,
        // A lock that can't be made must not keep the music off.
        Err(_) => Some(None),
    }
}

/// Why there is no engine to talk to. `NoKey` comes with what to tell the user, if there is more to say than that.
enum Stop { Expired, Missing, NoKey(String), Other(String) }

/// What to do when the engine was not let in with its key. It goes on running.
type Refused = Arc<dyn Fn() + Send + Sync>;

/// Everything the engine prints goes to the log. The pipe has to be read to the end, or the engine would block on it.
/// `no_key` turns true when it says that its API key is missing.
fn keep(output: impl Read + Send + 'static, no_key: &Arc<AtomicBool>, refused: &Refused) -> std::thread::JoinHandle<()> {
    let (no_key, refused) = (no_key.clone(), refused.clone());
    std::thread::spawn(move || {
        let mut lines = BufReader::new(output);
        let mut line = Vec::new();
        while matches!(lines.read_until(b'\n', &mut line), Ok(n) if n > 0) {
            let text = String::from_utf8_lossy(&line);
            if text.starts_with("Error") && text.contains("API key") { no_key.store(true, Ordering::SeqCst); }
            if text.contains("make sure the API key is valid") { refused(); }
            note(&log_path(), LOG_SIZE, text.trim_end());
            line.clear();
        }
    })
}

/// What an engine that ended by itself died of. Exit code 10 is Spotify's word for an expired build.
fn cause(status: ExitStatus, no_key: bool) -> Stop {
    match status.code() {
        Some(10) => Stop::Expired,
        _ if no_key => Stop::NoKey(String::new()),
        _ => Stop::Other(format!("The engine stopped ({status}).")),
    }
}

/// Gives the engine its key through a pipe, where no list of processes shows it. lucid keeps no copy.
fn save_key(key: &str) -> Result<(), Stop> {
    let odd = |e: std::io::Error| Stop::NoKey(format!("The API key could not be saved: {e}"));
    let _ = std::fs::create_dir_all(data());
    let mut child = Command::new(exe()).args(["setup-api-key", "-D"]).arg(data()).creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(odd)?;
    unsafe { tie(&child) };
    if let Some(mut pipe) = child.stdin.take() { let _ = pipe.write_all(format!("{key}\n").as_bytes()); }
    let began = Instant::now();
    while began.elapsed() < Duration::from_secs(20) {
        match child.try_wait().map_err(odd)? {
            Some(s) if s.success() => return Ok(()),
            Some(s) if s.code() == Some(10) => return Err(Stop::Expired),
            Some(s) => return Err(Stop::NoKey(format!("Spotify's engine did not take the API key ({s})."))),
            None => std::thread::sleep(Duration::from_millis(50)),
        }
    }
    let _ = child.kill();
    let _ = child.wait();
    Err(Stop::NoKey("Spotify's engine did not answer when it got the API key.".into()))
}

fn start(volume: Option<u32>, refused: &Refused) -> Result<(Child, u16), Stop> {
    // On a new PC the key comes first: getting one is where the user agrees to Spotify's terms for the engine.
    if !exe().is_file() { return Err(if data().is_dir() { Stop::Missing } else { Stop::NoKey(String::new()) }); }
    let port_file = data().join("ws.port");
    let _ = std::fs::remove_file(&port_file);
    let mut command = Command::new(exe());
    command.args(["-n", DEVICE, "--integrator-name", INTEGRATOR, "-w", "127.0.0.1:0", "-z", "500", "-D"]).arg(data());
    if let Some(v) = volume { command.args(["-i", &v.to_string()]); }
    let mut child = command.creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped())
        .spawn().map_err(|e| Stop::Other(format!("The engine would not start: {e}")))?;
    unsafe { tie(&child) };
    let no_key = Arc::default();
    let readers = [child.stdout.take().map(|p| keep(p, &no_key, refused)), child.stderr.take().map(|p| keep(p, &no_key, refused))];
    let began = Instant::now();
    while began.elapsed() < Duration::from_secs(15) {
        if let Some(port) = std::fs::read_to_string(&port_file).ok().and_then(|t| t.trim().parse().ok()) { return Ok((child, port)); }
        if let Ok(Some(status)) = child.try_wait() {
            // Its last words may still be on the way.
            let ended = Instant::now();
            while readers.iter().flatten().any(|r| !r.is_finished()) && ended.elapsed() < Duration::from_secs(1) { std::thread::sleep(Duration::from_millis(10)); }
            return Err(cause(status, no_key.load(Ordering::SeqCst)));
        }
        std::thread::sleep(Duration::from_millis(30));
    }
    let _ = child.kill();
    let _ = child.wait();
    Err(Stop::Other("The engine did not answer.".into()))
}

/// Puts this build's update script where the weekly task looks for it.
fn script() -> Result<PathBuf, String> {
    let path = local().join("Programs/Soloist/update-soloist.ps1");
    if std::fs::read(&path).is_ok_and(|now| now == SCRIPT.as_bytes()) { return Ok(path); }
    let written = std::fs::create_dir_all(path.parent().unwrap_or(&path)).and_then(|()| std::fs::write(&path, SCRIPT));
    if let Err(e) = written { log(&format!("lucid: could not write {}: {e}", path.display())); }
    if path.is_file() { Ok(path) } else { Err("its update script is missing".into()) }
}

/// Runs the update script and waits for it.
fn renew() -> Result<(), String> {
    let path = script()?;
    let mut child = Command::new("powershell.exe").args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"]).arg(path)
        // Started from PowerShell 7, lucid inherits its modules, and this older one can't load them.
        .env_remove("PSModulePath")
        .creation_flags(CREATE_NO_WINDOW).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null())
        .spawn().map_err(|e| format!("its update script would not start: {e}"))?;
    let began = Instant::now();
    while began.elapsed() < Duration::from_secs(40 * 60) {
        match child.try_wait() {
            Ok(Some(s)) if s.success() => return Ok(()),
            Ok(Some(_)) => return Err("engine-update.log says why".into()),
            _ => std::thread::sleep(Duration::from_millis(500)),
        }
    }
    let _ = child.kill();
    Err("it took too long".into())
}

/// After a failed update, the next try is this far off. Each one downloads the whole engine.
const AGAIN: Duration = Duration::from_secs(3 * 3600);
/// The same while there is no engine at all.
const SOON: Duration = Duration::from_secs(600);

/// Keeps one engine running for as long as the window is open.
pub fn run(shared: Arc<Mutex<Shared>>, orders: Receiver<Order>, changed: impl Fn() + Send + 'static) {
    let (wake, woken) = sync_channel(1);
    let outlet = Arc::new(Outlet::default());
    let closing = Arc::new(AtomicBool::new(false));
    let running: Arc<Mutex<Option<Child>>> = Arc::default();
    let mut volume: Option<u32> = std::fs::read_to_string(volume_path()).ok().and_then(|t| t.trim().parse().ok()).filter(|v| *v <= 100);
    if let Some(v) = volume { shared.lock().unwrap().player.volume = v; }

    let s = shared.clone();
    std::thread::spawn(move || {
        let mut playing: Option<File> = None;
        let changed = || {
            // The weekly update waits for as long as this file is held.
            let on = { let g = s.lock().unwrap(); g.player.playing && g.player.active };
            if !on { playing = None; } else if playing.is_none() { playing = hold("playing.lock").flatten(); }
            changed();
        };
        housekeeping(&s, woken, changed, |v| {
            let _ = std::fs::create_dir_all(volume_path().parent().unwrap_or(&volume_path()));
            let _ = std::fs::write(volume_path(), v.to_string());
        });
    });
    let (o, c, r) = (outlet.clone(), closing.clone(), running.clone());
    let (give, keys) = channel();
    std::thread::spawn(move || {
        let end = || if let Some(child) = r.lock().unwrap().as_mut() { let _ = child.kill(); };
        for order in orders {
            match order {
                Order::Say(command) => { o.send(command); }
                // A running engine can't be given another key.
                Order::Key(key) => if give.send(key).is_ok() { end(); },
            }
        }
        c.store(true, Ordering::SeqCst);
        end();
    });

    let wake = move || { let _ = wake.try_send(()); };
    let say = |trouble: &str| { shared.lock().unwrap().stopped(trouble); wake(); };
    let refused: Refused = { let (s, wake) = (shared.clone(), wake.clone()); Arc::new(move || { s.lock().unwrap().refused(); wake(); }) };
    // Nothing is put on a PC without the engine before the user has asked for it.
    if exe().is_file() { let _ = script(); }
    let (mut wait, mut updated) = (2, None::<Instant>);
    // The key the user has just entered, until an engine has it.
    let mut key: Option<String> = None;
    // What was wrong with the last one. It stays on screen until another one comes.
    let mut wrong = String::new();
    while !closing.load(Ordering::SeqCst) {
        // While the script swaps the engine there is nothing to start.
        let began = Instant::now();
        let mut lock = hold("engine.lock");
        while lock.is_none() && began.elapsed() < Duration::from_secs(600) {
            say("Updating Spotify's engine…");
            std::thread::sleep(Duration::from_secs(1));
            lock = hold("engine.lock");
        }
        let started = match key.take() {
            None => start(volume, &refused),
            Some(k) => match if exe().is_file() { save_key(&k) } else { Err(Stop::Missing) } {
                Ok(()) => start(volume, &refused),
                Err(stop) => {
                    // First an engine that runs, then its key.
                    if matches!(stop, Stop::Missing | Stop::Expired) { key = Some(k); }
                    Err(stop)
                }
            },
        };
        drop(lock);
        match started {
            Ok((child, port)) => {
                *running.lock().unwrap() = Some(child);
                shared.lock().unwrap().no_key = false;
                wrong.clear();
                let kill = || if let Some(child) = running.lock().unwrap().as_mut() { let _ = child.kill(); };
                // A key entered while this engine was starting: it has to end again.
                if let Ok(k) = keys.try_recv() { key = Some(k); kill(); }
                let began = Instant::now();
                let end = Session { shared: &shared, outlet: &outlet, timing: TIMING, wake: &wake, log: &log, hung: &kill }.run(port);
                kill();
                if let Some(mut child) = running.lock().unwrap().take() { let _ = child.wait(); }
                if closing.load(Ordering::SeqCst) { return; }
                log(&format!("lucid: the engine ended after {} s: {end}", began.elapsed().as_secs()));
                if began.elapsed() > Duration::from_secs(60) { wait = 2; updated = None; }
                volume = shared.lock().unwrap().volume.or(volume);
                say("Restarting the engine…");
            }
            Err(Stop::Other(e)) => { log(&format!("lucid: {e}")); say(&e); }
            Err(Stop::NoKey(why)) => {
                if !why.is_empty() { wrong = why; }
                { let mut s = shared.lock().unwrap(); s.no_key = true; s.starting = false; }
                say(&wrong);
                // Looked at again now and then, because the key can also be set up by hand.
                match keys.recv_timeout(Duration::from_secs(60)) {
                    Ok(k) => {
                        key = Some(k);
                        wrong.clear();
                        { let mut s = shared.lock().unwrap(); s.no_key = false; s.starting = true; }
                        say("");
                    }
                    Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => return,
                }
                continue;
            }
            Err(stop) => {
                let expired = matches!(stop, Stop::Expired);
                let (what, step, now, again, later) = if expired { ("Spotify's engine expired.", "update", "Spotify's engine expired. Updating it now…", AGAIN, "a few hours") }
                    else { ("Spotify's engine is not installed.", "download", "Downloading Spotify's engine…", SOON, "ten minutes") };
                let why = if updated.is_some_and(|t| t.elapsed() < again) { "Spotify has no newer one yet".to_string() } else {
                    updated = Some(Instant::now());
                    say(now);
                    match renew() { Ok(()) => continue, Err(e) => e }
                };
                log(&format!("lucid: {what} {why}"));
                say(&format!("{what} The {step} failed: {why}. Trying again in {later}."));
                // Someone may also put a new engine there by hand, or the weekly task may.
                let stamp = || std::fs::metadata(exe()).and_then(|m| m.modified()).ok();
                let old = stamp();
                while updated.is_some_and(|t| t.elapsed() < again) && stamp() == old {
                    match keys.recv_timeout(Duration::from_secs(20)) {
                        // Entering the key again is how a user asks for another try.
                        Ok(k) => { key = Some(k); updated = None; }
                        Err(RecvTimeoutError::Timeout) => {}
                        Err(RecvTimeoutError::Disconnected) => return,
                    }
                }
                continue;
            }
        }
        if key.is_none() {
            match keys.recv_timeout(Duration::from_secs(wait)) {
                Ok(k) => key = Some(k),
                Err(RecvTimeoutError::Timeout) => wait = (wait * 2).min(60),
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    }
}
