//! Error autentikasi Xiaomi dan penyimpanan sesi.

use thiserror::Error;

#[derive(Debug, Error)]
pub enum Error {
    #[error("request gagal: {0}")]
    Http(#[from] reqwest::Error),

    #[error("respons bukan JSON valid: {0}")]
    Json(#[from] serde_json::Error),

    #[error("field wajib tidak ada di respons: {0}")]
    MissingField(&'static str),

    #[error("cookie wajib tidak ada: {0}")]
    MissingCookie(&'static str),

    #[error("URL tidak valid: {0}")]
    Url(#[from] url::ParseError),

    #[error("I/O gagal: {0}")]
    Io(#[from] std::io::Error),

    #[error("ID akun tidak valid (hanya A-Z, a-z, 0-9, '-' dan '_')")]
    InvalidAccountId,

    #[error("file sesi tidak valid")]
    InvalidSessionFile,

    #[error("gagal mengenkripsi sesi")]
    Encrypt,

    #[error("gagal mendekripsi sesi (key salah atau data rusak)")]
    Decrypt,
}

pub type Result<T> = std::result::Result<T, Error>;
