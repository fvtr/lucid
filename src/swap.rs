//! Puts a new lucid.exe in place, and the old one back if the new one never gets its page up.
//!
//! Next to lucid.exe there can be:
//!   lucid.new        a checked download, on its way in
//!   lucid.old        the build before this one, kept until this one has proved itself
//!   lucid.trial      what is being tried: "<sha256> <times started> <done?>"
//!   lucid.bad        builds that failed: "<sha256> <unix time>" a line
//!   lucid.junk-*     files Windows would not let go of yet
//!   lucid.lock       held while someone changes any of these, and for as long as a trial runs
use crate::{hex, release, signed, Version};
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{Result, Write};
use std::path::{Path, PathBuf};

/// Every change to the folder goes through here, so the tests can pull the plug at any of them.
pub trait Disk {
    fn write(&self, path: &Path, bytes: &[u8]) -> Result<()>;
    fn rename(&self, from: &Path, to: &Path) -> Result<()>;
    fn link(&self, from: &Path, to: &Path) -> Result<()>;
    fn remove(&self, path: &Path) -> Result<()>;
    /// Waits out a virus scanner that is looking at a file.
    fn wait(&self) {}
}

pub struct Real;
impl Disk for Real {
    fn write(&self, path: &Path, bytes: &[u8]) -> Result<()> {
        let mut f = File::create(path)?;
        f.write_all(bytes)?;
        f.sync_all()
    }
    fn rename(&self, from: &Path, to: &Path) -> Result<()> { std::fs::rename(from, to) }
    fn link(&self, from: &Path, to: &Path) -> Result<()> { std::fs::hard_link(from, to) }
    fn remove(&self, path: &Path) -> Result<()> { std::fs::remove_file(path) }
    fn wait(&self) { std::thread::sleep(std::time::Duration::from_millis(250)); }
}

#[derive(Clone, Debug, PartialEq)]
struct Trial { sha: String, starts: u32, done: bool }

impl Trial {
    fn read(path: &Path) -> Option<Trial> {
        let text = std::fs::read_to_string(path).ok()?;
        let mut w = text.split_whitespace();
        let (sha, starts, done) = (w.next()?, w.next()?.parse().ok()?, w.next()? == "done");
        (sha.len() == 64).then(|| Trial { sha: sha.into(), starts, done })
    }
}

#[derive(Debug, PartialEq)]
pub enum Boot {
    /// Nothing is on trial.
    Normal,
    /// This build still has to prove itself: hold the lock until `proved` or `not_counted`.
    Trial,
    /// The build before is back at lucid.exe. Start that one and leave.
    Restored,
}

pub struct Swap<D: Disk> { pub disk: D, exe: PathBuf }

impl<D: Disk> Swap<D> {
    /// `exe` is lucid.exe, also when the caller runs from the file it used to be.
    pub fn new(disk: D, exe: &Path) -> Swap<D> { Swap { disk, exe: exe.with_extension("exe") } }

