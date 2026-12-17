//! Error pada lapisan HTTP Mi Community.

use thiserror::Error;

#[derive(Debug, Error)]
pub enum Error {
    #[error("request gagal: {0}")]
    Http(#[from] reqwest::Error),

    #[error("status HTTP tidak diharapkan: {0}")]
    Status(reqwest::StatusCode),

    #[error("respons bukan JSON valid: {0}")]
    Json(#[from] serde_json::Error),
}

pub type Result<T> = std::result::Result<T, Error>;
