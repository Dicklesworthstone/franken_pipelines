//! Bounded response metadata. Unknown fields never become retained receipt
//! data; an invalid Retry-After cannot be dropped to shorten a host cooldown.

use crate::{
    HarvestError,
    governor::{GovernorError, retry_after_deadline},
};
use fpline_time::Instant;
use std::collections::BTreeSet;

const MAX_HEADERS: usize = 128;
const MAX_HEADER_BYTES: usize = 64 * 1_024;
const MAX_VALUE_BYTES: usize = 8_192;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(super) struct ParsedHeaders {
    pub(super) content_type: Option<String>,
    pub(super) content_length: Option<u64>,
    pub(super) content_encoding: Option<String>,
    pub(super) content_range: bool,
    pub(super) etag: Option<String>,
    pub(super) last_modified: Option<String>,
    pub(super) retry_after: Option<String>,
    pub(super) location: Option<String>,
    pub(super) valid: bool,
}

/// Global overflow fails before examining a prefix: that unknown suffix could
/// contain a Retry-After. Bounded malformed ordinary fields mark the response
/// invalid while preserving any valid cooldown, so transport is still counted.
pub(super) fn parse(headers: &[(&str, &str)], now: Instant) -> Result<ParsedHeaders, HarvestError> {
    if headers.len() > MAX_HEADERS {
        return Err(invalid("response header count exceeds its bound"));
    }
    let total = headers.iter().try_fold(0_usize, |total, (name, value)| {
        total
            .checked_add(name.len())
            .and_then(|total| total.checked_add(value.len()))
    });
    if total.is_none_or(|total| total > MAX_HEADER_BYTES) {
        return Err(invalid("response header bytes exceed their bound"));
    }
    let mut parsed = ParsedHeaders {
        valid: true,
        ..ParsedHeaders::default()
    };
    let mut seen = BTreeSet::new();
    for &(name, value) in headers {
        if !token(name) {
            if name.trim().eq_ignore_ascii_case("retry-after") {
                return Err(HarvestError::Governor(GovernorError::InvalidRetryAfter));
            }
            parsed.valid = false;
            continue;
        }
        let name = name.to_ascii_lowercase();
        let retry_after = name == "retry-after";
        let retained = matches!(
            name.as_str(),
            "content-type"
                | "content-length"
                | "content-encoding"
                | "content-range"
                | "etag"
                | "last-modified"
                | "retry-after"
                | "location"
        );
        if retained && !seen.insert(name.clone()) {
            if retry_after {
                return Err(HarvestError::Governor(GovernorError::InvalidRetryAfter));
            }
            parsed.valid = false;
            parsed.clear(&name);
            continue;
        }
        if value.len() > MAX_VALUE_BYTES
            || value
                .bytes()
                .any(|byte| byte < b' ' && byte != b'\t' || byte == 127)
        {
            if retry_after {
                return Err(HarvestError::Governor(GovernorError::InvalidRetryAfter));
            }
            parsed.valid = false;
            continue;
        }
        let value = value.trim_matches([' ', '\t']);
        match name.as_str() {
            "content-type" => match media_type(value) {
                Some(media_type) => parsed.content_type = Some(media_type),
                None => parsed.valid = false,
            },
            "content-length" => {
                if !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_digit()) {
                    match value.parse() {
                        Ok(length) => parsed.content_length = Some(length),
                        Err(_) => parsed.valid = false,
                    }
                } else {
                    parsed.valid = false;
                }
            }
            "content-encoding" => {
                if token(value) {
                    parsed.content_encoding = Some(value.to_ascii_lowercase());
                } else {
                    parsed.valid = false;
                }
            }
            "content-range" => {
                parsed.content_range = true;
                if value.is_empty() {
                    parsed.valid = false;
                }
            }
            "etag" => {
                if entity_tag(value) {
                    parsed.etag = Some(value.to_owned());
                } else {
                    parsed.valid = false;
                }
            }
            "last-modified" => {
                // A decimal delta is valid Retry-After but is never HTTP-date.
                if !value.is_empty()
                    && !value.bytes().all(|byte| byte.is_ascii_digit())
                    && retry_after_deadline(value, now).is_ok()
                {
                    parsed.last_modified = Some(value.to_owned());
                } else {
                    parsed.valid = false;
                }
            }
            "retry-after" => {
                retry_after_deadline(value, now).map_err(HarvestError::Governor)?;
                parsed.retry_after = Some(value.to_owned());
            }
            "location" => {
                if value.is_empty() {
                    parsed.valid = false;
                } else {
                    parsed.location = Some(value.to_owned());
                }
            }
            _ => {}
        }
    }
    Ok(parsed)
}

