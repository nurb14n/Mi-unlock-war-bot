//! Klien Midtrans Core API untuk QRIS dan verifikasi notifikasi.
//!
//! Mengikuti pola integrasi Midtrans di proyek Mockara: charge QRIS, cancel,
//! fetch status, dan verifikasi signature SHA-512.

use anyhow::{Result, anyhow};
use rand::Rng;
use rand::distributions::Alphanumeric;
use reqwest::header::AUTHORIZATION;
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256, Sha512};
use subtle::ConstantTimeEq;

use crate::store::now_ms;

pub type MidtransBody = Map<String, Value>;

#[derive(Debug, Clone)]
pub struct ChargeInput {
    pub order_id: String,
    pub amount_idr: i64,
    pub item_name: String,
    pub customer_name: String,
    pub expiry_minutes: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChargeResult {
    pub transaction_id: String,
    pub qr_url: String,
    pub expires_at_ms: i64,
}

#[derive(Debug, Clone)]
pub struct MidtransClient {
    server_key: String,
    signature_key: String,
    production: bool,
    base_url: Option<String>,
    http: reqwest::Client,
}

impl MidtransClient {
    pub fn from_env() -> Self {
        let production = std::env::var("MIDTRANS_IS_PRODUCTION")
            .map(|value| value.trim().eq_ignore_ascii_case("true"))
            .unwrap_or(false);
        let base_url = std::env::var("MIDTRANS_BASE_URL")
            .ok()
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty());
        Self::from_keys(
            std::env::var("MIDTRANS_SERVER_KEY").unwrap_or_default(),
            std::env::var("MIDTRANS_SIGNATURE_KEY").unwrap_or_default(),
            production,
        )
        .with_base_url(base_url)
    }

    pub fn from_keys(
        server_key: impl Into<String>,
        signature_key: impl Into<String>,
        production: bool,
    ) -> Self {
        Self {
            server_key: server_key.into(),
            signature_key: signature_key.into(),
            production,
            base_url: None,
            http: reqwest::Client::new(),
        }
    }

    #[must_use]
    pub fn with_base_url(mut self, base_url: Option<String>) -> Self {
        self.base_url = base_url;
        self
    }

    #[must_use]
    pub fn is_configured(&self) -> bool {
        !self.server_key.trim().is_empty()
    }

    #[must_use]
    pub fn production(&self) -> bool {
        self.production
    }

    fn api_base(&self) -> String {
        if let Some(base) = &self.base_url {
            if !base.is_empty() {
                return base.trim_end_matches('/').to_string();
            }
        }
        if self.production {
            "https://api.midtrans.com".to_string()
        } else {
            "https://api.sandbox.midtrans.com".to_string()
        }
    }

    fn auth_header(&self) -> String {
        use base64::Engine;
        use base64::engine::general_purpose::STANDARD;
        format!(
            "Basic {}",
            STANDARD.encode(format!("{}:", self.server_key.trim()).as_bytes())
        )
    }

    /// Buat transaksi QRIS dan ambil URL gambar QR.
    pub async fn charge(&self, input: &ChargeInput) -> Result<ChargeResult> {
        if !self.is_configured() {
            return Err(anyhow!("MIDTRANS_SERVER_KEY belum diisi"));
        }

        let payload = json!({
            "payment_type": "qris",
            "transaction_details": {
                "order_id": input.order_id,
                "gross_amount": input.amount_idr,
            },
            "qris": {"acquirer": "gopay"},
            "item_details": [{
                "id": "credit",
                "price": input.amount_idr,
                "quantity": 1,
                "name": input.item_name,
            }],
            "customer_details": {"first_name": input.customer_name},
            "custom_expiry": {
                "expiry_duration": input.expiry_minutes.max(1),
                "unit": "minute",
            },
        });

        let response = self
            .http
            .post(format!("{}/v2/charge", self.api_base()))
            .header("Content-Type", "application/json")
            .header(AUTHORIZATION, self.auth_header())
            .json(&payload)
            .send()
            .await?;

        let http_status = response.status().as_u16();
        let text = response.text().await.unwrap_or_default();
        let body: MidtransBody = serde_json::from_str(&text).unwrap_or_default();

        // Sandbox menjawab 200 dengan status_code body "201".
        if (http_status != 201 && http_status != 200) || body_string(&body, "status_code") != "201"
        {
            let mut message = body_string(&body, "status_message");
            if message.is_empty() {
                message = http_status.to_string();
            }
            return Err(anyhow!("Gagal membuat pembayaran: {message}"));
        }

        let qr_url = qr_url_from(&body).ok_or_else(|| anyhow!("QR tidak tersedia; coba lagi"))?;

        Ok(ChargeResult {
            transaction_id: body_string(&body, "transaction_id"),
            qr_url,
            expires_at_ms: now_ms() + i64::from(input.expiry_minutes.max(1)) * 60_000,
        })
    }

