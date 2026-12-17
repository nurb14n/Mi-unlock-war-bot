//! Autentikasi klien aplikasi: hash password dan token sesi bearer.

use argon2::password_hash::{SaltString, rand_core::OsRng};
use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use rand::RngCore;
use sha2::{Digest, Sha256};

/// Masa berlaku token sesi klien (30 hari).
pub const SESSION_TTL_MS: i64 = 30 * 24 * 60 * 60 * 1000;

/// Email dinormalisasi sebelum disimpan/dicari.
#[must_use]
pub fn normalize_email(email: &str) -> String {
    email.trim().to_lowercase()
}

pub fn hash_password(password: &str) -> Result<String, String> {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|hash| hash.to_string())
        .map_err(|error| error.to_string())
}

#[must_use]
pub fn verify_password(hash: &str, password: &str) -> bool {
    PasswordHash::new(hash)
        .map(|parsed| {
            Argon2::default()
                .verify_password(password.as_bytes(), &parsed)
                .is_ok()
        })
        .unwrap_or(false)
}

/// Buat token acak; kembalikan `(token untuk klien, hash untuk database)`.
#[must_use]
pub fn new_session_token() -> (String, String) {
    let mut bytes = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut bytes);
    let token = URL_SAFE_NO_PAD.encode(bytes);
    let hash = hash_token(&token);
    (token, hash)
}

/// Token disimpan sebagai hash SHA-256 hex.
#[must_use]
pub fn hash_token(token: &str) -> String {
    let digest = Sha256::digest(token.as_bytes());
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn email_is_normalized() {
        assert_eq!(normalize_email("  User@Example.COM "), "user@example.com");
    }

    #[test]
    fn password_hash_roundtrip() {
        let hash = hash_password("rahasia-ku").unwrap();
        assert!(verify_password(&hash, "rahasia-ku"));
        assert!(!verify_password(&hash, "salah"));
        assert!(!verify_password("bukan-hash", "rahasia-ku"));
    }

    #[test]
    fn tokens_are_unique_and_hashed() {
        let (first, first_hash) = new_session_token();
        let (second, _) = new_session_token();
        assert_ne!(first, second);
        assert_eq!(first_hash, hash_token(&first));
        assert_ne!(first_hash, first);
    }
}
