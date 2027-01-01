//! The signature at the end of lucid.exe. Windows ignores what follows a program's last section.
//!
//! Layout: the program, then its version (three little-endian u32), 64 bytes of ed25519, and "LUCIDSIG".
//! The version is signed too, so an old build can't come back under a new number.
use crate::Version;
use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use sha2::{Digest, Sha256};

const MAGIC: &[u8; 8] = b"LUCIDSIG";
const TAIL: usize = 12 + 64 + 8;

/// Installed copies only take builds signed with the private half of this. For updates of your own, make your own pair: examples/sign.rs.
pub const PUBLIC: [u8; 32] = [96, 226, 89, 55, 168, 117, 241, 106, 251, 37, 48, 177, 97, 100, 204, 220, 236, 220, 244, 95, 189, 112, 73, 41, 18, 61, 232, 200, 42, 87, 161, 101];

fn message(program: &[u8], version: &[u8]) -> Vec<u8> {
    let mut m = b"lucid for Windows, build v1\0".to_vec();
    m.extend_from_slice(version);
    m.extend_from_slice(&Sha256::digest(program));
    m
}

/// The program with its signature, in place of one it may have already.
pub fn seal(file: &[u8], version: Version, key: &SigningKey) -> Vec<u8> {
    let program = if file.ends_with(MAGIC) && file.len() > TAIL { &file[..file.len() - TAIL] } else { file };
    let v: Vec<u8> = version.iter().flat_map(|n| n.to_le_bytes()).collect();
    let signature = key.sign(&message(program, &v)).to_bytes();
    [program, &v, &signature, MAGIC].concat()
}

/// The version of a build, only if `public` signed exactly this file.
pub fn open(file: &[u8], public: &[u8; 32]) -> Result<Version, String> {
    if file.len() <= TAIL || !file.ends_with(MAGIC) { return Err("the build is not signed".into()); }
    let (program, tail) = file.split_at(file.len() - TAIL);
    let (v, signature) = (&tail[..12], Signature::from_slice(&tail[12..76]).map_err(|e| e.to_string())?);
    VerifyingKey::from_bytes(public).and_then(|k| k.verify_strict(&message(program, v), &signature)).map_err(|_| "the build's signature is wrong".to_string())?;
    let n = |i: usize| u32::from_le_bytes([v[i], v[i + 1], v[i + 2], v[i + 3]]);
    Ok([n(0), n(4), n(8)])
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_the_signed_file_opens() {
        let (key, other) = (SigningKey::from_bytes(&[7; 32]), SigningKey::from_bytes(&[8; 32]));
        let public = key.verifying_key().to_bytes();
        let program: Vec<u8> = b"MZ".iter().copied().chain((0..3000u32).map(|i| (i * 7) as u8)).collect();
        let file = seal(&program, [0, 4, 260], &key);
        assert_eq!((file.len(), &file[..program.len()]), (program.len() + TAIL, &program[..]));
        assert_eq!(open(&file, &public), Ok([0, 4, 260]));
        // One changed bit anywhere, the version included.
        for i in 0..file.len() {
            let mut f = file.clone();
            f[i] ^= 1;
            assert!(open(&f, &public).is_err(), "byte {i}");
        }
        for cut in [0, 1, TAIL - 1, TAIL, TAIL + 1, file.len() - 1] { assert!(open(&file[..cut], &public).is_err()); }
        assert!(open(&[&file[..], b"x"].concat(), &public).is_err());
        assert!(open(&program, &public).is_err());
        assert!(open(&seal(&program, [0, 4, 260], &other), &public).is_err());
        assert!(open(&file, &[0; 32]).is_err());
        // Signing twice signs the same program.
        assert_eq!(seal(&file, [0, 4, 260], &key), file);
    }
}