    pub fn exe(&self) -> &Path { &self.exe }
    fn at(&self, ext: &str) -> PathBuf { self.exe.with_extension(ext) }
    fn junk(&self) -> PathBuf {
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        self.at(&format!("junk-{}-{}-{}", crate::now_ms(), std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)))
    }

    /// The lock, unless another lucid holds it. It is let go when the file closes, also by a crash.
    pub fn lock(&self) -> Option<File> {
        let f = File::options().create(true).truncate(false).write(true).open(self.at("lock")).ok()?;
        f.try_lock().ok().map(|()| f)
    }

    fn mark(&self, t: &Trial) -> Result<()> {
        // Written beside and renamed, so it is never half a line.
        let draft = self.at("trial-new");
        self.disk.write(&draft, format!("{} {} {}\n", t.sha, t.starts, if t.done { "done" } else { "trial" }).as_bytes())?;
        self.disk.rename(&draft, &self.at("trial"))
    }

    /// Makes sure nothing is at `path`. Windows won't delete a program that runs, but will rename it.
    fn clear(&self, path: &Path) -> Result<()> {
        if !path.exists() { return Ok(()); }
        self.disk.remove(path).or_else(|_| self.disk.rename(path, &self.junk()))
    }

    fn patiently(&self, from: &Path, to: &Path) -> Result<()> {
        for _ in 0..12 {
            if self.disk.rename(from, to).is_ok() { return Ok(()); }
            self.disk.wait();
        }
        self.disk.rename(from, to)
    }

    /// Puts `from` at lucid.exe and leaves what was there at `keep`. After an error lucid.exe is what it was.
    fn exchange(&self, from: &Path, keep: &Path) -> Result<()> {
        if self.disk.link(&self.exe, keep).is_ok() {
            // With a second name on the running file, the first can be replaced in one step, where Windows allows that:
            // then a power cut finds the old build or the new one, never neither.
            if self.disk.rename(from, &self.exe).is_ok() { return Ok(()); }
            let aside = self.junk();
            self.disk.rename(&self.exe, &aside)?;
            return self.patiently(from, &self.exe).inspect_err(|_| { let _ = self.patiently(&aside, &self.exe); });
        }
        self.disk.rename(&self.exe, keep)?;
        self.patiently(from, &self.exe).inspect_err(|_| { let _ = self.patiently(keep, &self.exe); })
    }

    /// Puts a checked download in place, to run from the next start on.
    pub fn install(&self, bytes: &[u8], sha: &str) -> Result<()> {
        let (new, old) = (self.at("new"), self.at("old"));
        self.clear(&new)?;
        self.clear(&old)?;
        let done = self.disk.write(&new, bytes)
            .and_then(|()| self.mark(&Trial { sha: sha.into(), starts: 0, done: false }))
            .and_then(|()| self.exchange(&new, &old));
        if done.is_err() { self.clean(); }
        done
    }

    /// Whether lucid.exe is a new build that nobody has started yet. `sha` is what lucid.exe is now.
    pub fn waiting(&self, sha: &str) -> Option<bool> {
        Trial::read(&self.at("trial")).filter(|t| !t.done && t.sha == sha).map(|t| t.starts == 0)
    }

    /// Removes what is left over. The mark goes last, so an unfinished clean-up is finished at the next start.
    fn clean(&self) {
        // Never with lucid.exe missing: then the leftovers are all there is.
        if !self.exe.exists() { let _ = self.patiently(&self.at("old"), &self.exe); return; }
        let _ = self.disk.remove(&self.at("new"));
        let _ = self.disk.remove(&self.at("trial-new"));
        let stem = format!("{}.junk-", self.exe.file_stem().unwrap_or_default().to_string_lossy());
        for f in self.exe.parent().and_then(|d| std::fs::read_dir(d).ok()).into_iter().flatten().flatten() {
            if f.file_name().to_string_lossy().starts_with(&stem) { let _ = self.disk.remove(&f.path()); }
        }
        if self.clear(&self.at("old")).is_ok() { let _ = self.disk.remove(&self.at("trial")); }
    }

    /// At every start of the window, with the lock held. `sha` works out what lucid.exe is now.
    pub fn boot(&self, now_s: u64, sha: impl Fn() -> Option<String>) -> Boot {
        let old = self.at("old");
        let mut trial = Trial::read(&self.at("trial"));
        if !old.exists() || trial.as_ref().is_some_and(|t| t.done) { self.clean(); return Boot::Normal; }
        let Some(sha) = sha() else { return Boot::Normal };
        // lucid up to 0.3.1 leaves the build before without a mark.
        let t = trial.get_or_insert_with(|| Trial { sha: sha.clone(), starts: 0, done: false });
        // The power went before the new build was in place.
        if t.sha != sha { self.clean(); return Boot::Normal; }
        if t.starts > 0 && self.restore(&sha, now_s).is_ok() { return Boot::Restored; }
        t.starts += 1;
        let _ = self.mark(t);
        Boot::Trial
    }

    fn restore(&self, sha: &str, now_s: u64) -> Result<()> {
        let mut bad: Vec<String> = std::fs::read_to_string(self.at("bad")).unwrap_or_default().lines().rev().take(20).map(str::to_string).collect();
        bad.reverse();
        bad.push(format!("{sha} {now_s}\n"));
        self.exchange(&self.at("old"), &self.junk())?;
        let _ = self.disk.write(&self.at("bad"), bad.join("\n").as_bytes());
        let _ = self.disk.remove(&self.at("trial"));
        Ok(())
    }

    /// The page came up: this build stays.
    pub fn proved(&self) {
        if let Some(t) = Trial::read(&self.at("trial")) { let _ = self.mark(&Trial { done: true, ..t }); }
        self.clean();
    }

    /// This start never got to open a window (lucid was open already), so it says nothing about the build.
    pub fn not_counted(&self) {
        if let Some(t) = Trial::read(&self.at("trial")) { let _ = self.mark(&Trial { starts: 0, ..t }); }
    }

    /// A build that failed gets one more chance a day later, in case it was only the PC being switched off.
    pub fn is_bad(&self, sha: &str, now_s: u64) -> bool {
        let text = std::fs::read_to_string(self.at("bad")).unwrap_or_default();
        let times: Vec<u64> = text.lines().filter_map(|l| l.strip_prefix(sha)?.trim().parse().ok()).collect();
        times.len() > 1 || times.iter().any(|t| now_s < t + 86_400)
    }
}

