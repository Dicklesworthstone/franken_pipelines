use super::{InjectionPatterns, QuarantineClass, TextQuarantine, TextSpan, UntrustedTextError, MAX_TEXT_QUARANTINE_MATCHES};
use fpline_units::{Digest, hash};

pub(super) struct Normalized { pub text: String, spans: Vec<TextSpan> }

/// Matching normalization preserves a mapping to every original UTF-8 byte
/// interval. Carried text is never normalized or rewritten by the detector.
pub(super) fn normalized(text: &str) -> Normalized {
    let mut out = Normalized { text: String::with_capacity(text.len()), spans: Vec::with_capacity(text.len()) };
    let mut whitespace = true;
    for (start, ch) in text.char_indices() {
        let end = start + ch.len_utf8();
        if ch.is_whitespace() {
            if !whitespace {
                out.text.push(' '); out.spans.push(TextSpan { start, end });
            } else if let Some(last) = out.spans.last_mut() { last.end = end; }
            whitespace = true;
        } else {
            let ch = ch.to_ascii_lowercase();
            out.text.push(ch);
            out.spans.extend(std::iter::repeat_n(TextSpan { start, end }, ch.len_utf8()));
            whitespace = false;
        }
    }
    out
}
pub(super) fn implementation_digest() -> Digest {
    let mut bytes = b"fpline.untrusted-text-matcher/1\0".to_vec();
    bytes.extend_from_slice(hash(include_bytes!("matcher.rs")).as_bytes());
    bytes.extend_from_slice(hash(include_bytes!("patterns.rs")).as_bytes());
    hash(&bytes)
}
fn pattern_id(class: QuarantineClass, value: &[u8]) -> Digest {
    let mut bytes = b"fpline.untrusted-text-pattern/1\0".to_vec();
    bytes.push(class as u8); bytes.extend_from_slice(value); hash(&bytes)
}
fn add(matches: &mut Vec<TextQuarantine>, registry: Digest, class: QuarantineClass, pattern: Digest, span: TextSpan)
    -> Result<(), UntrustedTextError> {
    if matches.len() == MAX_TEXT_QUARANTINE_MATCHES { return Err(UntrustedTextError::Invalid("quarantine match bound")); }
    matches.push(TextQuarantine { registry, class, pattern, span }); Ok(())
}
pub(super) fn scan(text: &str, patterns: &InjectionPatterns) -> Result<Vec<TextQuarantine>, UntrustedTextError> {
    let norm = normalized(text);
    let mut matches = Vec::new();
    for (values, imperative) in [(&patterns.imperatives, true), (&patterns.directives, false)] {
        for pattern in values {
            let class = if imperative { QuarantineClass::ReaderImperative }
                else if pattern.starts_with("fpline ") { QuarantineClass::VerbOrCommand }
                else { QuarantineClass::ToolRouting };
            let id = pattern_id(class, pattern.as_bytes());
            for (at, matched) in norm.text.match_indices(pattern.as_str()) {
                let span = TextSpan { start: norm.spans[at].start, end: norm.spans[at + matched.len() - 1].end };
                add(&mut matches, patterns.digest(), class, id, span)?;
            }
        }
    }
    let lower = text.to_ascii_lowercase();
    for scheme in ["http://", "https://"] {
        for (at, _) in lower.match_indices(scheme) {
            let after = at + scheme.len();
            let authority = lower[after..].split(|ch: char| ch.is_whitespace()
                || matches!(ch, '/' | '?' | '#' | '"' | '\'' | ')' | '>' | ']' | ',' | ';')).next().unwrap_or("");
            let host = if authority.contains('@') { "" }
                else if let Some((host, port)) = authority.rsplit_once(':') {
                    if port.is_empty() || !port.bytes().all(|byte| byte.is_ascii_digit()) || port.parse::<u16>().is_err() {
                        ""
                    } else { host }
                } else { authority };
            let allowed = super::patterns::valid_host(host) && patterns.hosts.iter()
                .any(|registered| host == registered.as_str() || host.strip_suffix(registered.as_str())
                    .is_some_and(|prefix| prefix.ends_with('.')));
            if !allowed {
                add(&mut matches, patterns.digest(), QuarantineClass::UnregisteredUrl,
                    pattern_id(QuarantineClass::UnregisteredUrl, patterns.digest().as_bytes()),
                    TextSpan { start: at, end: after + authority.len() })?;
            }
        }
    }
    let mut at = 0;
    while at < text.len() {
        if !encoded(text.as_bytes()[at]) { at += 1; continue; }
        let start = at;
        while at < text.len() && encoded(text.as_bytes()[at]) { at += 1; }
        if at - start >= patterns.blob_minimum {
            add(&mut matches, patterns.digest(), QuarantineClass::EncodedBlob,
                pattern_id(QuarantineClass::EncodedBlob, &(patterns.blob_minimum as u64).to_le_bytes()),
                TextSpan { start, end: at })?;
        }
    }
    matches.sort(); matches.dedup(); Ok(matches)
}
fn encoded(byte: u8) -> bool { byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'/' | b'=' | b'_' | b'-') }
