//! Synthetic structural fixtures for BD-409, not sealed tariff or authority evidence.
use fpline_core::{
    ClauseId, Digest, RuntimeId, WorldId, determinism::{ClassifiedOutput, OutputClass},
    hash::hash, ids::ReceiptId, rate_basis::*,
};

#[test]
fn movement_enum_payloads_are_exact() {
    assert_eq!(RateBasisService::OUTPUT_CLASS, OutputClass::Exact);
    assert_eq!(RateBasisService::FIELD_CLASSES, &[
        ("Service.label", OutputClass::Exact),
        ("TariffItem.label", OutputClass::Exact),
    ]);
    assert_eq!(RateBasisCustomerScope::OUTPUT_CLASS, OutputClass::Exact);
    assert_eq!(RateBasisCustomerScope::FIELD_CLASSES, &[
        ("AllCustomers.label", OutputClass::Exact),
        ("Specific.label", OutputClass::Exact),
    ]);
}

fn movement() -> RateBasisMovement {
    RateBasisMovement {
        carrier: "C001060".into(),
        origin: "PT-Origin".into(),
        destination: "PT-Destination".into(),
        service_or_tariff_item: RateBasisService::TariffItem("Item 12".into()),
        customer_scope: RateBasisCustomerScope::Specific("committed shippers".into()),
        effective: RateBasisInterval::new(1_735_689_600, 1_767_225_600).unwrap(),
    }
}
fn cut() -> RateBasisKnowledgeCut {
    RateBasisKnowledgeCut {
        anchor: RuntimeId::parse("anc_ratebasis").unwrap(),
        sequence: 12,
        at_unix_seconds: 1_735_689_600,
    }
}
fn evidence() -> RateBasisEvidence {
    RateBasisEvidence {
        original_tag: Some("Negotiated (committed service)".into()),
        source_vintage: "filed 2024-12-20 / original".into(),
        receipt: ReceiptId::parse("rcpt_ratebasis").unwrap(),
        receipt_digest: hash(b"synthetic source receipt"),
        source_digest: RateBasisSourceDigest::Sha256([9; 32]),
        locator: Some("tariff document / Item 12 / section 3".into()),
        authority: Some(RateBasisAuthority {
            fact: RuntimeId::parse("lf_tariff").unwrap(),
            clause: ClauseId::parse("CLAUSE-item12-section3").unwrap(),
            status: RateBasisAuthorityStatus::Operative,
        }),
    }
}
fn handoff(
    movement: RateBasisMovement,
    cut: RateBasisKnowledgeCut,
    disposition: RateBasisDisposition,
    evidence: Vec<RateBasisEvidence>,
) -> Result<RateBasisHandoff, RateBasisError> {
    RateBasisHandoff::new(WorldId::parse("shp.ratebasis").unwrap(), movement, cut, disposition, evidence)
}
fn supported(rows: Vec<RateBasisEvidence>) -> RateBasisHandoff {
    handoff(movement(), cut(), RateBasisDisposition::Supported(RateBasisKind::Negotiated), rows).unwrap()
}

#[test]
fn five_kinds_round_trip_without_a_sixth_operative_kind() {
    for (kind, spelling) in [
        (RateBasisKind::Index, "index"),
        (RateBasisKind::CostBased, "cost_based"),
        (RateBasisKind::Negotiated, "negotiated"),
        (RateBasisKind::MarketBased, "market_based"),
        (RateBasisKind::Settlement, "settlement"),
    ] {
        assert_eq!(kind.as_str(), spelling);
        assert_eq!(kind.to_string(), spelling);
        assert_eq!(spelling.parse(), Ok(kind));
    }
    for unsupported in ["", "unknown", "Index", " index", "cost-based", "market-based", "committed"] {
        let error = RateBasisKind::parse(unsupported).unwrap_err();
        assert_eq!(error, RateBasisError::UnrecognizedKind);
        assert_eq!(error.refusal_code(), Some(272));
    }
}

#[test]
fn unknown_preserves_source_tag_receipt_and_unavailable_locator() {
    let mut row = evidence();
    row.original_tag = Some("  Unlisted / BASIS\t?\n".into());
    row.locator = None;
    row.authority = None;
    let unknown = handoff(movement(), cut(), RateBasisDisposition::Unresolved {
        reason: RateBasisUnresolvedReason::Unrecognized,
        detail: "owner has no supported binding for the exact source tag".into(),
    }, vec![row.clone()]).unwrap();
    assert_eq!(unknown.evidence(), &[row]);
    assert!(matches!(unknown.disposition(), RateBasisDisposition::Unresolved {
        reason: RateBasisUnresolvedReason::Unrecognized, ..
    }));
    assert_eq!(unknown.require_basis(), Err(RateBasisError::RateBasisJoinMissing));
    assert_eq!(unknown.require_operative().unwrap_err().refusal_code(), Some(272));
}

