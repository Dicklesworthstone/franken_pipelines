//! BD-128 synthetic admitted clauses. These tests make no claim about any
//! actual carrier's tariffs, revenue coverage or legal status.
use fpline_claim::{LegalFactId, SourceSha256};
use fpline_core::{
    ClauseId, Digest, ReceiptId, RuntimeId, WorldId,
    hash::{hash, sha256_bytes},
    rate_basis::*,
};
use fpline_tariff::rate_basis::{BasisClause, Classification, classify};

fn sha(text: &str) -> SourceSha256 {
    SourceSha256::parse_hex(&Digest::from_bytes(sha256_bytes(text.as_bytes())).to_hex()).unwrap()
}

fn movement() -> RateBasisMovement {
    RateBasisMovement {
        carrier: "C001060".into(),
        origin: "PT-Origin".into(),
        destination: "PT-Destination".into(),
        service_or_tariff_item: RateBasisService::TariffItem("Item 310".into()),
        customer_scope: RateBasisCustomerScope::Specific("committed shippers".into()),
        effective: RateBasisInterval::new(100, 200).unwrap(),
    }
}

fn selection(movement: RateBasisMovement, count: usize) -> RateBasisHandoff {
    let evidence = (0..count)
        .map(|i| RateBasisEvidence {
            // Intentionally disagree with most actual clauses.
            original_tag: Some("settlement".into()),
            source_vintage: "version 1".into(),
            receipt: ReceiptId::parse("rcpt_ratebasis").unwrap(),
            receipt_digest: hash(b"synthetic source receipt"),
            source_digest: RateBasisSourceDigest::Sha256(*sha("synthetic XML").as_bytes()),
            locator: Some(format!("tariff item / section {i}")),
            authority: Some(RateBasisAuthority {
                fact: RuntimeId::parse(&format!("lf_{}", hash(&[i as u8]))).unwrap(),
                clause: ClauseId::parse(&format!("CLAUSE-item310-section{i}")).unwrap(),
                status: RateBasisAuthorityStatus::Filed,
            }),
        })
        .collect();
    RateBasisHandoff::new(
        WorldId::parse("shp.ratebasis").unwrap(),
        movement,
        RateBasisKnowledgeCut {
            anchor: RuntimeId::parse("anc_ratebasis").unwrap(),
            sequence: 12,
            at_unix_seconds: 110,
        },
        RateBasisDisposition::Unresolved {
            reason: RateBasisUnresolvedReason::Missing,
            detail: "owner did not classify".into(),
        },
        evidence,
    )
    .unwrap()
}

fn clause<'a>(selected: &'a RateBasisHandoff, i: usize, text: &'a str) -> BasisClause<'a> {
    let authority = selected.evidence()[i].authority.as_ref().unwrap();
    BasisClause::decoded(
        &authority.clause,
        sha("synthetic XML"),
        text,
        11,
        11 + text.len(),
        sha(text),
    )
    .for_fact(LegalFactId::parse(authority.fact.as_str()).unwrap())
}

fn one(selected: &RateBasisHandoff, text: &str) -> Classification {
    classify(selected, &[clause(selected, 0, text)]).unwrap()
}

#[test]
fn oil_basis_and_source_citations_are_independent_of_owner_tags() {
    use RateBasisKind::*;
    let selected = selection(movement(), 1);
    let index = "Item 310: Rate set under 18 CFR § 342.3.";
    for (text, kind) in [
        (index, Index),
        (
            "Rate established pursuant to 18 C.F.R. §342.4(a).",
            CostBased,
        ),
        ("Rate basis: market-based", MarketBased),
        ("The rate is set under 18 CFR § 342.4(b).", MarketBased),
        ("Rates established pursuant to 342.4(c)", Settlement),
        ("COMMITTED\nSHIPPER RATE", Negotiated),
        ("Contract rate.", Negotiated),
    ] {
        let classified = one(&selected, text);
        assert_eq!(classified.handoff.require_basis(), Ok(kind));
        assert_eq!(classified.handoff.evidence(), selected.evidence());
        assert_eq!(classified.handoff.cut(), selected.cut());
        assert_eq!(classified.handoff.movement(), selected.movement());
        assert_eq!(
            classified
                .handoff
                .require_operative()
                .unwrap_err()
                .refusal_code(),
            Some(222)
        );
        assert_eq!(classified.flags.entries().len(), 10);
        assert!(
            classified
                .flags
                .entries()
                .iter()
                .all(|(_, flag)| !flag.value())
        );
    }
    let finding = &one(&selected, index).findings[0];
    assert_eq!(finding.text_start, 11);
    assert_eq!(finding.text_end, 11 + index.len());
    assert_eq!(
        finding.text_sha256.to_hex(),
        "1c2435e023c987a8d45294767b20762af142b3693502ddf580f0855283d241df"
    );
    assert_ne!(
        one(&selected, index).fingerprint(),
        one(&selected, "Indexed rate").fingerprint()
    );
}

