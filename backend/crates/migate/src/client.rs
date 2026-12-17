//! Client HTTP Xiaomi dengan cookie jar per akun.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use reqwest::Url;
use reqwest::cookie::{CookieStore, Jar};
use reqwest::header::{ACCEPT, ACCEPT_LANGUAGE, HeaderMap, HeaderValue};
use serde_json::Value;

use crate::cookie::parse_cookie_header;
use crate::error::Result;
use crate::json::strip_prefix;

/// Client autentikasi Xiaomi.
///
/// Satu instance memiliki satu cookie jar. Buat instance baru untuk setiap
/// akun Xiaomi; jangan dipakai bersama.
#[derive(Debug, Clone)]
pub struct XiaomiAuth {
    http: reqwest::Client,
    jar: Arc<Jar>,
}

impl XiaomiAuth {
    pub fn new() -> Result<Self> {
        let jar = Arc::new(Jar::default());
        let mut headers = HeaderMap::new();
        headers.insert(
            ACCEPT,
            HeaderValue::from_static("application/json;charset=UTF-8"),
        );
        headers.insert(ACCEPT_LANGUAGE, HeaderValue::from_static("en-US,en;q=0.9"));
        let http = reqwest::Client::builder()
            .user_agent("offici5l/migate")
            .default_headers(headers)
            .cookie_provider(Arc::clone(&jar))
            .build()?;
        Ok(Self { http, jar })
    }

    pub(crate) async fn get_json(
        &self,
        url: &str,
        query: &[(&str, &str)],
        timeout: Option<Duration>,
    ) -> Result<Value> {
        let response = self.get_response(url, query, timeout).await?;
        let text = response.text().await?;
        Ok(serde_json::from_str(strip_prefix(&text))?)
    }

    pub(crate) async fn get_response(
        &self,
        url: &str,
        query: &[(&str, &str)],
        timeout: Option<Duration>,
    ) -> Result<reqwest::Response> {
        let mut request = self.http.get(url);
        if !query.is_empty() {
            request = request.query(query);
        }
        if let Some(timeout) = timeout {
            request = request.timeout(timeout);
        }
        Ok(request.send().await?.error_for_status()?)
    }

    pub(crate) fn cookies_for(&self, url: &Url) -> HashMap<String, String> {
        self.jar
            .cookies(url)
            .and_then(|header| header.to_str().ok().map(parse_cookie_header))
            .unwrap_or_default()
    }

    pub(crate) fn set_cookie(&self, url: &Url, name: &str, value: &str) {
        self.jar
            .add_cookie_str(&format!("{name}={value}; Path=/"), url);
    }
}
