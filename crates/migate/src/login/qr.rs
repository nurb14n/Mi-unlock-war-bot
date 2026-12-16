//! QR login: buat URL QR lalu tunggu hasil scan.

use std::fmt;
use std::time::Duration;

use reqwest::Url;
use serde_json::Value;

use crate::client::XiaomiAuth;
use crate::config::{BASE_URL, LONG_POLLING_URL, SERVICE_LOGIN_URL};
use crate::error::{Error, Result};
use crate::json::string_field;
use crate::session::PassTokenSession;

/// Tantangan login QR yang siap dikirim ke pengguna.
#[derive(Clone)]
pub struct QrChallenge {
    /// Isi QR yang harus dipindai di aplikasi Xiaomi.
    pub login_url: String,
    /// Petunjuk dari server Xiaomi.
    pub qr_tips: String,
    /// Batas waktu long-poll dari server.
    pub timeout_secs: u64,
    long_poll_url: String,
}

impl fmt::Debug for QrChallenge {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("QrChallenge")
            .field("login_url", &"<redacted>")
            .field("qr_tips", &self.qr_tips)
            .field("timeout_secs", &self.timeout_secs)
            .finish_non_exhaustive()
    }
}

struct LoginParams {
    service_param: String,
    qs: String,
    callback: String,
    sign: String,
}

impl XiaomiAuth {
    /// Mulai login QR dan kembalikan tantangan berisi URL yang harus dipindai.
    pub async fn start_qr_login(&self, sid: &str) -> Result<QrChallenge> {
        let params = self.login_params(sid).await?;
        let query = [
            ("sid", sid),
            ("_json", "false"),
            ("serviceParam", params.service_param.as_str()),
            ("qs", params.qs.as_str()),
            ("callback", params.callback.as_str()),
            ("_sign", params.sign.as_str()),
        ];
        let value = self.get_json(LONG_POLLING_URL, &query, None).await?;

        let login_url = string_field(&value, "loginUrl")?;
        let long_poll_url = string_field(&value, "lp")?;
        let qr_tips = value
            .get("qrTips")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        let timeout_secs = value.get("timeout").and_then(Value::as_u64).unwrap_or(120);

        Ok(QrChallenge {
            login_url,
            qr_tips,
            timeout_secs,
            long_poll_url,
        })
    }

    /// Tunggu pengguna memindai QR, lalu kembalikan sesi passtoken.
    ///
    /// QR kedaluwarsa menghasilkan error HTTP; panggil
    /// [`Self::start_qr_login`] lagi untuk QR baru.
    pub async fn wait_qr_login(&self, challenge: &QrChallenge) -> Result<PassTokenSession> {
        let timeout = Duration::from_secs(challenge.timeout_secs.saturating_add(10));
        let _value = self
            .get_json(&challenge.long_poll_url, &[], Some(timeout))
            .await?;

        let cookies = self.cookies_for(&Url::parse(BASE_URL)?);
        let required =
            |name: &'static str| cookies.get(name).cloned().ok_or(Error::MissingCookie(name));

        Ok(PassTokenSession {
            user_id: required("userId")?,
            pass_token: required("passToken")?,
            device_id: required("deviceId")?,
        })
    }

    async fn login_params(&self, sid: &str) -> Result<LoginParams> {
        let value = self
            .get_json(SERVICE_LOGIN_URL, &[("sid", sid), ("_json", "true")], None)
            .await?;
        Ok(LoginParams {
            service_param: string_field(&value, "serviceParam")?,
            qs: string_field(&value, "qs")?,
            callback: string_field(&value, "callback")?,
            sign: string_field(&value, "_sign")?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_does_not_leak_urls() {
        let challenge = QrChallenge {
            login_url: "https://example.test/secret-qr".to_string(),
            qr_tips: "scan me".to_string(),
            timeout_secs: 120,
            long_poll_url: "https://example.test/secret-poll".to_string(),
        };
        let debug = format!("{challenge:?}");
        assert!(debug.contains("scan me"));
        assert!(!debug.contains("secret-qr"));
        assert!(!debug.contains("secret-poll"));
    }
}
