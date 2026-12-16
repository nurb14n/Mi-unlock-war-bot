//! Autentikasi Xiaomi untuk Mi Community.
//!
//! Alur utama: [`XiaomiAuth::start_qr_login`] menghasilkan QR, pengguna
//! memindainya dengan aplikasi Xiaomi, lalu [`XiaomiAuth::wait_qr_login`]
//! mengembalikan [`PassTokenSession`]. Sesi itu bisa disimpan lewat
//! [`SessionStore`] dan ditukar menjadi [`ServiceSession`] dengan
//! [`XiaomiAuth::service_login`].
//!
//! Satu instance [`XiaomiAuth`] memiliki cookie jar sendiri; jangan dipakai
//! bersama antar akun.

mod client;
pub mod config;
mod cookie;
mod crypto;
mod error;
mod json;
pub mod login;
pub mod session;

pub use client::XiaomiAuth;
pub use error::{Error, Result};
pub use login::qr::QrChallenge;
pub use login::service::{ServiceData, ServiceSession};
pub use session::{LoginBundle, PassTokenSession, ServiceToken, SessionCipher, SessionStore};