pub fn sha(bytes: &[u8]) -> String { hex(&Sha256::digest(bytes)) }

/// Asks the shelf at `channel` and installs what it has, if this is a build to take. True when a new build waits for
/// the next start. `own` is the version that runs, `public` the key builds must be signed with.
pub fn check<D: Disk>(swap: &Swap<D>, channel: &str, own: Version, public: &[u8; 32], now_s: u64, fetch: impl Fn(&str, u64) -> std::result::Result<Vec<u8>, String>) -> std::result::Result<bool, String> {
    // Held by a build on trial (this one, just after an update) or by another lucid that is updating.
    let Some(_lock) = swap.lock() else { return Ok(false) };
    let now = sha(&std::fs::read(swap.exe()).map_err(|e| format!("lucid.exe can't be read: {e}"))?);
    if let Some(unstarted) = swap.waiting(&now) { return Ok(unstarted); }
    let answer = serde_json::from_slice(&fetch(channel, 64 << 10)?).map_err(|e| e.to_string())?;
    let latest = release(channel, &answer).ok_or("the shelf sent an odd answer")?;
    if now == latest.sha256 || swap.is_bad(&latest.sha256, now_s) { return Ok(false); }
    // A newer build that was put here by hand stays.
    if latest.version.is_some_and(|v| v < own) { return Ok(false); }
    let bytes = fetch(&latest.url, latest.size + 1)?;
    if bytes.len() as u64 != latest.size || sha(&bytes) != latest.sha256 || !bytes.starts_with(b"MZ") { return Err("the download does not match".into()); }
    let v = signed::open(&bytes, public)?;
    if v < own { return Err(format!("the shelf offers {v:?}, which is older than this build")); }
    swap.install(&bytes, &latest.sha256).map_err(|e| format!("the new build could not be put in place: {e}"))?;
    Ok(true)
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::os::unix::fs::MetadataExt;

    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Kind {
        /// Windows as documented: a running program can be renamed, but neither deleted nor replaced under any of its names.
        Strict,
        /// Windows that lets go of one name of a running program while it has another.
        Lenient,
        /// A drive without hard links.
        NoLinks,
    }
    const KINDS: [Kind; 3] = [Kind::Strict, Kind::Lenient, Kind::NoLinks];

    /// Acts like Windows with a program running, and stops doing anything after `left` changes: the power cut.
    struct Fake { kind: Kind, running: Cell<u64>, left: Cell<u32>, missing: Cell<u32>, exe: PathBuf }
    fn ino(p: &Path) -> u64 { std::fs::metadata(p).map_or(0, |m| m.ino()) }
    impl Fake {
        fn held(&self, p: &Path) -> bool {
            let id = ino(p);
            id != 0 && id == self.running.get() && !(self.kind == Kind::Lenient && std::fs::metadata(p).unwrap().nlink() > 1)
        }
        fn step(&self, ok: bool, f: impl FnOnce() -> Result<()>) -> Result<()> {
            if self.left.get() == 0 || !ok { return Err(std::io::ErrorKind::PermissionDenied.into()); }
            self.left.set(self.left.get() - 1);
            f()?;
            if !self.exe.exists() { self.missing.set(self.missing.get() + 1); }
            Ok(())
        }
    }
    impl Disk for Fake {
        fn write(&self, p: &Path, b: &[u8]) -> Result<()> { self.step(!self.held(p), || Real.write(p, b)) }
        fn rename(&self, a: &Path, b: &Path) -> Result<()> { self.step(a.exists() && !self.held(b), || Real.rename(a, b)) }
        fn link(&self, a: &Path, b: &Path) -> Result<()> { self.step(self.kind != Kind::NoLinks, || Real.link(a, b)) }
        fn remove(&self, p: &Path) -> Result<()> { self.step(p.exists() && !self.held(p), || Real.remove(p)) }
    }

    const FOREVER: u32 = 1_000_000;
    struct Pc { dir: PathBuf, swap: Swap<Fake> }
    impl Pc {
        fn new(kind: Kind) -> Pc {
            static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
            let dir = std::env::temp_dir().join(format!("lucid-swap-{}-{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
            std::fs::create_dir_all(&dir).unwrap();
            let exe = dir.join("lucid.exe");
            std::fs::write(&exe, "one").unwrap();
            let pc = Pc { swap: Swap::new(Fake { kind, running: Cell::new(ino(&exe)), left: Cell::new(FOREVER), missing: Cell::new(0), exe: exe.clone() }, &exe), dir };
            pc
        }
        fn now(&self) -> String { std::fs::read_to_string(self.swap.exe()).unwrap_or_default() }
        fn sha(&self) -> Option<String> { std::fs::read(self.swap.exe()).ok().map(|b| sha(&b)) }
        fn install(&self, build: &str) -> Result<()> { self.swap.install(build.as_bytes(), &sha(build.as_bytes())) }
        fn power(&self, left: u32) { self.swap.disk.left.set(left); }
        /// Closes whatever ran and starts lucid.exe.
        fn start(&self, now_s: u64) -> Boot {
            self.swap.disk.running.set(ino(self.swap.exe()));
            self.swap.boot(now_s, || self.sha())
        }
        fn files(&self) -> Vec<String> {
            let mut v: Vec<_> = std::fs::read_dir(&self.dir).unwrap().map(|f| f.unwrap().file_name().into_string().unwrap()).filter(|f| f != "lucid.lock").collect();
            // A second name of the running program itself takes no room and can only go once another build runs.
            v.retain(|f| !(f.starts_with("lucid.junk-") && ino(&self.dir.join(f)) == ino(self.swap.exe())));
            v.sort();
            v
        }
    }
    impl Drop for Pc { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.dir); } }

    #[test]
    fn update_proves_itself() {
        for kind in KINDS {
            let pc = Pc::new(kind);
            for (i, build) in ["two", "three", "four"].iter().enumerate() {
                pc.install(build).unwrap();
                assert_eq!((pc.now().as_str(), pc.swap.waiting(&pc.sha().unwrap())), (*build, Some(true)), "{kind:?}");
                assert_eq!(pc.start(0), Boot::Trial);
                assert_eq!(pc.swap.waiting(&pc.sha().unwrap()), Some(false));
                pc.swap.proved();
                assert_eq!(pc.start(0), Boot::Normal);
                assert_eq!(pc.files(), ["lucid.exe"], "{kind:?} after update {i}");
            }
            // Only where Windows insists is there ever a moment without lucid.exe.
            assert_eq!(pc.swap.disk.missing.get() == 0, kind == Kind::Lenient, "{kind:?}");
        }
    }

    #[test]
    fn a_broken_build_goes_back() {
        for kind in KINDS {
            let pc = Pc::new(kind);
            pc.install("broken").unwrap();
            let bad = pc.sha().unwrap();
            assert_eq!(pc.start(1000), Boot::Trial);
            // It crashed. Starting it again brings the old one back.
            assert_eq!(pc.start(1000), Boot::Restored, "{kind:?}");
            assert_eq!(pc.now(), "one");
            assert_eq!(pc.start(1000), Boot::Normal);
            assert_eq!(pc.files(), ["lucid.bad", "lucid.exe"], "{kind:?}");
            // Not again today, once more tomorrow, and then never.
            assert!(pc.swap.is_bad(&bad, 1000 + 86_399) && !pc.swap.is_bad(&bad, 1000 + 86_401) && !pc.swap.is_bad(&"0".repeat(64), 1001));
            pc.install("broken").unwrap();
            assert_eq!((pc.start(90_000), pc.start(90_000)), (Boot::Trial, Boot::Restored));
            assert!(pc.swap.is_bad(&bad, u64::MAX / 2));
            // A fixed build still gets in.
            pc.install("fixed").unwrap();
            assert_eq!(pc.start(90_001), Boot::Trial);
            pc.swap.proved();
            assert_eq!((pc.start(90_002), pc.now().as_str()), (Boot::Normal, "fixed"));
            assert_eq!(std::fs::read_dir(&pc.dir).unwrap().count(), 2, "{kind:?}: lucid.exe and lucid.bad, no second names");
        }
    }

    #[test]
    fn a_second_window_does_not_count() {
        let pc = Pc::new(Kind::Strict);
        pc.install("two").unwrap();
        for _ in 0..3 {
            assert_eq!(pc.start(0), Boot::Trial);
            pc.swap.not_counted();
        }
        assert_eq!(pc.start(0), Boot::Trial);
        pc.swap.proved();
        assert_eq!((pc.start(0), pc.now().as_str()), (Boot::Normal, "two"));
    }

    #[test]
    fn installed_by_an_older_lucid() {
        // 0.3.1 renames itself to lucid.old and leaves no mark.
        let pc = Pc::new(Kind::Strict);
        std::fs::rename(pc.dir.join("lucid.exe"), pc.dir.join("lucid.old")).unwrap();
        std::fs::write(pc.dir.join("lucid.exe"), "signed").unwrap();
        assert_eq!(pc.start(0), Boot::Trial);
        pc.swap.proved();
        assert_eq!((pc.start(0), pc.files()), (Boot::Normal, vec!["lucid.exe".to_string()]));
    }

    /// Cuts the power after every single change, in every step of an update's life, and then uses the PC normally.
    #[test]
    fn power_cuts() {
        for kind in KINDS {
            for stage in ["install", "first start", "proved", "back"] {
                for cut in 0.. {
                    let pc = Pc::new(kind);
                    if stage != "install" { pc.install("two").unwrap(); }
                    if stage == "proved" || stage == "back" { assert_eq!(pc.start(0), Boot::Trial); }
                    pc.power(cut);
                    match stage {
                        "install" => { let _ = pc.install("two"); }
                        "proved" => pc.swap.proved(),
                        _ => { pc.start(0); }
                    }
                    let whole = pc.swap.disk.left.get() > 0;
                    pc.power(FOREVER);
                    let what = format!("{kind:?}, {stage}, cut after {cut}: {:?}", pc.files());
                    if !pc.swap.exe().exists() {
                        // The one gap Windows may force on us; the weekly script (update-soloist.ps1) closes it the same way.
                        assert!(kind != Kind::Lenient && pc.dir.join("lucid.old").exists(), "{what}");
                        std::fs::rename(pc.dir.join("lucid.old"), pc.swap.exe()).unwrap();
                    }
                    assert!(["one", "two"].contains(&pc.now().as_str()), "{what}");
                    // From here on the PC works: whatever is there starts, settles and can be updated.
                    let mut starts = 0;
                    while pc.start(1) != Boot::Normal {
                        pc.swap.proved();
                        starts += 1;
                        assert!(starts < 4, "{what}");
                    }
                    assert!(["one", "two"].contains(&pc.now().as_str()), "{what}");
                    pc.install("three").unwrap_or_else(|e| panic!("{what}: {e}"));
                    assert_eq!((pc.start(2), pc.now().as_str()), (Boot::Trial, "three"), "{what}");
                    pc.swap.proved();
                    assert_eq!(pc.start(3), Boot::Normal, "{what}");
                    // A second start clears what the first could not yet delete.
                    pc.start(3);
                    assert_eq!(pc.files().iter().filter(|f| *f != "lucid.bad").collect::<Vec<_>>(), ["lucid.exe"], "{what}");
                    if whole { break; }
                    assert!(cut < 60, "{what}");
                }
            }
        }
    }

    #[test]
    fn a_failed_swap_changes_nothing() {
        // The new file can't be moved in (a virus scanner holds on to it): the running build stays, and nothing is lost.
        struct Stuck(Fake);
        impl Disk for Stuck {
            fn write(&self, p: &Path, b: &[u8]) -> Result<()> { self.0.write(p, b) }
            fn rename(&self, a: &Path, b: &Path) -> Result<()> { if a.extension().is_some_and(|e| e == "new") { Err(std::io::ErrorKind::PermissionDenied.into()) } else { self.0.rename(a, b) } }
            fn link(&self, a: &Path, b: &Path) -> Result<()> { self.0.link(a, b) }
            fn remove(&self, p: &Path) -> Result<()> { self.0.remove(p) }
        }
        for kind in KINDS {
            let mut pc = Pc::new(kind);
            let exe = pc.swap.exe().to_path_buf();
            let fake = std::mem::replace(&mut pc.swap, Swap::new(Fake { kind, running: Cell::new(0), left: Cell::new(FOREVER), missing: Cell::new(0), exe: exe.clone() }, &exe)).disk;
            let stuck = Swap::new(Stuck(fake), &exe);
            assert!(stuck.install(b"two", &"a".repeat(64)).is_err());
            assert_eq!(pc.now(), "one", "{kind:?}");
            assert_eq!(pc.start(0), Boot::Normal);
            pc.start(0);
            assert_eq!(pc.files(), ["lucid.exe"], "{kind:?}");
        }
    }

    #[test]
    fn one_at_a_time() {
        let pc = Pc::new(Kind::Strict);
        let held = pc.swap.lock().unwrap();
        assert!(pc.swap.lock().is_none());
        drop(held);
        assert!(pc.swap.lock().is_some());
    }

    /// A shelf with one build on it, and the updates a PC takes from it.
    #[test]
    fn what_the_shelf_may_send() {
        use ed25519_dalek::SigningKey;
        use serde_json::json;
        const CHANNEL: &str = "https://host/u/lucid/t/windows.json";
        let (key, public) = (SigningKey::from_bytes(&[7; 32]), SigningKey::from_bytes(&[7; 32]).verifying_key().to_bytes());
        let program = |n: u8| [&b"MZ"[..], &vec![n; 120_000]].concat();
        let downloads = Cell::new(0);
        let ask = |pc: &Pc, own: Version, file: &[u8], version: Option<&str>, claimed: Option<&str>| {
            let answer = json!({"url":"/u/lucid/t/f/a/b/lucid.exe","sha256":claimed.map_or_else(|| sha(file), str::to_string),"size":file.len(),"version":version});
            check(&pc.swap, CHANNEL, own, &public, 1000, |url, most| {
                if url == CHANNEL { return Ok(answer.to_string().into_bytes()); }
                assert_eq!((url, most), ("https://host/u/lucid/t/f/a/b/lucid.exe", file.len() as u64 + 1));
                downloads.set(downloads.get() + 1);
                Ok(file.to_vec())
            })
        };
        for kind in KINDS {
            let pc = Pc::new(kind);
            let refused = |file: &[u8], version, claimed, why: &str| {
                let before = std::fs::read(pc.swap.exe()).unwrap();
                let e = ask(&pc, [0, 4, 0], file, version, claimed).unwrap_err();
                assert!(e.contains(why), "{e}");
                assert_eq!((std::fs::read(pc.swap.exe()).unwrap(), pc.files()), (before, vec!["lucid.exe".to_string()]));
            };
            let good = signed::seal(&program(1), [0, 4, 1], &key);
            refused(&program(1), Some("0.4.1"), None, "not signed");
            refused(&signed::seal(&program(1), [0, 4, 1], &SigningKey::from_bytes(&[8; 32])), Some("0.4.1"), None, "signature is wrong");
            let wrong = "0".repeat(64);
            refused(&good, Some("0.4.1"), Some(&wrong), "does not match");
            // An old signed build under a new number.
            refused(&signed::seal(&program(1), [0, 3, 9], &key), Some("9.9.9"), None, "older");
            refused(&signed::seal(&program(1), [0, 3, 9], &key), None, None, "older");
            // Older than what runs here: not even downloaded.
            downloads.set(0);
            assert_eq!((ask(&pc, [0, 5, 0], &good, Some("0.4.1"), None), downloads.get()), (Ok(false), 0));
            assert_eq!(ask(&pc, [0, 4, 0], &good, Some("0.4.1"), None), Ok(true));
            // In place but not started yet: still "restart when it suits", without another download.
            assert_eq!((ask(&pc, [0, 4, 0], &good, Some("0.4.1"), None), downloads.get()), (Ok(true), 1));
            assert_eq!(pc.start(1000), Boot::Trial);
            let trial = pc.swap.lock().unwrap();
            assert_eq!(ask(&pc, [0, 4, 1], &signed::seal(&program(2), [0, 4, 2], &key), Some("0.4.2"), None), Ok(false), "one trial at a time");
            pc.swap.proved();
            drop(trial);
            assert_eq!((ask(&pc, [0, 4, 1], &good, Some("0.4.1"), None), downloads.get()), (Ok(false), 1));
            // The same version built again counts as new.
            let again = signed::seal(&program(3), [0, 4, 1], &key);
            assert_eq!(ask(&pc, [0, 4, 1], &again, Some("0.4.1"), None), Ok(true));
            assert_eq!((pc.start(1000), pc.start(1000)), (Boot::Trial, Boot::Restored));
            pc.start(1000);
            downloads.set(0);
            assert_eq!((ask(&pc, [0, 4, 1], &again, Some("0.4.1"), None), downloads.get()), (Ok(false), 0), "it failed here");
            assert_eq!(ask(&pc, [0, 4, 1], &signed::seal(&program(4), [0, 4, 2], &key), Some("0.4.2"), None), Ok(true));
        }
    }
}
