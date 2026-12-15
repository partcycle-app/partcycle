//! Sealing secrets we must store and use again, such as the access tokens of
//! linked accounts: XChaCha20-Poly1305 (RustCrypto `chacha20poly1305`) with
//! a key from the server's configuration (`TOKEN_ENCRYPTION_KEY`, 32 bytes as
//! hex). The extended 192-bit nonce makes random nonces safe without limits.
//!
//! A sealed value is `nonce || ciphertext || tag`. The caller passes
//! associated data (e.g. the user id) that must match when opening, so a
//! sealed value copied to another row does not open there.

use anyhow::{Context, bail};
use chacha20poly1305::{
    XChaCha20Poly1305, XNonce,
    aead::{Aead, KeyInit, Payload},
};

const NONCE_LEN: usize = 24;

#[derive(Clone)]
pub struct Cipher {
    aead: XChaCha20Poly1305,
}

impl std::fmt::Debug for Cipher {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Cipher(..)")
    }
}

impl Cipher {
    /// A cipher from 32 key bytes.
    pub fn new(key: &[u8; 32]) -> Self {
        Self {
            aead: XChaCha20Poly1305::new(key.into()),
        }
    }

    /// A cipher from the key as 64 hex digits.
    pub fn from_hex(hex_key: &str) -> anyhow::Result<Self> {
        let bytes = hex::decode(hex_key.trim()).context("not hex")?;
        let Ok(key) = <[u8; 32]>::try_from(bytes.as_slice()) else {
            bail!("must be 32 bytes (64 hex digits), got {}", bytes.len());
        };
        Ok(Self::new(&key))
    }

    /// Encrypts `plain`, bound to `aad`.
    pub fn seal(&self, plain: &[u8], aad: &[u8]) -> Vec<u8> {
        let nonce: [u8; NONCE_LEN] = rand::random();
        let body = self
            .aead
            .encrypt(&XNonce::from(nonce), Payload { msg: plain, aad })
            .expect("input within XChaCha20-Poly1305 limits");
        let mut out = Vec::with_capacity(NONCE_LEN + body.len());
        out.extend_from_slice(&nonce);
        out.extend_from_slice(&body);
        out
    }

    /// Decrypts what [`seal`](Self::seal) made with the same key and `aad`.
    pub fn open(&self, sealed: &[u8], aad: &[u8]) -> anyhow::Result<Vec<u8>> {
        let Some((nonce, body)) = sealed.split_first_chunk::<NONCE_LEN>() else {
            bail!("sealed value too short");
        };
        self.aead
            .decrypt(&XNonce::from(*nonce), Payload { msg: body, aad })
            .map_err(|_| anyhow::anyhow!("sealed value does not open (wrong key or data)"))
    }
}

/// Base64url without padding (RFC 4648 §5), e.g. for PKCE challenges.
pub fn base64url(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, b)| n | (u32::from(*b) << (16 - 8 * i)));
        for i in 0..=chunk.len() {
            out.push(ALPHABET[(n >> (18 - 6 * i) & 63) as usize] as char);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fresh random key: test keys are not hard-coded secrets.
    fn cipher() -> Cipher {
        Cipher::new(&rand::random())
    }

    #[test]
    fn round_trip() {
        let cipher = cipher();
        let sealed = cipher.seal(b"secret token", b"user-1");
        assert_ne!(&sealed[NONCE_LEN..NONCE_LEN + 12], b"secret token");
        assert_eq!(cipher.open(&sealed, b"user-1").unwrap(), b"secret token");
    }

    #[test]
    fn wrong_aad_or_key_fails() {
        let cipher = cipher();
        let sealed = cipher.seal(b"secret token", b"user-1");
        assert!(cipher.open(&sealed, b"user-2").is_err());
        assert!(super::tests::cipher().open(&sealed, b"user-1").is_err());
        assert!(cipher.open(&sealed[..5], b"user-1").is_err());
    }

    #[test]
    fn nonces_differ() {
        let cipher = cipher();
        assert_ne!(cipher.seal(b"x", b""), cipher.seal(b"x", b""));
    }

    #[test]
    fn hex_key() {
        assert!(Cipher::from_hex(&hex::encode(rand::random::<[u8; 32]>())).is_ok());
        assert!(Cipher::from_hex("abcd").is_err());
        assert!(Cipher::from_hex(&"zz".repeat(32)).is_err());
    }

    #[test]
    fn base64url_matches_rfc_examples() {
        assert_eq!(base64url(b""), "");
        assert_eq!(base64url(b"f"), "Zg");
        assert_eq!(base64url(b"fo"), "Zm8");
        assert_eq!(base64url(b"foo"), "Zm9v");
        assert_eq!(base64url(b"foob"), "Zm9vYg");
        assert_eq!(base64url(&[0xfb, 0xff]), "-_8");
        // A PKCE S256 challenge, as Python's urlsafe_b64encode computes it.
        use sha2::Digest;
        let digest = sha2::Sha256::digest(b"dBjftJeZ4CVP-mJ0kxWsS7hKb-jWNNXlkS2zXBzWCiE");
        assert_eq!(
            base64url(&digest),
            "ORzWm32o9i6_qm6rcZkXWXi0qvBnJeeCxtMXPMJvGeg"
        );
    }
}
