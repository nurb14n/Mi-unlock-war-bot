//! Pembacaan secret dari environment.

use anyhow::{Context, Result, anyhow};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;

/// Baca `MIUNLOCK_WAR_SESSION_KEY` (base64 dari 32 byte).
pub fn session_key_from_env() -> Result<[u8; 32]> {
    let raw = std::env::var("MIUNLOCK_WAR_SESSION_KEY")
        .context("MIUNLOCK_WAR_SESSION_KEY belum diisi")?;
    parse_session_key(&raw)
}

/// Parse dan validasi panjang key.
pub fn parse_session_key(raw: &str) -> Result<[u8; 32]> {
    let decoded = STANDARD
        .decode(raw.trim())
        .context("MIUNLOCK_WAR_SESSION_KEY bukan base64 valid")?;
    decoded
        .try_into()
        .map_err(|_| anyhow!("MIUNLOCK_WAR_SESSION_KEY harus 32 byte (base64)"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_32_byte_key() {
        let key = STANDARD.encode([9u8; 32]);
        assert_eq!(parse_session_key(&key).unwrap(), [9u8; 32]);
    }

    #[test]
    fn rejects_wrong_length_and_invalid_base64() {
        assert!(parse_session_key(&STANDARD.encode([1u8; 16])).is_err());
        assert!(parse_session_key("bukan base64!").is_err());
    }
}