    /// Batalkan transaksi. `404` dianggap berhasil (charge tidak pernah ada).
    pub async fn cancel(&self, order_id: &str) -> bool {
        if !self.is_configured() {
            return false;
        }
        let url = format!("{}/v2/{}/cancel", self.api_base(), path_escape(order_id));
        match self
            .http
            .post(url)
            .header("Content-Type", "application/json")
            .header(AUTHORIZATION, self.auth_header())
            .send()
            .await
        {
            Ok(response) if matches!(response.status().as_u16(), 200 | 201 | 404) => true,
            Ok(response) => {
                tracing::error!("midtrans cancel {order_id}: HTTP {}", response.status());
                false
            }
            Err(error) => {
                tracing::error!("midtrans cancel {order_id}: {error}");
                false
            }
        }
    }

    /// Status otoritatif dari Midtrans. `None` = abaikan notifikasi.
    pub async fn status(&self, order_id: &str) -> Option<MidtransBody> {
        if !self.is_configured() {
            return None;
        }
        let url = format!("{}/v2/{}/status", self.api_base(), path_escape(order_id));
        let response = self
            .http
            .get(url)
            .header("Accept", "application/json")
            .header(AUTHORIZATION, self.auth_header())
            .send()
            .await
            .ok()?;
        if response.status().as_u16() != 200 {
            return None;
        }
        let body: MidtransBody = response.json().await.ok()?;
        if body_string(&body, "order_id").is_empty() {
            return None;
        }
        Some(body)
    }

    /// Unduh gambar QR dari URL Midtrans.
    pub async fn fetch_qr(&self, url: &str) -> Result<Vec<u8>> {
        let response = self.http.get(url).send().await?.error_for_status()?;
        Ok(response.bytes().await?.to_vec())
    }

    /// Verifikasi `signature_key` notifikasi (constant-time).
    #[must_use]
    pub fn verify_signature(&self, body: &MidtransBody) -> bool {
        let received = body_string(body, "signature_key");
        let order_id = body_string(body, "order_id");
        let status_code = body_string(body, "status_code");
        let gross_amount = body_string(body, "gross_amount");

        let mut secrets = vec![
            self.signature_key.trim().to_string(),
            self.server_key.trim().to_string(),
        ];
        secrets.retain(|secret| !secret.is_empty());

        secrets.iter().any(|secret| {
            safe_equal(
                &signature(&order_id, &status_code, &gross_amount, secret),
                &received,
            )
        })
    }
}

/// SHA-512 hex dari `order_id + status_code + gross_amount + secret`.
#[must_use]
pub fn signature(order_id: &str, status_code: &str, gross_amount: &str, secret: &str) -> String {
    let mut hasher = Sha512::new();
    hasher.update(order_id.as_bytes());
    hasher.update(status_code.as_bytes());
    hasher.update(gross_amount.as_bytes());
    hasher.update(secret.as_bytes());
    to_hex(&hasher.finalize())
}

/// Perbandingan konstan-waktu; string kosong selalu tidak sama.
#[must_use]
pub fn safe_equal(a: &str, b: &str) -> bool {
    if a.is_empty() || b.is_empty() {
        return false;
    }
    let ha = Sha256::digest(a.as_bytes());
    let hb = Sha256::digest(b.as_bytes());
    ha.as_slice().ct_eq(hb.as_slice()).unwrap_u8() == 1
}

/// Field body sebagai string; angka dikonversi seperti `fmt.Sprint`.
#[must_use]
pub fn body_string(body: &MidtransBody, key: &str) -> String {
    match body.get(key) {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(value)) => value.clone(),
        Some(value) => value.to_string(),
    }
}

/// Parse nominal desimal eksak ("30000.00" -> 30000); pecahan bukan nol ditolak.
#[must_use]
pub fn body_int64_decimal(body: &MidtransBody, key: &str) -> Option<i64> {
    let raw = body_string(body, key);
    let text = raw.trim();
    if text.is_empty() {
        return None;
    }
    let (whole, frac) = text.split_once('.').unwrap_or((text, ""));
    if whole.is_empty() || !whole.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    if !frac.is_empty() && !frac.chars().all(|c| c == '0') {
        return None;
    }
    whole.parse().ok()
}

/// Status internal dari `transaction_status` + `fraud_status`.
#[must_use]
pub fn status_from_midtrans(transaction_status: &str, fraud_status: &str) -> &'static str {
    match transaction_status {
        "settlement" => "paid",
        "capture" => {
            if fraud_status == "accept" {
                "paid"
            } else {
                ""
            }
        }
        "expire" => "expired",
        "cancel" | "deny" | "failure" => "failed",
        "refund" | "partial_refund" | "chargeback" => "refunded",
        _ => "",
    }
}

/// ID event untuk idempotensi; fallback bila transaction_id kosong.
#[must_use]
pub fn event_id(body: &MidtransBody) -> String {
    let order_id = body_string(body, "order_id");
    let fallback = format!(
        "{order_id}-{}-{}",
        body_string(body, "status_code"),
        body_string(body, "transaction_status")
    );
    let transaction_id = body_string(body, "transaction_id");
    if transaction_id.is_empty() {
        fallback
    } else {
        transaction_id
    }
}

