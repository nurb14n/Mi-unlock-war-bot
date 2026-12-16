//! Penukaran passtoken menjadi service token Mi Community.

use std::collections::HashMap;
use std::fmt;

use reqwest::Url;

use crate::client::XiaomiAuth;
use crate::config::{BASE_URL, SERVICE_LOGIN_URL};
use crate::crypto::client_sign;
use crate::error::Result;
use crate::json::string_field;
use crate::session::PassTokenSession;

/// Data servis hasil login.
#[derive(Clone, PartialEq, Eq)]
pub struct ServiceData {
    pub nonce: String,
    pub ssecurity: String,
    pub c_user_id: String,
    pub psecurity: String,
    pub device_id: String,
}

impl fmt::Debug for ServiceData {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ServiceData")
            .field("nonce", &self.nonce)
            .field("ssecurity", &"<redacted>")
            .field("c_user_id", &self.c_user_id)
            .field("psecurity", &"<redacted>")
            .field("device_id", &self.device_id)
            .finish()
    }
}

/// Cookie dan data servis untuk memanggil API Mi Community.
#[derive(Clone, PartialEq, Eq)]
pub struct ServiceSession {
    pub data: ServiceData,
    pub cookies: HashMap<String, String>,
}

impl ServiceSession {
    /// Token yang dipakai di header `Cookie` API Mi Community.
    #[must_use]
    pub fn bbs_service_token(&self) -> Option<&str> {
        self.cookies.get("new_bbs_serviceToken").map(String::as_str)
    }
}

impl fmt::Debug for ServiceSession {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let keys: Vec<&String> = self.cookies.keys().collect();
        f.debug_struct("ServiceSession")
            .field("data", &self.data)
            .field("cookie_keys", &keys)
            .finish()
    }
}

impl XiaomiAuth {
    /// Tukar sesi passtoken menjadi service token untuk `sid`.
    pub async fn service_login(
        &self,
        session: &PassTokenSession,
        sid: &str,
    ) -> Result<ServiceSession> {
        let account_url = Url::parse(BASE_URL)?;
        self.set_cookie(&account_url, "deviceId", &session.device_id);
        self.set_cookie(&account_url, "passToken", &session.pass_token);
        self.set_cookie(&account_url, "userId", &session.user_id);

        let value = self
            .get_json(SERVICE_LOGIN_URL, &[("sid", sid), ("_json", "true")], None)
            .await?;
        let nonce = string_field(&value, "nonce")?;
        let ssecurity = string_field(&value, "ssecurity")?;
        let location = string_field(&value, "location")?;
        let c_user_id = value
            .get("cUserId")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
            .to_string();
        let psecurity = value
            .get("psecurity")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
            .to_string();

        let separator = if location.contains('?') { '&' } else { '?' };
        let url = format!(
            "{location}{separator}clientSign={}",
            client_sign(&nonce, &ssecurity)
        );
        let response = self.get_response(&url, &[], None).await?;
        let final_url = response.url().clone();
        let _body = response.text().await?;

        let mut cookies = self.cookies_for(&account_url);
        cookies.extend(self.cookies_for(&final_url));

        Ok(ServiceSession {
            data: ServiceData {
                nonce,
                ssecurity,
                c_user_id,
                psecurity,
                device_id: session.device_id.clone(),
            },
            cookies,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn sample() -> ServiceSession {
        ServiceSession {
            data: ServiceData {
                nonce: "n".to_string(),
                ssecurity: "super-secret".to_string(),
                c_user_id: "u".to_string(),
                psecurity: "p".to_string(),
                device_id: "d".to_string(),
            },
            cookies: HashMap::from([("new_bbs_serviceToken".to_string(), "token".to_string())]),
        }
    }

    #[test]
    fn exposes_bbs_token() {
        assert_eq!(sample().bbs_service_token(), Some("token"));
    }

    #[test]
    fn debug_redacts_secrets() {
        let debug = format!("{:?}", sample());
        assert!(!debug.contains("super-secret"));
        assert!(!debug.contains("token"));
        assert!(debug.contains("new_bbs_serviceToken"));
    }
}