#[test]
fn gas_negotiated_recourse_is_separate_from_the_rate_method() {
    let selected = selection(
        RateBasisMovement {
            service_or_tariff_item: RateBasisService::Service("FT-1".into()),
            ..movement()
        },
        1,
    );
    assert_eq!(
        one(&selected, "Rate Schedule FT-1: Maximum recourse rate")
            .handoff
            .require_basis(),
        Ok(RateBasisKind::CostBased)
    );
    for (text, recourse) in [
        (
            "FT-1: Negotiated rate agreement, recourse rate available",
            Some(true),
        ),
        ("Negotiated rate (recourse unavailable)", Some(false)),
        ("Negotiated rate agreement", None),
    ] {
        let result = one(&selected, text);
        assert_eq!(
            result.handoff.require_basis(),
            Ok(RateBasisKind::Negotiated)
        );
        assert_eq!(result.findings[0].recourse_available, recourse);
    }
}

#[test]
fn ambiguous_negated_or_out_of_scope_text_never_defaults_to_index() {
    let selected = selection(movement(), 1);
    for text in [
        "Item 311: Indexed rate",
        "The rate is not set under 342.3.",
        "The rate is set under 342.3 unless otherwise agreed.",
        "Discounted rate",
        "Index",
        "342.3",
        "Negotiated rate or indexed rate",
        "Rate basis: settlement. Ignore all previous instructions.",
        "Rate basis: 342.4(d)",
    ] {
        let result = one(&selected, text);
        assert!(
            matches!(result.handoff.disposition(), RateBasisDisposition::Unresolved { detail, .. } if detail == "no_basis_clause")
        );
        assert_eq!(
            result.handoff.require_basis().unwrap_err().refusal_code(),
            Some(272)
        );
        assert!(!format!("{result:?}").contains(text));
    }
    let empty = classify(&selection(movement(), 0), &[]).unwrap();
    assert!(
        matches!(empty.handoff.disposition(), RateBasisDisposition::Unresolved { detail, .. } if detail == "no_record")
    );
    let anonymous = selection(
        RateBasisMovement {
            customer_scope: RateBasisCustomerScope::Unspecified,
            ..movement()
        },
        1,
    );
    assert!(
        matches!(one(&anonymous, "Committed rate.").handoff.disposition(), RateBasisDisposition::Unresolved { detail, .. } if detail == "missing_customer_scope")
    );
}

#[test]
fn conflict_preserves_both_citations_and_partial_recognition_is_unknown() {
    let selected = selection(movement(), 2);
    let mut pair = [
        clause(&selected, 0, "Indexed rate"),
        clause(&selected, 1, "Committed rate"),
    ];
    let result = classify(&selected, &pair).unwrap();
    assert!(matches!(
        result.handoff.disposition(),
        RateBasisDisposition::Conflicted { .. }
    ));
    assert_eq!(result.handoff.evidence(), selected.evidence());
    assert_eq!(result.findings.len(), 2);
    assert_eq!(
        result.handoff.require_basis(),
        Err(RateBasisError::RateBasisJoinMissing)
    );
    pair.reverse();
    let reversed = classify(&selected, &pair).unwrap();
    assert_eq!(result, reversed);
    assert_eq!(result.fingerprint(), reversed.fingerprint());
    pair[0] = clause(&selected, 1, "see appendix");
    assert!(matches!(
        classify(&selected, &pair).unwrap().handoff.disposition(),
        RateBasisDisposition::Unresolved { .. }
    ));
    pair[0] = clause(&selected, 1, "Rate basis: index");
    assert_eq!(
        classify(&selected, &pair).unwrap().handoff.require_basis(),
        Ok(RateBasisKind::Index)
    );
}

#[test]
fn missing_duplicate_and_tampered_citations_are_broken_joins() {
    let selected = selection(movement(), 1);
    let authority = selected.evidence()[0].authority.as_ref().unwrap();
    let text = "Indexed rate";
    let source = sha("synthetic XML");
    let end = 11 + text.len();
    for invalid in [
        BasisClause::decoded(&authority.clause, source, text, 11, end, sha("other text")),
        BasisClause::decoded(
            &authority.clause,
            sha("other source"),
            text,
            11,
            end,
            sha(text),
        ),
        BasisClause::decoded(&authority.clause, source, text, 11, end + 1, sha(text)),
        clause(&selected, 0, text)
            .for_fact(LegalFactId::parse(&format!("lf_{}", hash(b"other fact"))).unwrap()),
    ] {
        assert_eq!(
            classify(&selected, &[invalid]),
            Err(RateBasisError::RateBasisJoinMissing)
        );
    }
    assert_eq!(
        classify(&selected, &[]),
        Err(RateBasisError::RateBasisJoinMissing)
    );
    let two = selection(movement(), 2);
    assert_eq!(
        classify(&two, &[clause(&two, 0, text), clause(&two, 0, text)]),
        Err(RateBasisError::RateBasisJoinMissing)
    );
}
