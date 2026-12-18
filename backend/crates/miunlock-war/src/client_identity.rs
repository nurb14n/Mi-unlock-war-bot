//! ID internal untuk klien aplikasi yang tidak memakai Telegram.

use sha2::{Digest, Sha256};

/// ID numerik deterministik dan negatif agar tidak bentrok dengan ID Telegram.
#[must_use]
pub fn synthetic_tg_id(identity: &str) -> i64 {
    let digest = Sha256::digest(identity.as_bytes());
    let raw = i64::from_be_bytes(digest[..8].try_into().unwrap_or([0; 8]));
    -(raw & i64::MAX).max(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn synthetic_ids_are_negative_and_stable() {
        let first = synthetic_tg_id("user@example.com");
        assert_eq!(first, synthetic_tg_id("user@example.com"));
        assert!(first < 0);
        assert_ne!(first, synthetic_tg_id("other@example.com"));
    }
}
