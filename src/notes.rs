//! Small log files that never grow past their limit.
use std::io::Write;
use std::path::Path;
use std::sync::Mutex;

/// Adds one line. A file over `cap` first loses its older half.
pub fn note(path: &Path, cap: u64, line: &str) {
    static TURN: Mutex<()> = Mutex::new(());
    let _turn = TURN.lock();
    if std::fs::metadata(path).is_ok_and(|m| m.len() > cap) {
        if let Ok(all) = std::fs::read(path) {
            let half = &all[all.len() / 2..];
            let from = half.iter().position(|b| *b == b'\n').map_or(half.len(), |i| i + 1);
            let _ = std::fs::write(path, &half[from..]);
        }
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let line: String = line.chars().take(500).collect();
        let _ = f.write_all(format!("{line}\n").as_bytes());
    }
}

/// `note` with the time (UTC) in front.
pub fn stamped(path: &Path, cap: u64, line: &str) { note(path, cap, &format!("{}  {line}", time(crate::now_ms() / 1000))); }

fn time(s: u64) -> String {
    // Days to a date, after Howard Hinnant's civil_from_days.
    let z = s / 86400 + 719_468;
    let (era, doe) = (z / 146_097, z % 146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    format!("{}-{m:02}-{d:02} {:02}:{:02}:{:02}Z", yoe + era * 400 + u64::from(m <= 2), s / 3600 % 24, s / 60 % 60, s % 60)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stays_small_and_keeps_the_newest() {
        let path = std::env::temp_dir().join(format!("lucid-notes-{}.log", std::process::id()));
        let _ = std::fs::remove_file(&path);
        for i in 0..2000 { note(&path, 4096, &format!("line {i}")); }
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.len() < 4200 && text.ends_with("line 1999\n") && text.starts_with("line "), "{}", text.len());
        std::fs::remove_file(&path).unwrap();
    }
    #[test]
    fn dates() {
        assert_eq!(time(0), "1970-01-01 00:00:00Z");
        assert_eq!(time(1_709_208_000), "2024-02-29 12:00:00Z");
        assert_eq!(time(1_798_761_599), "2026-12-31 23:59:59Z");
    }
}
