//! Pure lowercase hexadecimal encoding and strict even-length decoding (`BD-954`).

use std::fmt::Write as _;

/// Encode `bytes` as lowercase ASCII hex (`2 * bytes.len()` chars).
#[must_use]
pub fn encode(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        let _ = write!(&mut s, "{b:02x}");
    }
    s
}

/// Decode a non-empty even-length ASCII hex string (upper or lower case) into raw bytes.
pub fn decode(hex: &str) -> Result<Vec<u8>, &'static str> {
    let (pairs, rem) = hex.as_bytes().as_chunks::<2>();
    if pairs.is_empty() || !rem.is_empty() {
        return Err("hex string must be non-empty and even-length");
    }
    let mut out = Vec::with_capacity(pairs.len());
    for &[h, l] in pairs {
        let hi = hex_nibble(h).ok_or("invalid hex nibble")?;
        let lo = hex_nibble(l).ok_or("invalid hex nibble")?;
        out.push((hi << 4) | lo);
    }
    Ok(out)
}

const fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_roundtrip_and_rejects_bad_inputs() {
        assert_eq!(encode(&[0x00, 0xab, 0xff]), "00abff");
        assert_eq!(decode("00AbFF"), Ok(vec![0x00, 0xab, 0xff]));
        assert!(decode("").is_err());
        assert!(decode("abc").is_err());
        assert!(decode("zz").is_err());
    }
}
