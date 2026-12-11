//! Synthetic declarations exercise the real typed constructors and codec.
//! They assert no official Form 2 map, source rights grant or concept gate.
use super::*;

fn sid(value: &str) -> ScopeId { ScopeId::parse(value).unwrap() }
fn sha(value: u8) -> SourceSha256 {
    SourceSha256::parse_hex(&format!("{value:02x}").repeat(32)).unwrap()
}
fn at(value: i64) -> Instant { Instant::from_unix_seconds(value) }
fn all_labels() -> Label {
    Label::new([
        Restriction::Internal, Restriction::NonPublicTf, Restriction::Ssi,
        Restriction::ShipperConfidential(sid("synthetic-shipper")),
        Restriction::OperatorConfidential(sid("synthetic-operator")),
        Restriction::Ceii(sid("synthetic-purpose")),
        Restriction::Restricted(sid("synthetic-restriction")),
    ]).unwrap()
}
fn admitted(sequence: u64, ordinal: u32) -> FilingAdmission {
    FilingAdmission {
        sequence, ordinal,
        available_to_decider: AvailabilityTime::Supported(SupportedTime::new(at(40), at(42)).unwrap()),
        witness: hash(format!("synthetic witness {sequence} {ordinal}").as_bytes()),
        restrictions: SourceRestrictions {
            label: all_labels(),
            rights: RightsManifest::new((1..=4).map(|value| SourceRights {
                source: Digest::from_bytes(*sha(value).as_bytes()),
                terms: hash(format!("synthetic terms {value}").as_bytes()),
            })).unwrap(),
        },
    }
}
fn construction(kind: Construction) -> ConstructionCard {
    let mut rate_base = BTreeMap::from([
        (ReturnTerm::NetUtilityPlant, Rational::ONE),
        (ReturnTerm::AdIt, Rational::from_integer(-1)),
    ]);
    match kind {
        Construction::C1 => {}
        Construction::C2 => rate_base.extend([
            (ReturnTerm::WorkingCapital, Rational::ONE),
            (ReturnTerm::RegulatoryAssets, Rational::ONE),
            (ReturnTerm::RegulatoryLiabilities, Rational::from_integer(-1)),
        ]),
        Construction::C3 => {
            rate_base = BTreeMap::from([
                (ReturnTerm::NetUtilityPlant, Rational::new(1, 3).unwrap()),
                (ReturnTerm::WorksheetAdjustment(sid("synthetic-worksheet-row")), Rational::new(-7, 11).unwrap()),
            ]);
        }
        Construction::C4 => { rate_base.insert(ReturnTerm::Cwip, Rational::ONE); }
        Construction::C5 => { rate_base.remove(&ReturnTerm::AdIt); }
    }
    let mut admission = admitted(20 + kind as u64, u32::MAX - kind as u32);
    if kind == Construction::C4 { admission.available_to_decider = AvailabilityTime::Unknown; }
    ConstructionCard {
        construction: kind, method: sid(&format!("synthetic-{kind:?}")),
        metric: ReturnMetric::ReturnOnRateBase,
        base_timing: if kind == Construction::C3 { BaseTiming::MeanOpeningClosing } else { BaseTiming::Ending },
        tax_regime: match kind {
            Construction::C3 => TaxAllowanceRegime::PassThroughWithAddendum,
            Construction::C5 => TaxAllowanceRegime::PassThroughNoAllowance,
            _ => TaxAllowanceRegime::Corporate,
        },
        noi_definition: sid("synthetic-filed-income"),
        capital_structure_basis: sid("synthetic-total-capital"),
        debt_cost_basis: sid("synthetic-debt-not-subtracted"),
        effective: fpline_cos::annual_period(2025, 3600).unwrap(),
        rate_base,
        operating_income: if kind == Construction::C2 {
            BTreeMap::from([(ReturnTerm::OperatingIncome, Rational::ONE),
                (ReturnTerm::IncomeTaxAllowance, Rational::new(-1, 2).unwrap())])
        } else { BTreeMap::from([(ReturnTerm::OperatingIncome, Rational::ONE)]) },
        worksheet_501g: (kind == Construction::C3).then(|| sid("synthetic-not-official-501g")),
        source_sha256: sha(3), admission,
    }
}
fn qname(local: &str) -> FilingQName {
    FilingQName { namespace: "urn:fpline:synthetic-ror-codec".into(), local_name: local.into() }
}
fn fixture() -> ReturnPopulationInput {
    let period = fpline_cos::annual_period(2025, 3600).unwrap();
    let mut members = Vec::new();
    for member in 1..=2 {
        let respondent = FilingRespondent::Cid(sid(&format!("C{member:06}")));
        let mut cells = Vec::new();
        for term in [
            ReturnTerm::OperatingIncome, ReturnTerm::IncomeTaxAllowance, ReturnTerm::NetUtilityPlant,
            ReturnTerm::AdIt, ReturnTerm::WorkingCapital, ReturnTerm::RegulatoryAssets,
            ReturnTerm::RegulatoryLiabilities, ReturnTerm::Cwip,
            ReturnTerm::WorksheetAdjustment(sid("synthetic-worksheet-row")),
        ] {
            let positions: &[CellPosition] = if matches!(term, ReturnTerm::OperatingIncome | ReturnTerm::IncomeTaxAllowance) {
                &[CellPosition::Annual]
            } else { &[CellPosition::Opening, CellPosition::Closing] };
            for &position in positions {
                let index = cells.len();
                let locator = if member == 1 {
                    FilingLocator::PageLine { page: "synthetic-110".into(), line: format!("line-{index}"),
                        column: (index % 2 == 0).then(|| "synthetic-current".into()) }
                } else {
                    FilingLocator::Xbrl { element: qname(&format!("SyntheticFact{index}")),
                        context: format!("synthetic-context-{index}"),
                        dimensions: BTreeMap::from([
                            (qname("ExplicitAxis"), FilingDimensionValue::Explicit(qname("SyntheticMember"))),
                            (qname("TypedAxis"), FilingDimensionValue::Typed("<s:member> exact bytes </s:member>".into())),
                        ]),
                    }
                };
                let mut binding = ReturnCellBinding {
                    id: sid(&format!("cell-{index:02}")), term: term.clone(), position,
                    part_201_account: sid(&format!("synthetic-account-{index}")),
                    cell: FilingCell {
                        respondent: respondent.clone(), form: FilingForm::Form2,
                        period: match position {
                            CellPosition::Annual => FilingPeriod::Duration(period),
                            CellPosition::Opening => FilingPeriod::Instant(period.start()),
                            CellPosition::Closing => FilingPeriod::Instant(period.end()),
                        },
                        locator,
                    },
                    extraction: FilingExtraction { parser: sid("synthetic-xbrl"), parser_version: sid("v2") },
                    source_sha256s: BTreeSet::from([sha(1), sha(2)]),
                    concept_receipt: None,
                };
                if index != 1 {
                    binding.concept_receipt = Some(ConceptReceipt {
                        concept_contract: hash(b"synthetic independent concept contract"),
                        binding_digest: binding.binding_digest(), independent_check_sha256: sha(4),
                    });
                }
                cells.push(binding);
            }
        }
        members.push(ReturnMemberSpec { respondent, cells });
    }
    ReturnPopulationInput {
        mapping: ReturnPopulationMapping::from_admitted(ReturnPopulationSpec {
            id: sid("synthetic-complete-cohort"), recipe_digest: hash(b"synthetic-ror-codec-recipe"),
            scope: FilingDecisionScope {
                world: WorldId::parse("shp.rorcodec").unwrap(), context: sid("CELL-FIL"),
                principal: sid("synthetic-original-decider"), observation_policy: hash(b"synthetic-observation-policy"),
            },
            cut: QueryCut::new(RuntimeId::parse("anc_synthetic_codec").unwrap(), 900, at(2_000_000_000)).unwrap(),
            vintage_policy: FilingVintagePolicy::LatestAsKnownAt(at(2_000_000_000)),
            calendar_year: 2025, reporting_utc_offset_seconds: 3600,
            cards: [Construction::C1, Construction::C2, Construction::C3, Construction::C4, Construction::C5]
                .into_iter().map(construction).collect(),
            members, admission: admitted(30, 17),
        }).unwrap(),
        sender_taint: all_labels(),
    }
}
fn same(left: &ReturnPopulationInput, right: &ReturnPopulationInput) {
    assert_eq!(left.mapping, right.mapping);
    assert_eq!(left.sender_taint, right.sender_taint);
}
fn remap(value: &mut ReturnPopulationInput, change: impl FnOnce(&mut ReturnPopulationSpec)) {
    let mut spec = value.mapping.spec().clone();
    change(&mut spec);
    value.mapping = ReturnPopulationMapping::from_admitted(spec).unwrap();
}
fn object_mut(value: &mut JsonValue) -> &mut BTreeMap<String, JsonValue> {
    let JsonValue::Object(value) = value else { panic!("expected object") };
    value
}
fn array_mut(value: &mut JsonValue) -> &mut Vec<JsonValue> {
    let JsonValue::Array(value) = value else { panic!("expected array") };
    value
}
fn path<'a>(value: &'a mut JsonValue, keys: &[&str]) -> &'a mut JsonValue {
    let Some((key, rest)) = keys.split_first() else { return value; };
    let value = match value {
        JsonValue::Object(values) => values.get_mut(*key).unwrap(),
        JsonValue::Array(values) => &mut values[key.parse::<usize>().unwrap()],
        _ => panic!("expected path container"),
    };
    path(value, rest)
}
fn sealed(value: &mut JsonValue) -> Vec<u8> {
    let checksum = hash(&json::encode(value.get("payload").unwrap()).unwrap());
    object_mut(value).insert("checksum".into(), text(checksum));
    json::encode(value).unwrap()
}
fn encoded_fixture() -> (Vec<u8>, JsonValue) {
    let bytes = encode_population(&fixture()).unwrap();
    let value = json::parse(&bytes).unwrap();
    (bytes, value)
}

