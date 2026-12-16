//! Pembungkus HTTP tipis di atas endpoint Mi Community.

use reqwest::header::HeaderMap;
use serde_json::{Value, json};

use crate::config::{APPLY_URL, INFO_URL, STATE_URL};
use crate::error::{Error, Result};
use crate::parsers::{self, InfoOutcome, ParsedResult};

/// Client API Mi Community.
///
/// Header autentikasi berasal dari crate `migate`; crate ini tidak mengetahui
/// cara login.
#[derive(Debug, Clone)]
pub struct MiCommunityClient {
    http: reqwest::Client,
    headers: HeaderMap,
}

impl MiCommunityClient {
    #[must_use]
    pub fn new(http: reqwest::Client, headers: HeaderMap) -> Self {
        Self { http, headers }
    }

    /// Ambil status akun dan tombol pengajuan.
    pub async fn state(&self) -> Result<ParsedResult> {
        let body = self.get_json(STATE_URL).await?;
        Ok(parsers::state(&body))
    }

    /// Ambil data profil akun.
    pub async fn info(&self) -> Result<InfoOutcome> {
        let body = self.get_json(INFO_URL).await?;
        Ok(parsers::info(&body))
    }

    /// Kirim pengajuan unlock dan kembalikan JSON mentah (mis. field `ts`).
    pub async fn apply_value(&self) -> Result<Value> {
        let response = self
            .http
            .post(APPLY_URL)
            .headers(self.headers.clone())
            .json(&json!({ "is_retry": true }))
            .send()
            .await?;
        json_body(response).await
    }

    /// Kirim pengajuan unlock.
    pub async fn apply(&self) -> Result<ParsedResult> {
        Ok(parsers::apply(&self.apply_value().await?))
    }

    async fn get_json(&self, url: &str) -> Result<Value> {
        let response = self
            .http
            .get(url)
            .headers(self.headers.clone())
            .send()
            .await?;
        json_body(response).await
    }
}

async fn json_body(response: reqwest::Response) -> Result<Value> {
    let status = response.status();
    if !status.is_success() {
        return Err(Error::Status(status));
    }
    Ok(response.json().await?)
}
