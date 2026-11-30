//! NFC checking with a pinned Unicode database, without a platform dependency.
//!
//! Canonical decomposition, canonical ordering and canonical composition follow
//! UAX #15. Hangul is handled algorithmically. Table provenance/version is in
//! `unicode_data.rs`; unassigned code points in that version are inert.

mod data {
    include!("unicode_data.rs");
}

pub const VERSION: &str = data::UNICODE_VERSION;

fn ccc(ch: u32) -> u8 {
    data::CCC
        .binary_search_by_key(&ch, |row| row.0)
        .ok()
        .map_or(0, |index| data::CCC[index].1)
}

fn decompose(ch: u32, out: &mut Vec<u32>) {
    if (0xac00..0xd7a4).contains(&ch) {
        let s = ch - 0xac00;
        out.push(0x1100 + s / 588);
        out.push(0x1161 + (s % 588) / 28);
        if !s.is_multiple_of(28) {
            out.push(0x11a7 + s % 28);
        }
    } else if let Ok(index) = data::DECOMP.binary_search_by_key(&ch, |row| row.0) {
        let (_, a, b) = data::DECOMP[index];
        decompose(a, out);
        if b != 0 {
            decompose(b, out);
        }
    } else {
        out.push(ch);
    }
}

fn compose(a: u32, b: u32) -> Option<u32> {
    if (0x1100..0x1113).contains(&a) && (0x1161..0x1176).contains(&b) {
        return Some(0xac00 + (a - 0x1100) * 588 + (b - 0x1161) * 28);
    }
    if (0xac00..0xd7a4).contains(&a)
        && (a - 0xac00).is_multiple_of(28)
        && (0x11a8..0x11c3).contains(&b)
    {
        return Some(a + b - 0x11a7);
    }
    data::COMPOSE
        .binary_search_by_key(&(a, b), |row| (row.0, row.1))
        .ok()
        .map(|index| data::COMPOSE[index].2)
}

pub fn is_nfc(text: &str) -> bool {
    if text.is_ascii() {
        return true;
    }
    let mut decomposed = Vec::with_capacity(text.len());
    for ch in text.chars() {
        decompose(ch as u32, &mut decomposed);
    }
    // Stable sort each nonstarter run; avoid quadratic insertion sorting on an
    // attacker-controlled long run of combining marks.
    let mut start = 0;
    for index in 0..decomposed.len() {
        if ccc(decomposed[index]) == 0 {
            decomposed[start..index].sort_by_key(|ch| ccc(*ch));
            start = index + 1;
        }
    }
    decomposed[start..].sort_by_key(|ch| ccc(*ch));
    let mut normalized = Vec::with_capacity(decomposed.len());
    let mut starter: Option<usize> = None;
    let mut last_class = 0;
    for ch in decomposed {
        let class = ccc(ch);
        if let Some(index) = starter
            && (last_class == 0 || last_class < class)
            && let Some(composite) = compose(normalized[index], ch)
        {
            normalized[index] = composite;
            continue;
        }
        if class == 0 {
            starter = Some(normalized.len());
        }
        normalized.push(ch);
        last_class = class;
    }
    text.chars().map(|ch| ch as u32).eq(normalized)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_composition_and_blocking() {
        assert!(is_nfc("café"));
        assert!(!is_nfc("cafe\u{301}"));
        assert!(!is_nfc("\u{e9}\u{323}"));
        assert!(is_nfc("\u{1eb9}\u{301}"));
        assert!(!is_nfc("a\u{315}\u{300}"));
        assert!(is_nfc("\u{e0}\u{315}"));
        assert!(is_nfc("\u{301}\u{315}"));
        assert!(!is_nfc("\u{315}\u{301}"));
        assert!(!is_nfc("\u{212b}"));
        assert!(is_nfc("Å"));
    }

    #[test]
    fn hangul_composition() {
        assert!(is_nfc("각"));
        assert!(!is_nfc("\u{1100}\u{1161}\u{11a8}"));
        assert!(!is_nfc("가\u{11a8}"));
        assert!(is_nfc("\u{1100}\u{301}\u{1161}"));
    }
}
