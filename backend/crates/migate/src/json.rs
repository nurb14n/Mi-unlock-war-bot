//! Helper respons JSON Xiaomi.

use serde_json::Value;

use crate::error::{Error, Result};

/// Buang awalan `&&&START&&&` yang dipakai endpoint akun Xiaomi.
#[must_use]
pub fn strip_prefix(body: &str) -> &str {
    body.strip_prefix("&&&START&&&").unwrap_or(body)
}

/// Ambil field string wajib.
pub(crate) fn string_field(value: &Value, name: &'static str) -> Result<String> {
    value
        .get(name)
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or(Error::MissingField(name))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn strips_only_the_xiaomi_prefix() {
        assert_eq!(strip_prefix("&&&START&&&{\"a\":1}"), "{\"a\":1}");
        assert_eq!(strip_prefix("{\"a\":1}"), "{\"a\":1}");
        assert_eq!(strip_prefix(""), "");
    }

    #[test]
    fn string_field_requires_a_string() {
        let value = json!({"ok": "yes", "number": 1});
        assert_eq!(string_field(&value, "ok").unwrap(), "yes");
        assert!(matches!(
            string_field(&value, "number"),
            Err(Error::MissingField("number"))
        ));
        assert!(matches!(
            string_field(&value, "absent"),
            Err(Error::MissingField("absent"))
        ));
    }
}
