//! Replaces this exe with the newest build from a private channel, and goes back if that one fails.
//! `lucid::swap` moves the files, `lucid::signed` says which builds may come in.
use lucid::notes::stamped;
use lucid::swap::{sha, Boot, Real, Swap};
use lucid::{folder, now_ms, signed, version};
use std::fs::File;
use std::io::Read;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

/// Only set for the author's own installs. A build without it never goes looking for a new one.
const CHANNEL: Option<&str> = option_env!("LUCID_UPDATE_URL");

/// Held while this process runs a build that still has to prove itself.
static TRIAL: Mutex<Option<File>> = Mutex::new(None);

/// Where lucid keeps its logs and the locks it shares with update-soloist.ps1.
pub fn home() -> PathBuf {
    let dir = folder("LOCALAPPDATA");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

fn log(line: &str) { stamped(&home().join("update.log"), 64 << 10, line); }
fn swap() -> Result<Swap<Real>, String> { std::env::current_exe().map(|e| Swap::new(Real, &e)).map_err(|e| e.to_string()) }

fn fetch(url: &str, most: u64) -> Result<Vec<u8>, String> {
    let tls = native_tls::TlsConnector::new().map_err(|e| e.to_string())?;
    // No limit on the whole download, only on silence, so a slow line gets there too.
    let agent = ureq::AgentBuilder::new().tls_connector(std::sync::Arc::new(tls)).timeout_connect(Duration::from_secs(20)).timeout_read(Duration::from_secs(60)).build();
    let mut bytes = Vec::new();
    // The address holds the update token, so it stays out of the log.
    let hide = |e: ureq::Error| match e { ureq::Error::Status(code, _) => format!("the shelf answered {code}"), ureq::Error::Transport(t) => format!("no connection to the shelf ({})", t.kind()) };
    agent.get(url).call().map_err(hide)?.into_reader().take(most).read_to_end(&mut bytes).map_err(|e| format!("the download broke off: {e}"))?;
    Ok(bytes)
}

/// True when a new build is in place and will run at the next start.
pub fn apply() -> Result<bool, String> {
    let result = check();
    match &result {
        Ok(true) => log("a new build is in place and runs from the next start"),
        Ok(false) => {}
        Err(e) => log(&format!("update failed: {e}")),
    }
    result
}

fn check() -> Result<bool, String> {
    let Some(channel) = CHANNEL.filter(|c| c.starts_with("https://")) else { return Ok(false) };
    lucid::swap::check(&swap()?, channel, version(env!("CARGO_PKG_VERSION")).unwrap_or_default(), &signed::PUBLIC, now_ms() / 1000, fetch)
}

/// First thing in every start. True when the last build was put back and started instead of this one.
pub fn start() -> bool {
    // These never open the page, so they prove nothing.
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| matches!(a.as_str(), "--update-now" | "--probe" | "--shot")) { return false; }
    let Ok(swap) = swap() else { return false };
    let Some(lock) = swap.lock() else { return false };
    match swap.boot(now_ms() / 1000, || std::fs::read(swap.exe()).ok().map(|b| sha(&b))) {
        Boot::Normal => false,
        Boot::Trial => { *TRIAL.lock().unwrap() = Some(lock); false }
        Boot::Restored => {
            drop(lock);
            log("the new build did not get its page up last time, so the one before it is back");
            let mut before = std::process::Command::new(swap.exe());
            before.args(["--after", &std::process::id().to_string()]);
            if args.iter().any(|a| a == "--min") { before.arg("--min"); }
            before.spawn().map_err(|e| log(&format!("it would not start: {e}"))).is_ok()
        }
    }
}

/// The page came up, so this build works.
pub fn healthy() {
    if let Some(_lock) = TRIAL.lock().unwrap().take() { if let Ok(s) = swap() { s.proved(); } }
}

/// This start ended without a window of its own: lucid was open already, or WebView2 is missing.
pub fn no_window() {
    if let Some(_lock) = TRIAL.lock().unwrap().take() { if let Ok(s) = swap() { s.not_counted(); } }
}
