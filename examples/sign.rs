//! Signs a build for your own update address. The private key stays in .config/lucid/sign.key in your home folder, or where LUCID_SIGN_KEY says.
//!   cargo run --release --example sign -- lucid.exe
//!   cargo run --release --example sign -- --new-key     once, ever: installed copies trust only the first one
use ed25519_dalek::SigningKey;
use lucid::{hex, signed, version};
use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};

fn key_path() -> PathBuf {
    std::env::var_os("LUCID_SIGN_KEY").map_or_else(|| std::env::home_dir().expect("a home folder").join(".config/lucid/sign.key"), PathBuf::from)
}

/// Makes the key file readable for you alone. On Windows, your own folder already sees to that.
fn private(options: &mut OpenOptions) -> &mut OpenOptions {
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(options, 0o600);
    options
}

#[cfg(unix)]
fn readable_by_others(path: &Path) -> std::io::Result<bool> {
    use std::os::unix::fs::PermissionsExt;
    Ok(std::fs::metadata(path)?.permissions().mode() & 0o077 != 0)
}
#[cfg(not(unix))]
fn readable_by_others(_: &Path) -> std::io::Result<bool> { Ok(false) }

fn new_key() -> Result<(), String> {
    let path = key_path();
    if let Some(folder) = path.parent() { std::fs::create_dir_all(folder).map_err(|e| e.to_string())?; }
    let mut seed = [0; 32];
    getrandom::getrandom(&mut seed).map_err(|e| e.to_string())?;
    // create_new: an existing key is never replaced.
    let mut f = private(OpenOptions::new().write(true).create_new(true)).open(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    f.write_all(format!("{}\n", hex(&seed)).as_bytes()).and_then(|()| f.sync_all()).map_err(|e| e.to_string())?;
    println!("public key for src/signed.rs: {:?}", SigningKey::from_bytes(&seed).verifying_key().to_bytes());
    Ok(())
}

fn key() -> Result<SigningKey, String> {
    let path = key_path();
    if readable_by_others(&path).map_err(|e| format!("{}: {e}", path.display()))? { return Err(format!("{} can be read by others; chmod 600 it", path.display())); }
    let text = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
    let text = text.trim();
    let mut seed = [0; 32];
    if text.len() != 64 || !text.is_ascii() { return Err("the key file is damaged".into()); }
    for (i, b) in seed.iter_mut().enumerate() { *b = u8::from_str_radix(&text[2 * i..2 * i + 2], 16).map_err(|_| "the key file is damaged")?; }
    let key = SigningKey::from_bytes(&seed);
    // Signing with another key would make a build that no installed copy takes.
    if key.verifying_key().to_bytes() != signed::PUBLIC { return Err("this is not the key that installed copies trust (signed::PUBLIC)".into()); }
    Ok(key)
}

fn sign(path: &str) -> Result<(), String> {
    let words = |e: std::io::Error| format!("{path}: {e}");
    let v = version(env!("CARGO_PKG_VERSION")).ok_or("odd version in Cargo.toml")?;
    let program = std::fs::read(path).map_err(words)?;
    if !program.starts_with(b"MZ") { return Err(format!("{path} is not a Windows program")); }
    std::fs::write(path, signed::seal(&program, v, &key()?)).map_err(words)?;
    let back = signed::open(&std::fs::read(path).map_err(words)?, &signed::PUBLIC)?;
    println!("signed {path} as {}.{}.{}", back[0], back[1], back[2]);
    Ok(())
}

fn main() {
    let done = match std::env::args().nth(1).as_deref() {
        Some("--new-key") => new_key(),
        Some(path) => sign(path),
        None => Err("usage: sign <lucid.exe> | --new-key".into()),
    };
    if let Err(e) = done { eprintln!("sign: {e}"); std::process::exit(1); }
}