/// `order_id` Midtrans: `MIW-<tg_id>-<epoch_ms>-<6 acak>` (< 50 karakter).
#[must_use]
pub fn new_order_id(tg_id: i64) -> String {
    let suffix: String = rand::thread_rng()
        .sample_iter(&Alphanumeric)
        .take(6)
        .map(char::from)
        .collect();
    format!("MIW-{tg_id}-{}-{suffix}", now_ms())
}

/// `url.PathEscape` ringkas: sisakan unreserved, sisanya `%XX`.
#[must_use]
pub fn path_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for byte in input.bytes() {
        let c = char::from(byte);
        if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '~') {
            out.push(c);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

fn qr_url_from(body: &MidtransBody) -> Option<String> {
    let actions = body.get("actions")?.as_array()?;
    for name in ["generate-qr-code", "generate-qr-code-v2"] {
        for action in actions {
            let action = action.as_object()?;
            if body_string(action, "name") == name {
                let url = body_string(action, "url");
                if !url.is_empty() {
                    return Some(url);
                }
            }
        }
    }
    None
}

fn to_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn body(value: Value) -> MidtransBody {
        value.as_object().cloned().unwrap_or_default()
    }

    #[test]
    fn signature_matches_reference() {
        // Dihitung dengan Python hashlib.sha512, juga cocok dengan fixture Go Mockara.
        assert_eq!(
            signature("order-uji-1", "200", "30000.00", "secret-uji"),
            "86633843f4caf88f39f158f961d8abce75141b17d2b1765f3a1871349eabf727e01e246c950faceec276c20ca7364b0ecc451761e6a1f09a82f53bad140eebc9"
        );
    }

    #[test]
    fn signature_verification_accepts_server_key_and_rejects_tampering() {
        let client = MidtransClient::from_keys("server-key", "", false);
        let mut notification = body(json!({
            "order_id": "A-1",
            "status_code": "200",
            "gross_amount": "10000.00",
            "signature_key": signature("A-1", "200", "10000.00", "server-key"),
        }));
        assert!(client.verify_signature(&notification));

        notification.insert("gross_amount".to_string(), json!("20000.00"));
        assert!(!client.verify_signature(&notification));
    }

    #[test]
    fn status_mapping() {
        assert_eq!(status_from_midtrans("settlement", ""), "paid");
        assert_eq!(status_from_midtrans("capture", "accept"), "paid");
        assert_eq!(status_from_midtrans("capture", "challenge"), "");
        assert_eq!(status_from_midtrans("expire", ""), "expired");
        assert_eq!(status_from_midtrans("deny", ""), "failed");
        assert_eq!(status_from_midtrans("refund", ""), "refunded");
        assert_eq!(status_from_midtrans("pending", ""), "");
    }

    #[test]
    fn decimal_amount_must_be_exact() {
        let value = body(json!({
            "ok": "30000.00",
            "fraction": "30000.50",
            "number": 15000,
            "bad": "abc",
        }));
        assert_eq!(body_int64_decimal(&value, "ok"), Some(30_000));
        assert_eq!(body_int64_decimal(&value, "number"), Some(15_000));
        assert_eq!(body_int64_decimal(&value, "fraction"), None);
        assert_eq!(body_int64_decimal(&value, "bad"), None);
        assert_eq!(body_int64_decimal(&value, "missing"), None);
    }

    #[test]
    fn body_string_handles_numbers_and_null() {
        let value = body(json!({"text": "a", "number": 7, "null": null}));
        assert_eq!(body_string(&value, "text"), "a");
        assert_eq!(body_string(&value, "number"), "7");
        assert_eq!(body_string(&value, "null"), "");
        assert_eq!(body_string(&value, "missing"), "");
    }

    #[test]
    fn safe_equal_rejects_empty_and_differs() {
        assert!(safe_equal("abc", "abc"));
        assert!(!safe_equal("abc", "abd"));
        assert!(!safe_equal("", ""));
        assert!(!safe_equal("abc", ""));
    }

    #[test]
    fn path_escape_matches_url_escape() {
        assert_eq!(path_escape("MKR-abc_123.x~"), "MKR-abc_123.x~");
        assert_eq!(path_escape("a/b c"), "a%2Fb%20c");
    }

    #[test]
    fn order_id_fits_midtrans_limit() {
        let order_id = new_order_id(9_876_543_210);
        assert!(order_id.starts_with("MIW-9876543210-"));
        assert!(order_id.len() < 50);
    }

    #[test]
    fn auth_header_uses_server_key() {
        let client = MidtransClient::from_keys("key", "", false);
        assert_eq!(client.auth_header(), "Basic a2V5Og==");
        assert_eq!(client.api_base(), "https://api.sandbox.midtrans.com");
        assert!(!client.production());
        let production = MidtransClient::from_keys("k", "", true);
        assert_eq!(production.api_base(), "https://api.midtrans.com");
    }
}
