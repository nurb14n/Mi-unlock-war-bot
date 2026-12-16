//! Parsing header `Cookie`.

use std::collections::HashMap;

/// Ubah `"a=1; b=2"` menjadi map. Nilai yang mengandung `=` tetap utuh.
#[must_use]
pub fn parse_cookie_header(header: &str) -> HashMap<String, String> {
    header
        .split(';')
        .filter_map(|pair| {
            let (name, value) = pair.trim().split_once('=')?;
            Some((name.trim().to_string(), value.trim().to_string()))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_pairs_and_keeps_equals_in_values() {
        let cookies = parse_cookie_header("passToken=abc==; userId=42; deviceId=dev-1");
        assert_eq!(cookies.get("passToken").unwrap(), "abc==");
        assert_eq!(cookies.get("userId").unwrap(), "42");
        assert_eq!(cookies.get("deviceId").unwrap(), "dev-1");
    }

    #[test]
    fn ignores_empty_and_malformed_pairs() {
        let cookies = parse_cookie_header("; a=1; ; b; c=");
        assert_eq!(cookies.len(), 2);
        assert_eq!(cookies.get("a").unwrap(), "1");
        assert_eq!(cookies.get("c").unwrap(), "");
    }
}
