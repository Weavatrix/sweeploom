//! Argon2id wraps a random data key. XChaCha20-Poly1305 seals the body.

use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use rand::RngCore;
use zeroize::Zeroizing;

use crate::{Error, Result};

/// Argon2id parameters stored next to the ciphertext.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KdfParams {
    /// Memory cost in KiB.
    pub memory_kib: u32,
    /// Time cost.
    pub iterations: u32,
    /// Parallelism.
    pub lanes: u32,
}

impl KdfParams {
    /// Interactive unlock. About 19 MiB, two passes.
    pub const PRODUCTION: Self = Self {
        memory_kib: 19_456,
        iterations: 2,
        lanes: 1,
    };

    /// Unit tests only. Too cheap for a real passphrase.
    pub const FAST: Self = Self {
        memory_kib: 32,
        iterations: 1,
        lanes: 1,
    };
}

pub(crate) fn random(len: usize) -> Vec<u8> {
    let mut bytes = vec![0_u8; len];
    rand::rngs::OsRng.fill_bytes(&mut bytes);
    bytes
}

pub(crate) fn derive(passphrase: &str, salt: &[u8], params: KdfParams) -> Result<[u8; 32]> {
    let argon_params =
        argon2::Params::new(params.memory_kib, params.iterations, params.lanes, Some(32))
            .map_err(|error| Error::Bad(error.to_string()))?;
    let argon = argon2::Argon2::new(
        argon2::Algorithm::Argon2id,
        argon2::Version::V0x13,
        argon_params,
    );
    let mut key = [0_u8; 32];
    argon
        .hash_password_into(passphrase.as_bytes(), salt, &mut key)
        .map_err(|error| Error::Bad(error.to_string()))?;
    Ok(key)
}

pub(crate) fn seal(key: &[u8; 32], plaintext: &[u8]) -> Result<(Vec<u8>, Vec<u8>)> {
    let nonce = random(24);
    let cipher =
        XChaCha20Poly1305::new_from_slice(key).map_err(|_| Error::Bad("seal failed".to_owned()))?;
    let ciphertext = cipher
        .encrypt(XNonce::from_slice(&nonce), plaintext)
        .map_err(|_| Error::Bad("seal failed".to_owned()))?;
    Ok((nonce, ciphertext))
}

pub(crate) fn open(key: &[u8; 32], nonce: &[u8], ciphertext: &[u8]) -> Result<Zeroizing<Vec<u8>>> {
    if nonce.len() != 24 {
        return Err(Error::Bad("bad nonce".to_owned()));
    }
    let cipher = XChaCha20Poly1305::new_from_slice(key).map_err(|_| Error::Passphrase)?;
    let plain = cipher
        .decrypt(XNonce::from_slice(nonce), ciphertext)
        .map_err(|_| Error::Passphrase)?;
    Ok(Zeroizing::new(plain))
}

pub(crate) fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push(HEX[(byte >> 4) as usize] as char);
        out.push(HEX[(byte & 0x0f) as usize] as char);
    }
    out
}

pub(crate) fn hex_decode(text: &str) -> Result<Vec<u8>> {
    if !text.len().is_multiple_of(2) {
        return Err(Error::Bad("bad hex".to_owned()));
    }
    let mut out = Vec::with_capacity(text.len() / 2);
    let bytes = text.as_bytes();
    for pair in bytes.chunks(2) {
        let high = hex_nibble(pair[0])?;
        let low = hex_nibble(pair[1])?;
        out.push((high << 4) | low);
    }
    Ok(out)
}

fn hex_nibble(byte: u8) -> Result<u8> {
    match byte {
        b'0'..=b'9' => Ok(byte - b'0'),
        b'a'..=b'f' => Ok(byte - b'a' + 10),
        b'A'..=b'F' => Ok(byte - b'A' + 10),
        _ => Err(Error::Bad("bad hex".to_owned())),
    }
}