#[test]
fn movement_scope_required_and_service_discriminator_is_material() {
    let original = movement();
    for invalid in [
        RateBasisMovement { carrier: "c001060".into(), ..original.clone() },
        RateBasisMovement { carrier: "C001060 ".into(), ..original.clone() },
        RateBasisMovement { origin: String::new(), ..original.clone() },
        RateBasisMovement { destination: " ".into(), ..original.clone() },
        RateBasisMovement { service_or_tariff_item: RateBasisService::Service(String::new()), ..original.clone() },
    ] {
        assert!(handoff(invalid, cut(), RateBasisDisposition::Supported(RateBasisKind::Negotiated), vec![evidence()]).is_err());
    }
    for kind in [RateBasisKind::Negotiated, RateBasisKind::Settlement] {
        let mut scope = original.clone();
        scope.customer_scope = RateBasisCustomerScope::Unspecified;
        assert_eq!(handoff(scope.clone(), cut(), RateBasisDisposition::Supported(kind), vec![evidence()]),
            Err(RateBasisError::RateBasisJoinMissing));
        scope.customer_scope = RateBasisCustomerScope::AllCustomers("all customers in Item 12".into());
        assert_eq!(handoff(scope, cut(), RateBasisDisposition::Supported(kind), vec![evidence()]).unwrap().require_basis(), Ok(kind));
    }
    let item = supported(vec![evidence()]);
    let mut service = original;
    service.service_or_tariff_item = RateBasisService::Service("Item 12".into());
    let service = handoff(service, cut(), RateBasisDisposition::Supported(RateBasisKind::Negotiated), vec![evidence()]).unwrap();
    assert_ne!(item.fingerprint(), service.fingerprint());
    assert_eq!(item.movement().carrier, "C001060");
    assert!(RateBasisInterval::new(10, 10).is_err());
    assert!(RateBasisInterval::new(10, 9).is_err());
    assert!(RateBasisInterval::new(i64::MIN, i64::MAX).is_err());
}

#[test]
fn missing_and_conflicted_evidence_remain_visible_but_refuse_reliance() {
    let missing = handoff(movement(), cut(), RateBasisDisposition::Unresolved {
        reason: RateBasisUnresolvedReason::Missing,
        detail: "no basis at the selected movement and cut".into(),
    }, vec![]).unwrap();
    assert!(missing.evidence().is_empty());
    assert_eq!(missing.require_basis().unwrap_err().refusal_code(), Some(272));

    let mut other = evidence();
    other.original_tag = Some("index".into());
    other.receipt = ReceiptId::parse("rcpt_competing").unwrap();
    other.source_digest = RateBasisSourceDigest::Sha256([10; 32]);
    let conflict = handoff(movement(), cut(), RateBasisDisposition::Conflicted {
        reason: "selected sources contain overlapping incompatible basis versions".into(),
    }, vec![evidence(), other.clone()]).unwrap();
    assert_eq!(conflict.evidence().len(), 2);
    assert!(conflict.evidence().contains(&other));
    assert_eq!(conflict.require_basis().unwrap_err().refusal_code(), Some(272));
    assert_eq!(conflict.require_operative().unwrap_err().refusal_code(), Some(272));
}

#[test]
fn filed_or_proposed_authority_is_never_promoted_to_operative() {
    let operative = supported(vec![evidence()]);
    assert_eq!(operative.require_operative(), Ok(RateBasisKind::Negotiated));
    for status in [RateBasisAuthorityStatus::Filed, RateBasisAuthorityStatus::Proposed] {
        let mut row = evidence();
        row.authority.as_mut().unwrap().status = status;
        // Even another operative citation cannot launder this cited filed row.
        let filed = supported(vec![evidence(), row.clone()]);
        assert_eq!(filed.require_basis(), Ok(RateBasisKind::Negotiated));
        assert_eq!(filed.require_operative(), Err(RateBasisError::LegalStatusInsufficient));
        assert_eq!(filed.require_operative().unwrap_err().refusal_code(), Some(222));
        assert!(filed.evidence().contains(&row));
        assert_ne!(filed.fingerprint(), operative.fingerprint());
    }
}