#[test]
fn round_trip_preserves_complete_population_cards_source_concepts_and_admission_provenance() {
    let original = fixture();
    let bytes = encode_population(&original).unwrap();
    let restored = decode_population(&bytes).unwrap();
    same(&original, &restored);
    assert_eq!(encode_population(&restored).unwrap(), bytes);
    assert_eq!(restored.mapping.spec().members.len(), 2);
    assert_eq!(restored.mapping.spec().cards.len(), 5);
    assert_eq!(restored.mapping.spec().admission.ordinal, 17);
    assert_eq!(restored.mapping.spec().cards[0].admission.ordinal, u32::MAX);
    assert_eq!(restored.mapping.spec().cards[3].admission.available_to_decider, AvailabilityTime::Unknown);
    assert_eq!(restored.mapping.spec().cards[2].base_timing, BaseTiming::MeanOpeningClosing);
    assert_eq!(restored.mapping.spec().cards[2].tax_regime, TaxAllowanceRegime::PassThroughWithAddendum);
    for (left, right) in original.mapping.spec().members.iter().zip(&restored.mapping.spec().members) {
        for (left, right) in left.cells.iter().zip(&right.cells) {
            assert_eq!(left.binding_digest(), right.binding_digest());
            assert_eq!(left.concept_receipt, right.concept_receipt);
        }
    }
}

