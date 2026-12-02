//! Bounded endpoint identity, not a general-purpose URL or HTTP client.
//!
//! DNS authorities only; no userinfo, fragments, backslashes, encoded path
//! separators or double-encoding. Templates vary only unreserved path/query
//! values. A request cannot replace a template's scheme, authority or structure.
use crate::HarvestError;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Url {
    pub text: String,
    pub origin: String,
    pub path_query: String,
}

impl Url {
    pub fn parse(text: &str) -> Result<Self, HarvestError> {
        if text.len() > 4_096 || !text.is_ascii()
            || text.bytes().any(|byte| byte <= b' ' || byte == 127 || matches!(byte, b'\\' | b'#' | b'{' | b'}' | b'*' | b'$'
                | b'"' | b'<' | b'>' | b'^' | b'`' | b'|' | b'[' | b']'))
        {
            return Err(invalid());
        }
        let (scheme, rest) = text.split_once("://").ok_or_else(invalid)?;
        if !matches!(scheme, "http" | "https") { return Err(invalid()); }
        let boundary = rest.find(['/', '?']).unwrap_or(rest.len());
        let authority = &rest[..boundary];
        if authority.is_empty() || authority.contains(['@', '%', '[', ']']) { return Err(invalid()); }
        let (host, port) = match authority.split_once(':') {
            Some((host, port)) => {
                if port.is_empty() || port.starts_with('0') || !port.bytes().all(|b| b.is_ascii_digit())
                    || port.parse::<u16>().ok().is_none_or(|value| value == 0)
                    || (scheme == "http" && port == "80") || (scheme == "https" && port == "443")
                { return Err(invalid()); }
                (host, Some(port))
            }
            None => (authority, None),
        };
        if host.len() > 253 || host.bytes().any(|b| b.is_ascii_uppercase())
            || host.split('.').any(|part| part.is_empty() || part.len() > 63
                || part.starts_with('-') || part.ends_with('-')
                || !part.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-'))
        { return Err(invalid()); }
        let suffix = &rest[boundary..];
        let suffix = if suffix.is_empty() { "/".to_owned() }
            else if suffix.starts_with('?') { format!("/{suffix}") } else { suffix.to_owned() };
        let path_query = normalize(&suffix)?;
        let path = path_query.split('?').next().ok_or_else(invalid)?;
        if path.contains("//") || path.split('/').any(|part| matches!(part, "." | "..")) {
            return Err(invalid());
        }
        let authority = port.map_or_else(|| host.to_owned(), |port| format!("{host}:{port}"));
        let origin = format!("{scheme}://{authority}");
        Ok(Self { text: format!("{origin}{path_query}"), origin, path_query })
    }
    pub fn robots_url(&self) -> String { format!("{}/robots.txt", self.origin) }
}

fn invalid() -> HarvestError { HarvestError::invalid("endpoint", "unsupported or ambiguous endpoint identity") }
fn unreserved(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~')
}
fn hex(byte: u8) -> Option<u8> {
    match byte { b'0'..=b'9' => Some(byte - b'0'), b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10), _ => None }
}
pub(crate) fn normalize(text: &str) -> Result<String, HarvestError> {
    if text.len() > 4_096 || !text.is_ascii()
        || text.bytes().any(|b| matches!(b, b'"' | b'<' | b'>' | b'^' | b'`' | b'|' | b'[' | b']' | b'{' | b'}'))
        || text.bytes().any(|b| b <= b' ' || b == 127 || matches!(b, b'\\' | b'#'))
    { return Err(invalid()); }
    let mut normalized = String::with_capacity(text.len());
    let bytes = text.as_bytes();
    let mut offset = 0;
    while offset < bytes.len() {
        let byte = bytes[offset];
        if byte != b'%' {
            normalized.push(char::from(byte));
            offset += 1;
            continue;
        }
        let hi = bytes.get(offset + 1).and_then(|b| hex(*b)).ok_or_else(invalid)?;
        let lo = bytes.get(offset + 2).and_then(|b| hex(*b)).ok_or_else(invalid)?;
        let decoded = hi * 16 + lo;
        if decoded <= b' ' || decoded == 127 || matches!(decoded, b'/' | b'\\' | b'%' | b'#' | b'?') {
            return Err(invalid());
        }
        if unreserved(decoded) { normalized.push(char::from(decoded)); }
        else {
            normalized.push('%');
            normalized.push(char::from(b"0123456789ABCDEF"[usize::from(hi)]));
            normalized.push(char::from(b"0123456789ABCDEF"[usize::from(lo)]));
        }
        offset += 3;
    }
    Ok(normalized)
}

pub(crate) fn validate_parameters(parameters: &BTreeMap<String, String>) -> Result<(), HarvestError> {
    for (name, value) in parameters {
        if name.is_empty() || name.len() > 64
            || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
            || value.is_empty() || value.len() > 256 || matches!(value.as_str(), "." | "..")
            || !value.bytes().all(unreserved)
        { return Err(HarvestError::invalid("parameters", "template values must be bounded unreserved components")); }
    }
    Ok(())
}

pub(crate) fn expand(template: &str, parameters: &BTreeMap<String, String>) -> Result<Url, HarvestError> {
    validate_parameters(parameters)?;
    let authority_end = template.find("://").ok_or_else(invalid)? + 3;
    let authority_end = template[authority_end..].find(['/', '?'])
        .map_or(template.len(), |at| at + authority_end);
    if template[..authority_end].contains(['{', '}']) { return Err(invalid()); }
    let mut output = String::new();
    let mut used = BTreeSet::new();
    let mut rest = template;
    while let Some(start) = rest.find('{') {
        output.push_str(&rest[..start]);
        let end = rest[start + 1..].find('}').ok_or_else(invalid)? + start + 1;
        let name = &rest[start + 1..end];
        let value = parameters.get(name).ok_or_else(|| HarvestError::invalid("parameters", "missing template value"))?;
        used.insert(name.to_owned());
        output.push_str(value);
        if output.len() > 4_096 { return Err(invalid()); }
        rest = &rest[end + 1..];
    }
    output.push_str(rest);
    if used != parameters.keys().cloned().collect() {
        return Err(HarvestError::invalid("parameters", "unused template parameter"));
    }
    Url::parse(&output)
}

/// Check a registry template without replacing it with a concrete source fact.
pub(crate) fn template_origin(template: &str) -> Result<String, HarvestError> {
    let mut parameters = BTreeMap::new();
    let mut rest = template;
    while let Some(start) = rest.find('{') {
        let end = rest[start + 1..].find('}').ok_or_else(invalid)? + start + 1;
        parameters.insert(rest[start + 1..end].to_owned(), "value".to_owned());
        rest = &rest[end + 1..];
        if parameters.len() > 32 { return Err(invalid()); }
    }
    Ok(expand(template, &parameters)?.origin)
}

#[cfg(test)]
mod tests;
