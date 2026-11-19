//! Passwords, random tokens and the small rules around them.

use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::{Algorithm, Argon2, Params, Version};
use rand::RngCore;
use sha2::{Digest, Sha256};

// ANCHOR: password
/// Argon2id with sensible production parameters, or tiny ones for fast tests.
fn argon(fast: bool) -> Argon2<'static> {
    let params = if fast {
        Params::new(8, 1, 1, None) // 8 KiB, one pass: ONLY for tests
    } else {
        Params::new(19 * 1024, 2, 1, None) // 19 MiB, two passes: the OWASP minimum
    }
    .expect("valid argon2 parameters");
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
}

pub fn hash_password(password: &str, fast: bool) -> String {
    let salt = SaltString::generate(&mut rand::thread_rng());
    argon(fast).hash_password(password.as_bytes(), &salt).expect("hashing cannot fail for valid input").to_string()
}

pub fn verify_password(password: &str, stored_hash: &str, fast: bool) -> bool {
    match PasswordHash::new(stored_hash) {
        Ok(parsed) => argon(fast).verify_password(password.as_bytes(), &parsed).is_ok(),
        Err(_) => false,
    }
}
// ANCHOR_END: password

// ANCHOR: token
/// A random 256-bit token for the client (cookie or email link), hex encoded.
pub fn new_token() -> String {
    let mut bytes = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut bytes);
    hex::encode(bytes)
}

/// What we store in the database: a hash, so a leaked database does not leak live sessions.
pub fn token_hash(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}
// ANCHOR_END: token

pub fn normalise_email(raw: &str) -> Option<String> {
    let e = raw.trim().to_lowercase();
    let (local, domain) = e.split_once('@')?;
    let ok = !local.is_empty() && domain.contains('.') && !domain.starts_with('.') && !domain.ends_with('.') && e.len() <= 254 && !e.contains(char::is_whitespace);
    ok.then_some(e)
}

pub fn password_acceptable(p: &str) -> Result<(), &'static str> {
    if p.chars().count() < 10 {
        Err("Password must be at least 10 characters")
    } else if p.len() > 200 {
        Err("Password is too long")
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn password_round_trip() {
        let h = hash_password("correct horse battery", true);
        assert!(h.starts_with("$argon2id$"));
        assert!(verify_password("correct horse battery", &h, true));
        assert!(!verify_password("wrong", &h, true));
        assert!(!verify_password("x", "not a hash", true));
    }

    #[test]
    fn two_hashes_of_one_password_differ() {
        assert_ne!(hash_password("same password", true), hash_password("same password", true));
    }

    #[test]
    fn tokens_are_long_unique_and_hashed_deterministically() {
        let (a, b) = (new_token(), new_token());
        assert_eq!(a.len(), 64);
        assert_ne!(a, b);
        assert_eq!(token_hash(&a), token_hash(&a));
        assert_ne!(token_hash(&a), a);
    }

    #[test]
    fn email_normalisation() {
        assert_eq!(normalise_email("  Ada@Example.ORG "), Some("ada@example.org".into()));
        assert_eq!(normalise_email("no-at-sign"), None);
        assert_eq!(normalise_email("a@b"), None);
        assert_eq!(normalise_email("a b@x.org"), None);
    }
}
