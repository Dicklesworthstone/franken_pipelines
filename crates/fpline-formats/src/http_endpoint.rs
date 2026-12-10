//! Strict HTTP/HTTPS endpoint parsing, formatting, and canonicalization.
//!
//! Pure string-level validation and normalization shared across service and
//! harvest codecs; performs no network I/O or DNS resolution.

/// Parse an HTTP or HTTPS endpoint into `(scheme, lowercase_dns_host, optional_nondefault_port, normalized_path_query)`.
pub fn parse_http_endpoint_parts(
    endpoint: &str,
) -> Result<(String, String, Option<u16>, String), String> {
    if endpoint.len() > 4_096
        || !endpoint.is_ascii()
        || endpoint.bytes().any(|b| {
            b <= 0x20
                || b == 0x7f
                || matches!(
                    b,
                    b'\\' | b'#' | b'{' | b'}' | b'*' | b'$' | b'"' | b'<' | b'>' | b'^' | b'`'
                        | b'|' | b'[' | b']'
                )
        })
    {
        return Err(
            "endpoint contains forbidden characters, fragment, non-ASCII, or exceeds 4096 bytes"
                .into(),
        );
    }
    let (scheme, rest) = endpoint
        .split_once("://")
        .ok_or_else(|| format!("missing scheme in '{endpoint}'"))?;
    if !matches!(scheme, "http" | "https") {
        return Err(format!("unsupported scheme '{scheme}'"));
    }
    let split = rest.find(['/', '?']).unwrap_or(rest.len());
    let (authority, suffix) = (&rest[..split], &rest[split..]);
    if authority.is_empty() || authority.contains(['@', '%']) {
        return Err(format!("invalid authority in '{endpoint}'"));
    }
    let (host, port) = match authority.split_once(':') {
        Some((h, p)) => {
            if h.is_empty()
                || p.is_empty()
                || p.starts_with('0')
                || !p.bytes().all(|b| b.is_ascii_digit())
            {
                return Err(format!("invalid host or port '{p}' in '{endpoint}'"));
            }
            let num = p
                .parse::<u16>()
                .map_err(|_| format!("invalid port '{p}'"))?;
            if num == 0 || (scheme == "http" && num == 80) || (scheme == "https" && num == 443) {
                return Err(format!("non-canonical or zero port '{p}' in '{endpoint}'"));
            }
            (h.to_owned(), Some(num))
        }
        None => (authority.to_owned(), None),
    };
    if host.len() > 253
        || host.split('.').any(|part| {
            part.is_empty()
                || part.len() > 63
                || part.starts_with('-')
                || part.ends_with('-')
                || !part
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        })
    {
        return Err(format!("invalid lowercase DNS host '{host}' in '{endpoint}'"));
    }
    let raw_pq = if suffix.is_empty() {
        "/".into()
    } else if suffix.starts_with('?') {
        format!("/{suffix}")
    } else {
        suffix.to_owned()
    };
    let hex_nib = |b: u8| match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    };
    let mut path_query = String::with_capacity(raw_pq.len());
    let pb = raw_pq.as_bytes();
    let mut off = 0usize;
    while off < pb.len() {
        if pb[off] != b'%' {
            path_query.push(char::from(pb[off]));
            off += 1;
            continue;
        }
        let (Some(hi), Some(lo)) = (
            pb.get(off + 1).copied().and_then(hex_nib),
            pb.get(off + 2).copied().and_then(hex_nib),
        ) else {
            return Err(format!("invalid percent-escape in '{endpoint}'"));
        };
        let dec = hi * 16 + lo;
        if dec <= b' ' || dec == 127 || matches!(dec, b'/' | b'\\' | b'%' | b'#' | b'?') {
            return Err(format!("forbidden percent-encoded byte in '{endpoint}'"));
        }
        if dec.is_ascii_alphanumeric() || matches!(dec, b'-' | b'.' | b'_' | b'~') {
            path_query.push(char::from(dec));
        } else {
            path_query.push('%');
            path_query.push(char::from(b"0123456789ABCDEF"[usize::from(hi)]));
            path_query.push(char::from(b"0123456789ABCDEF"[usize::from(lo)]));
        }
        off += 3;
    }
    let path_only = path_query.split('?').next().unwrap_or(&path_query);
    if path_only.contains("//")
        || path_only
            .split('/')
            .any(|part| matches!(part, "." | ".."))
    {
        return Err(format!("non-canonical path in '{endpoint}'"));
    }
    Ok((scheme.to_owned(), host, port, path_query))
}

/// Format parsed endpoint parts back into a canonical HTTP/HTTPS URL string.
pub fn format_http_endpoint(
    scheme: &str,
    host: &str,
    port: Option<u16>,
    path_query: &str,
) -> String {
    match port {
        Some(p) => format!("{scheme}://{host}:{p}{path_query}"),
        None => format!("{scheme}://{host}{path_query}"),
    }
}

/// Normalize an HTTP/HTTPS endpoint (case-folding scheme/host, stripping default
/// `:80`/`:443`, and normalizing unreserved percent-escapes) when valid; returns
/// the original string unchanged when malformed.
pub fn norm_http_endpoint(ep: &str) -> String {
    if ep.len() > 4_096 {
        return ep.to_owned();
    }
    let cand = ep.split_once("://").map_or_else(
        || ep.to_owned(),
        |(sc, rest)| {
            let (sl, sp) = (
                sc.to_ascii_lowercase(),
                rest.find(['/', '?']).unwrap_or(rest.len()),
            );
            let al = rest[..sp].to_ascii_lowercase();
            let auth = match (sl.as_str(), al.strip_suffix(":80"), al.strip_suffix(":443")) {
                ("http", Some(h), _) | ("https", _, Some(h)) if !h.contains(':') => h,
                _ => al.as_str(),
            };
            format!("{sl}://{auth}{}", &rest[sp..])
        },
    );
    parse_http_endpoint_parts(&cand)
        .map_or_else(|_| ep.to_owned(), |(sc, ho, po, pa)| format_http_endpoint(&sc, &ho, po, &pa))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_default_ports_case_and_unreserved_escapes() {
        assert_eq!(
            norm_http_endpoint("HTTPS://FERC.GOV:443/feed/%7Edata?k=%3a"),
            "https://ferc.gov/feed/~data?k=%3A"
        );
        assert_eq!(
            norm_http_endpoint("HTTP://example.com:80?x=1"),
            "http://example.com/?x=1"
        );
    }

    #[test]
    fn rejects_dot_segments_default_ports_and_forbidden_escapes() {
        assert!(parse_http_endpoint_parts("https://example.com:443/a").is_err());
        assert!(parse_http_endpoint_parts("https://example.com/a/../b").is_err());
        assert!(parse_http_endpoint_parts("https://example.com/%2Fsecret").is_err());
        assert!(parse_http_endpoint_parts("https://example.com/a#frag").is_err());
    }
}
