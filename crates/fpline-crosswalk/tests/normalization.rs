//! Synthetic comparison controls, not evidence of a company's legal identity.
use fpline_claim::ScopeId;
use fpline_core::hash::hash;
use fpline_crosswalk::normalization::{
    MAX_NAME_BYTES, MAX_SUFFIXES, NamePolicy, NormalizationError, UNICODE_VERSION,
};

fn policy(suffixes: &[&str]) -> NamePolicy {
    NamePolicy::from_admitted(
        ScopeId::parse("synthetic-corporate-suffix-policy").unwrap(),
        hash(b"independently supplied synthetic suffix list"),
        suffixes.iter().map(|s| (*s).to_owned()),
    )
    .unwrap()
}

#[test]
fn canonical_accents_case_and_corporate_suffixes_share_a_key() {
    let policy = policy(&["LP", "L.P."]);
    let precomposed = policy.normalize("Énergie Montréal, L.P.").unwrap();
    let decomposed = policy
        .normalize("E\u{301}NERGIE MONTRE\u{301}AL LP")
        .unwrap();
    assert_eq!(precomposed.as_str(), "energie montreal");
    assert_eq!(precomposed, decomposed);
    assert_eq!(UNICODE_VERSION, "15.0.0");
}

#[test]
fn full_case_folding_preserves_non_ascii_letters() {
    let policy = policy(&["GmbH"]);
    assert_eq!(
        policy.normalize("Straße GmbH").unwrap(),
        policy.normalize("STRASSE").unwrap()
    );
    assert_eq!(
        policy.normalize("ΟΣ").unwrap(),
        policy.normalize("ος").unwrap()
    );
    assert_eq!(policy.normalize("İSTANBUL").unwrap().as_str(), "istanbul");
}

#[test]
fn greek_combining_ypogegrammeni_is_folded_before_mark_removal() {
    let policy = policy(&[]);
    let precomposed = policy.normalize("\u{1f80}").unwrap();
    let decomposed = policy.normalize("\u{3b1}\u{313}\u{345}").unwrap();
    assert_eq!(precomposed.as_str(), "\u{3b1}\u{3b9}");
    assert_eq!(precomposed, decomposed);
}

#[test]
fn hangul_syllables_and_explicit_jamo_share_a_key() {
    let policy = policy(&[]);
    assert_eq!(
        policy.normalize("각").unwrap(),
        policy.normalize("\u{1100}\u{1161}\u{11a8}").unwrap()
    );
    assert_eq!(
        policy.normalize("가").unwrap(),
        policy.normalize("\u{1100}\u{1161}").unwrap()
    );
}

#[test]
fn suffixes_only_remove_complete_trailing_tokens() {
    let policy = policy(&["Company", "LP", "LLC", "Inc", "Holdings Company"]);
    assert_eq!(policy.normalize("Lincoln").unwrap().as_str(), "lincoln");
    assert_eq!(
        policy.normalize("Inc Energy").unwrap().as_str(),
        "inc energy"
    );
    assert_eq!(
        policy
            .normalize("Acme Holdings Company LP")
            .unwrap()
            .as_str(),
        "acme"
    );
    assert_eq!(
        policy.normalize("Acme Company LP").unwrap().as_str(),
        "acme"
    );
    assert_eq!(policy.normalize("LLC").unwrap().as_str(), "llc");
    assert_eq!(policy.normalize("Acme L.P.").unwrap().as_str(), "acme l p");
}

#[test]
fn policy_order_is_canonical_and_source_remains_part_of_identity() {
    let first = policy(&["LP", "Company", "Holdings Company"]);
    let reordered = policy(&["Holdings Company", "LP", "Company"]);
    assert_eq!(first, reordered);
    let changed = NamePolicy::from_admitted(
        first.id().clone(),
        hash(b"a different admitted policy source"),
        ["LP", "Company", "Holdings Company"]
            .into_iter()
            .map(str::to_owned),
    )
    .unwrap();
    assert_ne!(first.digest(), changed.digest());
    assert_eq!(first.normalize("Acme LP"), changed.normalize("Acme LP"));
}

#[test]
fn duplicate_canonical_suffixes_and_missing_source_are_rejected() {
    assert_eq!(
        NamePolicy::from_admitted(
            ScopeId::parse("suffixes").unwrap(),
            hash(b"source"),
            ["L.P.", "l p"].into_iter().map(str::to_owned),
        ),
        Err(NormalizationError::DuplicateSuffix)
    );
    assert_eq!(
        NamePolicy::from_admitted(
            ScopeId::parse("suffixes").unwrap(),
            fpline_core::Digest::from_bytes([0; 32]),
            Vec::<String>::new(),
        ),
        Err(NormalizationError::InvalidPolicy)
    );
}

#[test]
fn controls_unassigned_scalars_and_empty_comparisons_refuse() {
    let policy = policy(&[]);
    for (name, scalar) in [
        ("Acme\0LP", 0),
        ("Acme\nLP", 10),
        ("Acme\u{202e}", 0x202e),
        ("Acme\u{0378}", 0x0378),
        ("Acme\u{e000}", 0xe000),
    ] {
        assert_eq!(
            policy.normalize(name),
            Err(NormalizationError::UnsupportedScalar(scalar))
        );
    }
    for name in ["", " -- / & ", "\u{301}"] {
        assert_eq!(policy.normalize(name), Err(NormalizationError::Empty));
    }
}

#[test]
fn input_and_policy_bounds_are_explicit() {
    let policy = policy(&[]);
    assert_eq!(
        policy
            .normalize(&"A".repeat(MAX_NAME_BYTES))
            .unwrap()
            .as_str(),
        "a".repeat(MAX_NAME_BYTES)
    );
    assert_eq!(
        policy.normalize(&"A".repeat(MAX_NAME_BYTES + 1)),
        Err(NormalizationError::TooLong)
    );
    assert_eq!(
        policy.normalize(&"\u{301}".repeat(MAX_NAME_BYTES)),
        Err(NormalizationError::TooLong)
    );
    assert_eq!(
        NamePolicy::from_admitted(
            ScopeId::parse("suffixes").unwrap(),
            hash(b"source"),
            (0..=MAX_SUFFIXES).map(|n| format!("corporate suffix {n}")),
        ),
        Err(NormalizationError::TooLong)
    );
}

#[test]
fn punctuation_and_spacing_are_versioned_token_boundaries() {
    let policy = policy(&[]);
    assert_eq!(
        policy
            .normalize("  North—West / Energy  ")
            .unwrap()
            .as_str(),
        "north west energy"
    );
    assert_eq!(
        policy.normalize("North\u{00a0}West").unwrap().as_str(),
        "north west"
    );
    // Canonical normalization deliberately does not perform compatibility
    // transliteration or merge issuer-distinct letters into ASCII spellings.
    assert_ne!(policy.normalize("Øresund"), policy.normalize("Oresund"));
    assert_ne!(policy.normalize("ＡＣＭＥ"), policy.normalize("ACME"));
    assert!(!format!("{:?}", policy.normalize("Private Pipeline").unwrap()).contains("private"));
}
