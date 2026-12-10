//! Pure HTTP/1.1 response framing and RFC 9112 chunked transfer-coding decoder.
//!
//! No network I/O is performed here; callers supply raw captured response bytes
//! and enforce their own transport/byte-cap policies.

/// Parsed HTTP/1.1 response frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpFramedResponse {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
    pub transfer_complete: bool,
}

/// Parse raw HTTP/1.1 response bytes (skipping up to 4 interim `1xx` headers)
/// with strict `Content-Length` / `Transfer-Encoding: chunked` disambiguation
/// and bounded `max_bytes` body enforcement.
pub fn parse_http_response(raw: &[u8], max_bytes: usize) -> Result<HttpFramedResponse, String> {
    let mut slice = raw;
    let mut interim_skips = 0usize;
    let (status, headers, expected_len, is_chunked, body_raw) = loop {
        let split = slice
            .windows(4)
            .position(|w| w == b"\r\n\r\n")
            .ok_or_else(|| "malformed HTTP response: missing header terminator".to_owned())?;
        let head_str = std::str::from_utf8(&slice[..split])
            .map_err(|e| format!("non-UTF-8 HTTP headers: {e}"))?;
        let rest = &slice[split + 4..];
        let mut lines = head_str.split("\r\n");
        let status_line = lines
            .next()
            .ok_or_else(|| "empty HTTP status line".to_owned())?;
        let status: u16 = status_line
            .split_whitespace()
            .nth(1)
            .and_then(|s| s.parse().ok())
            .ok_or_else(|| format!("unparseable HTTP status line '{status_line}'"))?;
        if (100..200).contains(&status) && interim_skips < 4 {
            interim_skips += 1;
            slice = rest;
            continue;
        }
        let mut headers = Vec::new();
        let mut expected_len: Option<usize> = None;
        let mut is_chunked = false;
        for line in lines {
            if let Some((k, v)) = line.split_once(':') {
                let key = k.trim().to_owned();
                let val = v.trim().to_owned();
                if key.eq_ignore_ascii_case("content-length") {
                    if val.is_empty() || !val.bytes().all(|b| b.is_ascii_digit()) {
                        return Err(format!("invalid Content-Length '{val}'"));
                    }
                    let parsed = val
                        .parse::<usize>()
                        .map_err(|_| format!("invalid Content-Length '{val}'"))?;
                    if let Some(prev) = expected_len
                        && prev != parsed
                    {
                        return Err("conflicting duplicate Content-Length headers".into());
                    }
                    expected_len = Some(parsed);
                } else if key.eq_ignore_ascii_case("transfer-encoding")
                    && val.to_ascii_lowercase().contains("chunked")
                {
                    is_chunked = true;
                }
                headers.push((key, val));
            }
        }
        break (status, headers, expected_len, is_chunked, rest);
    };
    if is_chunked && expected_len.is_some() {
        return Err(
            "ambiguous HTTP response: both Content-Length and Transfer-Encoding: chunked present"
                .into(),
        );
    }
    let (body, transfer_complete) = if is_chunked {
        decode_chunked_body(body_raw, max_bytes)?
    } else {
        if body_raw.len() > max_bytes {
            return Err(format!(
                "HTTP body length {} exceeds max_bytes {max_bytes}",
                body_raw.len()
            ));
        }
        let complete = expected_len.is_none_or(|n| n == body_raw.len());
        (body_raw.to_vec(), complete)
    };
    Ok(HttpFramedResponse {
        status,
        headers,
        body,
        transfer_complete,
    })
}

