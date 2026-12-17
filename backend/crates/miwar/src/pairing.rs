//! Kode pairing sekali pakai untuk mengirim sesi dari APK ke bot.
//!
//! Format kode: `<PAIR_ID>-<SECRET>`. Server menyimpan key turunan di memori;
//! hanya ciphertext sesi yang melewati Telegram. Pairing kedaluwarsa dan
//! terikat ke satu user Telegram.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;

use rand::Rng;
use rand::distributions::Uniform;
use sha2::{Digest, Sha256};

use crate::store::now_ms;

const ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
const PAIR_ID_LEN: usize = 6;
const SECRET_LEN: usize = 20;

/// Konteks KDF; harus sama persis dengan yang dipakai APK.
pub const KEY_CONTEXT: &str = "miwar-pair:v1:";

/// TTL default kode pairing.
pub const DEFAULT_TTL: Duration = Duration::from_secs(10 * 60);

/// Hasil lookup pairing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PairingMatch {
    pub key: [u8; 32],
    /// Akun yang dipilih saat `/pair <label>`, bila ada.
    pub account_id: Option<i64>,
    /// Pemilik kode pairing.
    pub tg_user_id: i64,
}

#[derive(Debug, Clone)]
struct Pairing {
    tg_user_id: i64,
    key: [u8; 32],
    expires_at_ms: i64,
    account_id: Option<i64>,
}

/// Penyimpanan pairing in-memory (hilang saat bot restart).
#[derive(Debug)]
pub struct PairingStore {
    inner: Mutex<HashMap<String, Pairing>>,
    ttl_ms: i64,
}

impl Default for PairingStore {
    fn default() -> Self {
        Self::new(DEFAULT_TTL)
    }
}

impl PairingStore {
    #[must_use]
    pub fn new(ttl: Duration) -> Self {
        Self {
            inner: Mutex::new(HashMap::new()),
            ttl_ms: i64::try_from(ttl.as_millis()).unwrap_or(i64::MAX),
        }
    }

    /// Buat pairing baru; kembalikan `(pair_id, kode lengkap)`.
    pub fn create(&self, tg_user_id: i64, account_id: Option<i64>) -> (String, String) {
        let pair_id = random_string(PAIR_ID_LEN);
        let secret = random_string(SECRET_LEN);
        let code = format!("{pair_id}-{secret}");
        let pairing = Pairing {
            tg_user_id,
            key: derive_key(&code),
            expires_at_ms: now_ms().saturating_add(self.ttl_ms),
            account_id,
        };
        self.lock().insert(pair_id.clone(), pairing);
        (pair_id, code)
    }

    /// Cari pairing yang masih berlaku dan milik user tersebut (tidak menghapus).
    #[must_use]
    pub fn lookup(&self, pair_id: &str, tg_user_id: i64) -> Option<PairingMatch> {
        let now = now_ms();
        let mut guard = self.lock();
        guard.retain(|_, pairing| pairing.expires_at_ms > now);
        guard
            .get(pair_id)
            .filter(|pairing| pairing.tg_user_id == tg_user_id)
            .map(|pairing| PairingMatch {
                key: pairing.key,
                account_id: pairing.account_id,
                tg_user_id: pairing.tg_user_id,
            })
    }

    /// Lookup tanpa memeriksa user, untuk klien HTTP yang hanya memegang kode.
    #[must_use]
    pub fn lookup_any(&self, pair_id: &str) -> Option<PairingMatch> {
        let now = now_ms();
        let mut guard = self.lock();
        guard.retain(|_, pairing| pairing.expires_at_ms > now);
        guard.get(pair_id).map(|pairing| PairingMatch {
            key: pairing.key,
            account_id: pairing.account_id,
            tg_user_id: pairing.tg_user_id,
        })
    }

    /// Hapus pairing setelah berhasil dipakai.
    pub fn remove(&self, pair_id: &str) {
        self.lock().remove(pair_id);
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<String, Pairing>> {
        self.inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    #[cfg(test)]
    fn insert_for_test(&self, pair_id: &str, tg_user_id: i64, key: [u8; 32], expires_at_ms: i64) {
        self.lock().insert(
            pair_id.to_string(),
            Pairing {
                tg_user_id,
                key,
                expires_at_ms,
                account_id: None,
            },
        );
    }
}

fn random_string(len: usize) -> String {
    let mut rng = rand::thread_rng();
    let range = Uniform::from(0..ALPHABET.len());
    (0..len)
        .map(|_| char::from(ALPHABET[rng.sample(range)]))
        .collect()
}

/// Huruf besar dan hanya karakter alfanumerik.
#[must_use]
pub fn normalize_code(code: &str) -> String {
    code.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_uppercase())
        .collect()
}

/// Key AES-256 dari kode pairing. Harus identik dengan implementasi APK.
#[must_use]
pub fn derive_key(code: &str) -> [u8; 32] {
    let normalized = normalize_code(code);
    let mut hasher = Sha256::new();
    hasher.update(KEY_CONTEXT.as_bytes());
    hasher.update(normalized.as_bytes());
    hasher.finalize().into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalization_is_case_and_separator_insensitive() {
        assert_eq!(normalize_code("abc-123 xyz"), "ABC123XYZ");
        assert_eq!(derive_key("ABC-123"), derive_key("abc 123"));
        assert_ne!(derive_key("ABC-123"), derive_key("ABC-124"));
    }

    #[test]
    fn created_code_has_expected_shape() {
        let store = PairingStore::default();
        let (pair_id, code) = store.create(42, None);
        assert_eq!(pair_id.len(), PAIR_ID_LEN);
        assert!(code.starts_with(&pair_id));
        assert_eq!(code.len(), PAIR_ID_LEN + 1 + SECRET_LEN);
        assert_eq!(
            store.lookup(&pair_id, 42),
            Some(PairingMatch {
                key: derive_key(&code),
                account_id: None,
                tg_user_id: 42,
            })
        );
    }

    #[test]
    fn pairing_can_be_bound_to_account() {
        let store = PairingStore::default();
        let (pair_id, _) = store.create(42, Some(7));
        assert_eq!(store.lookup(&pair_id, 42).unwrap().account_id, Some(7));
    }

    #[test]
    fn pairing_is_bound_to_user() {
        let store = PairingStore::default();
        let (pair_id, _) = store.create(42, None);
        assert_eq!(store.lookup(&pair_id, 7), None);
        assert!(store.lookup(&pair_id, 42).is_some());
    }

    #[test]
    fn http_lookup_reveals_owner() {
        let store = PairingStore::default();
        let (pair_id, _) = store.create(42, Some(7));
        let pairing = store.lookup_any(&pair_id).unwrap();
        assert_eq!(pairing.tg_user_id, 42);
        assert_eq!(pairing.account_id, Some(7));
        store.remove(&pair_id);
        assert_eq!(store.lookup_any(&pair_id), None);
    }

    #[test]
    fn expired_pairing_is_rejected_and_pruned() {
        let store = PairingStore::default();
        store.insert_for_test("OLD", 42, [1u8; 32], now_ms() - 1);
        assert_eq!(store.lookup("OLD", 42), None);
        assert!(store.lock().is_empty());
    }

    #[test]
    fn remove_consumes_pairing() {
        let store = PairingStore::default();
        let (pair_id, _) = store.create(42, None);
        store.remove(&pair_id);
        assert_eq!(store.lookup(&pair_id, 42), None);
    }
}