impl ParsedHeaders {
    fn clear(&mut self, name: &str) {
        match name {
            "content-type" => self.content_type = None,
            "content-length" => self.content_length = None,
            "content-encoding" => self.content_encoding = None,
            "content-range" => self.content_range = true,
            "etag" => self.etag = None,
            "last-modified" => self.last_modified = None,
            "location" => self.location = None,
            _ => {}
        }
    }
}

fn invalid(reason: &'static str) -> HarvestError {
    HarvestError::invalid("response_headers", reason)
}

fn token(value: &str) -> bool {
    !value.is_empty()
        && value.bytes().all(|byte| {
            byte.is_ascii_alphanumeric()
                || matches!(
                    byte,
                    b'!' | b'#'
                        | b'$'
                        | b'%'
                        | b'&'
                        | b'\''
                        | b'*'
                        | b'+'
                        | b'-'
                        | b'.'
                        | b'^'
                        | b'_'
                        | b'`'
                        | b'|'
                        | b'~'
                )
        })
}

fn entity_tag(value: &str) -> bool {
    let value = value.strip_prefix("W/").unwrap_or(value);
    let bytes = value.as_bytes();
    bytes.len() >= 2
        && bytes[0] == b'"'
        && bytes[bytes.len() - 1] == b'"'
        && bytes[1..bytes.len() - 1]
            .iter()
            .all(|&byte| byte == 0x21 || (0x23..=0x7e).contains(&byte) || byte >= 0x80)
}

fn media_type(value: &str) -> Option<String> {
    if !value.is_ascii() {
        return None;
    }
    let mut fields = value.split(';');
    let media_type = fields.next()?.trim_matches([' ', '\t']);
    let (kind, subtype) = media_type.split_once('/')?;
    if !token(kind) || !token(subtype) || kind == "*" || subtype == "*" {
        return None;
    }
    let mut names = BTreeSet::new();
    for parameter in fields {
        let (name, value) = parameter.trim_matches([' ', '\t']).split_once('=')?;
        let name = name.trim_matches([' ', '\t']);
        let value = value.trim_matches([' ', '\t']);
        if !token(name)
            || !names.insert(name.to_ascii_lowercase())
            || !(token(value) || quoted_parameter(value))
        {
            return None;
        }
    }
    Some(media_type.to_ascii_lowercase())
}

/// Deliberately conservative: parameter values may be tokens or bounded ASCII
/// quoted strings, including quoted-pair escapes. Semicolons within a quoted
/// value are refused instead of being guessed across the parameter delimiter.
fn quoted_parameter(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.len() < 2 || bytes[0] != b'"' || bytes[bytes.len() - 1] != b'"' {
        return false;
    }
    let mut escaped = false;
    for &byte in &bytes[1..bytes.len() - 1] {
        if escaped {
            if byte != b'\t' && !(b' '..=b'~').contains(&byte) {
                return false;
            }
            escaped = false;
        } else if byte == b'\\' {
            escaped = true;
        } else if byte == b'"' || byte != b'\t' && !(b' '..=b'~').contains(&byte) {
            return false;
        }
    }
    !escaped
}

#[cfg(test)]
mod tests {
    use super::*;

    fn now() -> Instant {
        Instant::from_unix_seconds(1_796_000_000)
    }