#[test]
fn archive_preserves_all_vintage_policies_and_full_width_exact_rationals() {
    for policy in [
        FilingVintagePolicy::AsOriginallyFiled,
        FilingVintagePolicy::LatestAsKnownAt(at(i64::MAX)),
        FilingVintagePolicy::AsUsedBy(LegalFactId::parse(&format!("lf_{}", hash(b"synthetic order"))).unwrap()),
    ] {
        let mut original = fixture();
        remap(&mut original, |spec| {
            spec.vintage_policy = policy;
            spec.cards[2].rate_base.insert(ReturnTerm::NetUtilityPlant, Rational::new(i128::MIN, u128::MAX).unwrap());
            spec.cards[2].rate_base.insert(ReturnTerm::WorksheetAdjustment(sid("synthetic-worksheet-row")), Rational::from_integer(i128::MAX));
        });
        same(&original, &decode_population(&encode_population(&original).unwrap()).unwrap());
    }
}

#[test]
fn missing_or_mismatched_concept_receipts_remain_unqualified_declarations() {
    let mut original = fixture();
    remap(&mut original, |spec| {
        spec.members[0].cells[0].concept_receipt.as_mut().unwrap().binding_digest = hash(b"deliberately mismatched binding");
        spec.members[0].cells[1].concept_receipt = None;
    });
    let restored = decode_population(&encode_population(&original).unwrap()).unwrap();
    same(&original, &restored);
    let first = &restored.mapping.spec().members[0].cells[0];
    assert_ne!(first.concept_receipt.as_ref().unwrap().binding_digest, first.binding_digest());
    assert!(restored.mapping.spec().members[0].cells[1].concept_receipt.is_none());
}

