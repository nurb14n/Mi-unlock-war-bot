//! Perhitungan `clientSign` untuk service login Xiaomi.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use sha1::{Digest, Sha1};

/// `quote(base64(sha1("nonce={nonce}&{ssecurity}")))` seperti implementasi Python.
#[must_use]
pub fn client_sign(nonce: &str, ssecurity: &str) -> String {
    let digest = Sha1::digest(format!("nonce={nonce}&{ssecurity}").as_bytes());
    percent_encode(&STANDARD.encode(digest))
}

/// Percent-encode gaya `urllib.parse.quote` dengan `safe='/'`.
#[must_use]
pub fn percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for byte in input.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' => {
                out.push(char::from(byte));
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_python_reference() {
        // Dihitung dengan implementasi Python:
        // quote(base64.b64encode(hashlib.sha1(b"nonce=0n3Kq8abc123&s3cur1tyXYZ").digest()))
        assert_eq!(
            client_sign("0n3Kq8abc123", "s3cur1tyXYZ"),
            "GxOp5EqRFlYCTUf1SaDa/CWgVeM%3D"
        );
    }

    #[test]
    fn percent_encoding_keeps_slash_and_encodes_plus_equals() {
        assert_eq!(percent_encode("a+b/c="), "a%2Bb/c%3D");
        assert_eq!(percent_encode("AZaz09-_.~/"), "AZaz09-_.~/");
    }
}