    #[test]
    fn allowlisted_metadata_is_normalized_without_retaining_other_headers() {
        let headers = parse(
            &[
                ("Content-Type", " \tTeXt/CsV; charset=\"utf-8\"\t "),
                ("Content-Length", " 00123 "),
                ("Content-Encoding", " IDENTITY "),
                ("ETag", " \tW/\"aBc\\123\" "),
                ("Last-Modified", "Sun, 06 Nov 1994 08:49:37 GMT"),
                ("Retry-After", " 45\t"),
                ("Location", " /next/data.csv "),
                ("Set-Cookie", "secret-cookie-value"),
                ("Authorization", "secret-credential"),
            ],
            now(),
        )
        .unwrap();
        assert!(headers.valid);
        assert_eq!(headers.content_type.as_deref(), Some("text/csv"));
        assert_eq!(headers.content_length, Some(123));
        assert_eq!(headers.content_encoding.as_deref(), Some("identity"));
        assert_eq!(headers.etag.as_deref(), Some("W/\"aBc\\123\""));
        assert_eq!(
            headers.last_modified.as_deref(),
            Some("Sun, 06 Nov 1994 08:49:37 GMT")
        );
        assert_eq!(headers.retry_after.as_deref(), Some("45"));
        assert_eq!(headers.location.as_deref(), Some("/next/data.csv"));
        assert!(!format!("{headers:?}").contains("secret"));
    }

    #[test]
    fn duplicate_ordinary_headers_withhold_metadata_but_preserve_valid_cooldown() {
        for name in [
            "Content-Type",
            "Content-Length",
            "ETag",
            "Last-Modified",
            "Location",
        ] {
            let duplicate = name.to_ascii_uppercase();
            let headers = parse(
                &[
                    (name, "ignored"),
                    (&duplicate, "different"),
                    ("Retry-After", "60"),
                ],
                now(),
            )
            .unwrap();
            assert!(!headers.valid, "{name}");
            assert_eq!(headers.retry_after.as_deref(), Some("60"));
            assert!(headers.content_type.is_none());
            assert!(headers.content_length.is_none());
            assert!(headers.etag.is_none());
            assert!(headers.last_modified.is_none());
            assert!(headers.location.is_none());
        }
    }

    #[test]
    fn malformed_or_duplicate_retry_after_never_becomes_missing_metadata() {
        for value in [
            "",
            "-1",
            "1.5",
            "never",
            "1\r\nX: yes",
            "18446744073709551616",
        ] {
            assert!(
                parse(&[("Retry-After", value)], now()).is_err(),
                "{value:?}"
            );
        }
        assert_eq!(
            parse(&[("Retry-After", "10"), ("retry-after", "10")], now()),
            Err(HarvestError::Governor(GovernorError::InvalidRetryAfter))
        );
        let oversized = "1".repeat(MAX_VALUE_BYTES + 1);
        assert!(parse(&[("Retry-After", &oversized)], now()).is_err());
        for name in [
            "Retry-After ",
            " Retry-After",
            "\tRETRY-AFTER",
            "Retry-After\r\n",
        ] {
            assert_eq!(
                parse(&[(name, "15")], now()),
                Err(HarvestError::Governor(GovernorError::InvalidRetryAfter)),
                "{name:?}"
            );
        }
    }

    #[test]
    fn invalid_names_controls_and_large_ordinary_values_do_not_discard_retry_after() {
        let oversized = "x".repeat(MAX_VALUE_BYTES + 1);
        for pair in [
            ("Bad Header", "value"),
            ("X-Other", "value\r\nInjected: yes"),
            ("Content-Type", "text/csv\0"),
            ("ETag", oversized.as_str()),
        ] {
            let headers = parse(&[pair, ("Retry-After", "90")], now()).unwrap();
            assert!(!headers.valid);
            assert_eq!(headers.retry_after.as_deref(), Some("90"));
        }
    }

    #[test]
    fn entity_tags_preserve_strong_weak_and_empty_exact_tokens() {
        for value in ["\"\"", "\"abc-123\"", "W/\"opaque\"", "\"a\\b\""] {
            let headers = parse(&[("ETag", value)], now()).unwrap();
            assert!(headers.valid, "{value}");
            assert_eq!(headers.etag.as_deref(), Some(value));
        }
        for value in [
            "unquoted",
            "w/\"lower\"",
            "W/ \"space\"",
            "\"two words\"",
            "\"a\"b\"",
            "\"unclosed",
        ] {
            let headers = parse(&[("ETag", value)], now()).unwrap();
            assert!(!headers.valid, "{value}");
            assert!(headers.etag.is_none());
        }
    }

