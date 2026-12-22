//! Hashes of codes and tokens; the database never sees the secrets.

use sha2::{Digest, Sha256};
use uuid::Uuid;

fn sha256(parts: &[&[u8]]) -> Vec<u8> {
    let mut hasher = Sha256::new();
    for part in parts {
        hasher.update(part);
    }
    hasher.finalize().to_vec()
}

/// The code hash is bound to the login id so equal codes never share a hash.
pub(super) fn code_hash(login_id: Uuid, code: &str) -> Vec<u8> {
    sha256(&[login_id.as_bytes(), code.as_bytes()])
}

/// What the database keeps of a random token.
pub fn token_hash(token: &str) -> Vec<u8> {
    sha256(&[token.as_bytes()])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn code_hash_depends_on_login() {
        let a = Uuid::now_v7();
        let b = Uuid::now_v7();
        assert_ne!(code_hash(a, "123456"), code_hash(b, "123456"));
        assert_eq!(code_hash(a, "123456"), code_hash(a, "123456"));
    }
}