#[test]
fn rebind_changes_effective_identity_without_rewriting_the_admitted_archive() {
    let original = fixture();
    let bytes = encode_population(&original).unwrap();
    let mut later = decode_population(&bytes).unwrap();
    remap(&mut later, |spec| {
        spec.cut = QueryCut::new(RuntimeId::parse("anc_later").unwrap(), 901, at(2_000_000_100)).unwrap();
        spec.vintage_policy = FilingVintagePolicy::LatestAsKnownAt(spec.cut.at());
        spec.admission = admitted(901, 0);
    });
    assert_ne!(later.mapping.fingerprint(), original.mapping.fingerprint());
    assert_ne!(encode_population(&later).unwrap(), bytes);
    assert_eq!(later.mapping.spec().members, original.mapping.spec().members);
    assert_eq!(later.mapping.spec().cards, original.mapping.spec().cards);
    same(&original, &decode_population(&bytes).unwrap());
}

#[test]
fn checksum_mapping_fingerprint_schema_and_exact_bytes_are_independent_integrity_fences() {
    let (bytes, original) = encoded_fixture();
    let mut changed = original.clone();
    *path(&mut changed, &["payload", "mapping", "scope", "principal"]) = text("different-decider");
    assert!(decode_population(&json::encode(&changed).unwrap()).is_err());
    // Even a recomputed transport checksum cannot disguise a changed mapping.
    assert!(decode_population(&sealed(&mut changed)).is_err());
    let mut changed = original.clone();
    array_mut(path(&mut changed, &["payload", "mapping", "members"])).pop();
    assert!(decode_population(&sealed(&mut changed)).is_err());
    let mut changed = original.clone();
    *path(&mut changed, &["payload", "mapping_digest"]) = text(hash(b"wrong mapping"));
    assert!(decode_population(&sealed(&mut changed)).is_err());
    let mut changed = original;
    *path(&mut changed, &["schema"]) = text("fpline.ror-population/2");
    assert!(decode_population(&sealed(&mut changed)).is_err());
    let mut whitespace = bytes.clone();
    whitespace.push(b'\n');
    assert!(decode_population(&whitespace).is_err());
    for length in [0, 1, bytes.len() / 2, bytes.len() - 1] {
        assert!(decode_population(&bytes[..length]).is_err());
    }
    assert!(decode_population(&vec![b' '; MAX_POPULATION_BYTES + 1]).is_err());
}

#[test]
fn unknown_fields_duplicate_keys_and_normalized_collection_aliases_are_rejected() {
    let (bytes, original) = encoded_fixture();
    for keys in [
        vec![], vec!["payload"], vec!["payload", "mapping"],
        vec!["payload", "mapping", "scope"], vec!["payload", "mapping", "cut"],
        vec!["payload", "mapping", "admission"],
        vec!["payload", "mapping", "cards", "0"],
        vec!["payload", "mapping", "members", "0"],
        vec!["payload", "mapping", "members", "0", "cells", "0"],
        vec!["payload", "mapping", "members", "0", "cells", "0", "extraction"],
        vec!["payload", "mapping", "members", "0", "cells", "0", "concept_receipt"],
    ] {
        let mut changed = original.clone();
        object_mut(path(&mut changed, &keys)).insert("undeclared".into(), JsonValue::Null);
        assert!(decode_population(&sealed(&mut changed)).is_err(), "unknown field at {keys:?}");
    }
    for keys in [
        vec!["payload", "sender_taint"],
        vec!["payload", "mapping", "admission", "restrictions", "rights"],
        vec!["payload", "mapping", "members", "0", "cells", "0", "source_sha256s"],
        vec!["payload", "mapping", "members", "1", "cells", "0", "cell", "locator", "dimensions"],
        vec!["payload", "mapping", "cards", "0", "rate_base"],
    ] {
        let mut changed = original.clone();
        let values = array_mut(path(&mut changed, &keys));
        values.push(values[0].clone());
        assert!(decode_population(&sealed(&mut changed)).is_err(), "duplicate at {keys:?}");
    }
    for keys in [
        vec!["payload", "mapping", "cards"],
        vec!["payload", "mapping", "members"],
        vec!["payload", "mapping", "members", "0", "cells"],
        vec!["payload", "mapping", "members", "0", "cells", "0", "source_sha256s"],
    ] {
        let mut changed = original.clone();
        array_mut(path(&mut changed, &keys)).reverse();
        assert!(decode_population(&sealed(&mut changed)).is_err(), "noncanonical order at {keys:?}");
    }
    let canonical = String::from_utf8(bytes).unwrap();
    let entry = format!("\"schema\":\"{SCHEMA}\"");
    let duplicate = canonical.replace(&entry, &format!("{entry},{entry}"));
    assert!(decode_population(duplicate.as_bytes()).is_err());
}