    #[test]
    fn decimal_lengths_are_exact_and_ambiguous_lengths_are_invalid() {
        for (value, expected) in [("0", 0), ("00042", 42), ("18446744073709551615", u64::MAX)] {
            let headers = parse(&[("Content-Length", value)], now()).unwrap();
            assert!(headers.valid);
            assert_eq!(headers.content_length, Some(expected));
        }
        for value in ["", "-1", "+1", "1, 1", "1 0", "1.0", "18446744073709551616"] {
            let headers = parse(&[("Content-Length", value)], now()).unwrap();
            assert!(!headers.valid, "{value}");
            assert!(headers.content_length.is_none());
        }
    }

    #[test]
    fn media_types_require_a_single_concrete_type_and_unambiguous_parameters() {
        for value in [
            "Application/Xml",
            "text/csv; charset=utf-8",
            "text/csv; charset = \"UTF-8\"",
        ] {
            assert!(
                parse(&[("Content-Type", value)], now()).unwrap().valid,
                "{value}"
            );
        }
        for value in [
            "text",
            "text/",
            "*/csv",
            "text/*",
            "text/csv, text/html",
            "text/csv;",
            "text/csv; charset",
            "text/csv; charset=utf-8; CHARSET=ascii",
            "text/csv; charset=\"unterminated",
            "text/csv; name=\"a;b\"",
        ] {
            let headers = parse(&[("Content-Type", value)], now()).unwrap();
            assert!(!headers.valid, "{value}");
            assert!(headers.content_type.is_none());
        }
    }

    #[test]
    fn last_modified_is_an_http_date_never_a_delta_or_invalid_calendar_value() {
        for value in [
            "Sun, 06 Nov 1994 08:49:37 GMT",
            "Sunday, 06-Nov-94 08:49:37 GMT",
            "Sun Nov  6 08:49:37 1994",
        ] {
            let headers = parse(&[("Last-Modified", value)], now()).unwrap();
            assert!(headers.valid, "{value}");
            assert_eq!(headers.last_modified.as_deref(), Some(value));
        }
        for value in [
            "120",
            "",
            "Mon, 06 Nov 1994 08:49:37 GMT",
            "Sun, 31 Feb 1994 08:49:37 GMT",
            "Sun, 06 Nov 1994 08:49:37 PST",
        ] {
            assert!(
                !parse(&[("Last-Modified", value)], now()).unwrap().valid,
                "{value}"
            );
        }
    }

    #[test]
    fn content_encoding_and_range_are_explicit_without_claiming_payload_validity() {
        let headers = parse(
            &[
                ("Content-Encoding", "gzip"),
                ("Content-Range", "bytes 0-9/10"),
            ],
            now(),
        )
        .unwrap();
        assert!(headers.valid);
        assert_eq!(headers.content_encoding.as_deref(), Some("gzip"));
        assert!(headers.content_range);
        assert!(
            !parse(&[("Content-Encoding", "gzip, br")], now())
                .unwrap()
                .valid
        );
    }

    #[test]
    fn global_limits_fail_instead_of_ignoring_an_unexamined_retry_after() {
        let many = vec![("X-Other", ""); MAX_HEADERS + 1];
        assert!(parse(&many, now()).is_err());
        let value = "x".repeat(MAX_VALUE_BYTES);
        let mut huge = vec![("X-Other", value.as_str()); 9];
        huge.push(("Retry-After", "86400"));
        assert!(parse(&huge, now()).is_err());
    }

    #[test]
    fn ordinary_header_arrival_order_does_not_change_parsed_metadata() {
        let mut values = vec![
            ("Content-Type", "text/csv"),
            ("Content-Length", "4"),
            ("ETag", "W/\"one\""),
            ("Retry-After", "17"),
            ("X-Ignored", "private"),
        ];
        let expected = parse(&values, now()).unwrap();
        values.reverse();
        assert_eq!(parse(&values, now()).unwrap(), expected);
    }

    #[test]
    fn repeated_unknown_fields_are_discarded_without_invalidating_content() {
        let headers = parse(
            &[
                ("Content-Type", "text/csv"),
                ("Set-Cookie", "first-secret"),
                ("set-cookie", "second-secret"),
                ("X-Ignored", "one"),
                ("x-ignored", "two"),
            ],
            now(),
        )
        .unwrap();
        assert!(headers.valid);
        assert_eq!(headers.content_type.as_deref(), Some("text/csv"));
        assert!(!format!("{headers:?}").contains("secret"));
    }
}