/// Decode an RFC 9112 §7.1 chunked HTTP/1.1 body up to `max_bytes`, returning
/// `(decoded_bytes, transfer_complete)`.
pub fn decode_chunked_body(raw: &[u8], max_bytes: usize) -> Result<(Vec<u8>, bool), String> {
    let mut out = Vec::new();
    let mut pos = 0usize;
    while pos < raw.len() {
        let Some(rel) = raw[pos..].windows(2).position(|w| w == b"\r\n") else {
            return Ok((out, false));
        };
        let size_line = std::str::from_utf8(&raw[pos..pos + rel])
            .map_err(|_| "non-UTF-8 chunk size".to_owned())?;
        let (hex_part, ext_tail) = match size_line.split_once(';') {
            Some((h, t)) => (h.trim_end_matches([' ', '\t']), Some(t)),
            None => (size_line, None),
        };
        let is_tchar = |b: u8| {
            b.is_ascii_alphanumeric()
                || matches!(
                    b,
                    b'!' | b'#' | b'$' | b'%' | b'&' | b'\'' | b'*' | b'+' | b'-' | b'.'
                        | b'^' | b'_' | b'`' | b'|' | b'~'
                )
        };
        if let Some(tail) = ext_tail {
            let (mut exts, mut start, mut in_q, mut esc) = (Vec::new(), 0usize, false, false);
            for (idx, b) in tail.bytes().enumerate() {
                if esc {
                    esc = false;
                } else if in_q && b == b'\\' {
                    esc = true;
                } else if b == b'"' {
                    in_q = !in_q;
                } else if !in_q && b == b';' {
                    exts.push(&tail[start..idx]);
                    start = idx + 1;
                }
            }
            if in_q || esc {
                return Ok((out, false));
            }
            exts.push(&tail[start..]);
            let last_ext = exts.len() - 1;
            if exts.into_iter().enumerate().any(|(idx, ext)| {
                let ext = ext.trim_start_matches([' ', '\t']);
                let ext = if idx < last_ext {
                    ext.trim_end_matches([' ', '\t'])
                } else {
                    ext
                };
                let (name, val) = match ext.split_once('=') {
                    Some((n, v)) => (
                        n.trim_end_matches([' ', '\t']),
                        Some(v.trim_start_matches([' ', '\t'])),
                    ),
                    None => (ext, None),
                };
                if name.is_empty() || !name.bytes().all(is_tchar) {
                    return true;
                }
                match val {
                    None => false,
                    Some(v) if v.len() >= 2 && v.starts_with('"') && v.ends_with('"') => {
                        let mut it = v.as_bytes()[1..v.len() - 1].iter().copied();
                        while let Some(b) = it.next() {
                            let c = if b == b'\\' {
                                match it.next() {
                                    Some(e) => e,
                                    None => return true,
                                }
                            } else if b == b'"' {
                                return true;
                            } else {
                                b
                            };
                            if c != b'\t' && !(0x20..=0x7e).contains(&c) {
                                return true;
                            }
                        }
                        false
                    }
                    Some(v) => v.is_empty() || !v.bytes().all(is_tchar),
                }
            }) {
                return Ok((out, false));
            }
        }
        if hex_part.is_empty() || !hex_part.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Ok((out, false));
        }
        let Ok(chunk_len) = usize::from_str_radix(hex_part, 16) else {
            return Ok((out, false));
        };
        pos += rel + 2;
        if chunk_len == 0 {
            let trailer = &raw[pos..];
            let ok_trailer = trailer == b"\r\n"
                || trailer.strip_suffix(b"\r\n\r\n").is_some_and(|hdrs| {
                    std::str::from_utf8(hdrs).is_ok_and(|s| {
                        s.split("\r\n").all(|ln| {
                            ln.split_once(':').is_some_and(|(k, v)| {
                                !k.is_empty()
                                    && k.bytes().all(|b| b > 0x20 && b < 0x7f)
                                    && v.bytes().all(|b| b == b'\t' || (0x20..0x7f).contains(&b))
                            })
                        })
                    })
                });
            return Ok((out, ok_trailer));
        }
        if out.len().saturating_add(chunk_len) > max_bytes {
            return Err(format!("chunked HTTP body exceeds max_bytes {max_bytes}"));
        }
        if pos.saturating_add(chunk_len).saturating_add(2) > raw.len() {
            return Ok((out, false));
        }
        out.extend_from_slice(&raw[pos..pos + chunk_len]);
        pos += chunk_len;
        if &raw[pos..pos + 2] != b"\r\n" {
            return Ok((out, false));
        }
        pos += 2;
    }
    Ok((out, false))
}

#[cfg(test)]
mod tests {
    use super::{decode_chunked_body, parse_http_response};

    #[test]
    fn chunked_extensions_enforce_rfc9112_tchar_and_quoted_string() {
        assert!(!decode_chunked_body(b"5   ;\r\nhello\r\n0\r\n\r\n", 64).unwrap().1);
        assert!(!decode_chunked_body(b"5;;\r\nhello\r\n0\r\n\r\n", 64).unwrap().1);
        assert!(!decode_chunked_body(b"5;=v\r\nhello\r\n0\r\n\r\n", 64).unwrap().1);
        assert!(!decode_chunked_body(b"5;a b=1\r\nhello\r\n0\r\n\r\n", 64).unwrap().1);
        assert!(!decode_chunked_body(b"5;k=\"unterminated\\\r\nhello\r\n0\r\n\r\n", 64).unwrap().1);
        // RFC 9112 §7.1.1: trailing SP/HTAB after the final chunk-ext before CRLF is invalid.
        assert!(!decode_chunked_body(b"5;ext=1   \r\nhello\r\n0\r\n\r\n", 64).unwrap().1);
        assert!(!decode_chunked_body(b"5;ext\t\r\nhello\r\n0\r\n\r\n", 64).unwrap().1);
        assert!(!decode_chunked_body(b"0;ext=1 \r\n\r\n", 64).unwrap().1);
        assert_eq!(decode_chunked_body(b"5;a=1 ;b=2\r\nhello\r\n0\r\n\r\n", 64).unwrap(), (b"hello".to_vec(), true));
        assert_eq!(decode_chunked_body(b"5;ext=1\r\nhello\r\n0\r\n\r\n", 64).unwrap(), (b"hello".to_vec(), true));
        assert_eq!(decode_chunked_body(b"5;k=\"a \\\"b\"\r\nhello\r\n0\r\n\r\n", 64).unwrap(), (b"hello".to_vec(), true));
        assert_eq!(decode_chunked_body(b"5;k=\"a;b\"\r\nhello\r\n0\r\n\r\n", 64).unwrap(), (b"hello".to_vec(), true));
    }

    #[test]
    fn parse_http_response_handles_100_continue_and_rejects_ambiguous_framing() {
        let raw = b"HTTP/1.1 100 Continue\r\n\r\nHTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nhello";
        let resp = parse_http_response(raw, 64).unwrap();
        assert_eq!(resp.status, 200);
        assert_eq!(resp.body, b"hello");
        assert!(resp.transfer_complete);

        let amb = b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\nTransfer-Encoding: chunked\r\n\r\n5\r\nhello\r\n0\r\n\r\n";
        assert!(parse_http_response(amb, 64).is_err());
    }
}