#[test]
fn typed_constructor_and_coordinate_failures_do_not_cross_the_archive_boundary() {
    let (_, original) = encoded_fixture();
    for (keys, replacement) in [
        (vec!["payload", "mapping", "admission", "sequence"], number(0)),
        (vec!["payload", "mapping", "admission", "ordinal"], number(u64::from(u32::MAX) + 1)),
        (vec!["payload", "mapping", "admission", "available"], JsonValue::Array(vec![number(42), number(40)])),
        (vec!["payload", "mapping", "cards", "0", "metric"], text("EarnedEquityReturn")),
        (vec!["payload", "mapping", "cards", "0", "effective"], JsonValue::Array(vec![number(40), number(42)])),
        (vec!["payload", "mapping", "cards", "2", "worksheet_501g"], JsonValue::Null),
        (vec!["payload", "mapping", "members", "0", "respondent"], text("C1")),
        (vec!["payload", "mapping", "members", "0", "cells", "0", "cell", "form"], text("2-A")),
        (vec!["payload", "mapping", "members", "0", "cells", "0", "position"], text("closing")),
        (vec!["payload", "mapping", "members", "0", "cells", "0", "source_sha256s"], JsonValue::Array(vec![])),
        (vec!["payload", "mapping", "members", "1", "cells", "0", "cell", "locator", "element"],
            JsonValue::Array(vec![text("urn:synthetic"), text("prefix:illegal-local")])),
    ] {
        let mut changed = original.clone();
        *path(&mut changed, &keys) = replacement;
        assert!(decode_population(&sealed(&mut changed)).is_err(), "{keys:?}");
    }
    for (numerator, denominator) in [
        ("01", "1"), ("+1", "1"), ("-0", "1"), ("1", "0"), ("2", "2"),
        ("170141183460469231731687303715884105728", "1"),
        ("1", "340282366920938463463374607431768211456"),
    ] {
        let mut changed = original.clone();
        *path(&mut changed, &["payload", "mapping", "cards", "2", "rate_base", "0", "numerator"]) = text(numerator);
        *path(&mut changed, &["payload", "mapping", "cards", "2", "rate_base", "0", "denominator"]) = text(denominator);
        assert!(decode_population(&sealed(&mut changed)).is_err(), "{numerator}/{denominator}");
    }
}

#[test]
fn source_dimension_cell_and_text_bounds_are_checked_before_typed_reconstruction() {
    let (_, original) = encoded_fixture();
    let mut changed = original.clone();
    *path(&mut changed, &["payload", "mapping", "members", "0", "cells", "0", "source_sha256s"]) =
        JsonValue::Array((1..=65).map(|value| text(sha(value).to_hex())).collect());
    assert!(decode_population(&sealed(&mut changed)).is_err());
    let mut changed = original.clone();
    let cells = array_mut(path(&mut changed, &["payload", "mapping", "members", "0", "cells"]));
    cells.resize(MAX_RETURN_CELLS_PER_MEMBER + 1, cells[0].clone());
    assert!(decode_population(&sealed(&mut changed)).is_err());
    let mut changed = original.clone();
    let dims = array_mut(path(&mut changed, &["payload", "mapping", "members", "1", "cells", "0", "cell", "locator", "dimensions"]));
    dims.resize(MAX_DIMENSIONS + 1, dims[0].clone());
    assert!(decode_population(&sealed(&mut changed)).is_err());
    let mut changed = original;
    *path(&mut changed, &["payload", "mapping", "members", "0", "cells", "0", "cell", "locator", "page"]) =
        text("x".repeat(MAX_TEXT + 1));
    assert!(decode_population(&sealed(&mut changed)).is_err());
}