#[test]
fn explicit_support_needs_clause_locator_and_nonzero_evidence() {
    let disposition = RateBasisDisposition::Supported(RateBasisKind::Negotiated);
    assert_eq!(handoff(movement(), cut(), disposition.clone(), vec![]), Err(RateBasisError::RateBasisJoinMissing));
    for absent_locator in [true, false] {
        let mut row = evidence();
        if absent_locator { row.locator = None; } else { row.authority = None; }
        assert_eq!(handoff(movement(), cut(), disposition.clone(), vec![row]), Err(RateBasisError::RateBasisJoinMissing));
    }
    for receipt_zero in [true, false] {
        let mut row = evidence();
        if receipt_zero { row.receipt_digest = Digest::from_bytes([0; 32]); }
        else { row.source_digest = RateBasisSourceDigest::Sha256([0; 32]); }
        assert!(handoff(movement(), cut(), disposition.clone(), vec![row]).is_err());
    }
    let mut row = evidence();
    row.authority.as_mut().unwrap().fact = RuntimeId::parse("clm_notlegal").unwrap();
    assert!(handoff(movement(), cut(), disposition, vec![row]).is_err());
}

#[test]
fn permuted_citations_preserve_every_distinct_tag_and_handoff_identity() {
    let first = evidence();
    let mut second = first.clone();
    second.original_tag = Some("NEGOTIATED".into());
    let mut third = first.clone();
    third.original_tag = Some(" negotiated ".into());
    let forward = supported(vec![first.clone(), second.clone(), third.clone()]);
    let reversed = supported(vec![third, second, first]);
    assert_eq!(forward, reversed);
    assert_eq!(forward.fingerprint(), reversed.fingerprint());
    assert_eq!(forward.evidence().len(), 3);
    assert_eq!(forward.evidence().iter().filter_map(|row| row.original_tag.as_deref()).collect::<std::collections::BTreeSet<_>>().len(), 3);
}

#[test]
fn knowledge_cut_has_anchor_sequence_and_time_and_is_not_latest_by_default() {
    let base = supported(vec![evidence()]);
    let mut invalid = cut();
    invalid.anchor = RuntimeId::parse("lf_notanchor").unwrap();
    assert!(handoff(movement(), invalid, RateBasisDisposition::Supported(RateBasisKind::Negotiated), vec![evidence()]).is_err());
    let mut invalid = cut();
    invalid.sequence = 0;
    assert!(handoff(movement(), invalid, RateBasisDisposition::Supported(RateBasisKind::Negotiated), vec![evidence()]).is_err());
    for changed in [
        RateBasisKnowledgeCut { anchor: RuntimeId::parse("anc_other").unwrap(), ..cut() },
        RateBasisKnowledgeCut { sequence: cut().sequence + 1, ..cut() },
        RateBasisKnowledgeCut { at_unix_seconds: cut().at_unix_seconds + 1, ..cut() },
    ] {
        let different = handoff(movement(), changed, RateBasisDisposition::Supported(RateBasisKind::Negotiated), vec![evidence()]).unwrap();
        assert_ne!(base.fingerprint(), different.fingerprint());
    }
    assert_eq!(base.cut(), &cut());
}

#[test]
fn source_algorithm_vintage_tags_and_authority_are_bound_to_fingerprint() {
    let base = supported(vec![evidence()]);
    let mut changes = Vec::new();
    let mut row = evidence(); row.source_digest = RateBasisSourceDigest::Blake3(Digest::from_bytes([9; 32])); changes.push(row);
    let mut row = evidence(); row.source_vintage = "amended vintage".into(); changes.push(row);
    let mut row = evidence(); row.original_tag = None; changes.push(row);
    let mut row = evidence(); row.original_tag = Some(String::new()); changes.push(row);
    let mut row = evidence(); row.receipt = ReceiptId::parse("rcpt_other").unwrap(); changes.push(row);
    let mut row = evidence(); row.receipt_digest = hash(b"different receipt"); changes.push(row);
    let mut row = evidence(); row.locator = Some("tariff document / Item 12 / section 4".into()); changes.push(row);
    let mut row = evidence(); row.authority.as_mut().unwrap().fact = RuntimeId::parse("lf_other").unwrap(); changes.push(row);
    let mut row = evidence(); row.authority.as_mut().unwrap().clause = ClauseId::parse("CLAUSE-item12-section4").unwrap(); changes.push(row);
    let mut identities = std::collections::BTreeSet::from([base.fingerprint()]);
    for row in changes { assert!(identities.insert(supported(vec![row]).fingerprint())); }
    let other_world = RateBasisHandoff::new(WorldId::parse("shp.otherbasis").unwrap(), movement(), cut(),
        RateBasisDisposition::Supported(RateBasisKind::Negotiated), vec![evidence()]).unwrap();
    assert_ne!(base.fingerprint(), other_world.fingerprint());
}
