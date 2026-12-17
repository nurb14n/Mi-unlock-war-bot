//! Endpoint autentikasi Xiaomi.

/// Basis cookie akun Xiaomi.
pub const BASE_URL: &str = "https://account.xiaomi.com";
/// Awal alur login (passtoken maupun service token).
pub const SERVICE_LOGIN_URL: &str = "https://account.xiaomi.com/pass/serviceLogin";
/// Pembuatan URL QR dan long-poll hasil scan.
pub const LONG_POLLING_URL: &str = "https://account.xiaomi.com/longPolling/loginUrl";
/// `sid` yang dipakai Mi Community global.
pub const COMMUNITY_SID: &str = "18n_bbs_global";
