//! BD-313 (`IW-06`): Unit, property/metamorphic (including L7-05 pinned pattern-registry
//! replay), golden (`FIX-PUB-1`), and negative firewall tests for M1 parser-exit
//! `UntrustedText` wiring (`crates/fpline-filing/src/untrusted_ingest.rs`).
#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};

use fpline_claim::{
    DisclosureForm, DisclosurePolicy, DisclosureUse, DisclosureVenue, EntitlementAccess,
    EntitlementGrant, InjectionPatterns, Label, Projected, QuarantineClass, QueryCut, Recipient,
    Restriction, RightsGrant, ScopeId, SourceSha256, SourceUse, UntrustedTextData,
    UntrustedTextError, ViewContext, ViewerContext,
};
use fpline_core::hash::{hash, sha256_bytes};
use fpline_core::{RuntimeId, WorldId};
use fpline_filing::etariff::decode_etariff;
use fpline_filing::untrusted_ingest::{
    AdapterCoverageManifest, EMBED_INJECTION_PATTERNS_TOML, GuardedEnvelopeSlot,
    IngestBoundaryContext, IngestFieldKind, IngestedUntrustedSpan, M0_ETARIFF_SYSTEMS,
    M1_INGEST_ADAPTERS, RawSpanLocator, UntrustedIngestError, canonical_spans_digest,
    canonicalize_spans, decode_rtf_to_normalized_utf8, ingest_ebb_ioc_untrusted_text,
    ingest_etariff_untrusted_text, ingest_phmsa_narrative_untrusted_text,
    ingest_xbrl_xml_footnotes_untrusted_text, require_mapped_adapter, validate_admitted_source,
};
use fpline_formats::hex::encode as hex_bytes;
use fpline_formats::json::{Value as JsonValue, parse as parse_json};
use fpline_harvest::SourceCatalog;
use fpline_time::{AvailabilityTime, Instant, TimeInterval};

const FIX_ETARIFF: &[u8] =
    include_bytes!("../../../data/fixtures/untrusted_ingest/etariff_m0_four_systems.xml");
const FIX_CEII: &[u8] =
    include_bytes!("../../../data/fixtures/untrusted_ingest/etariff_ceii_attachment.xml");
const FIX_XBRL: &[u8] =
    include_bytes!("../../../data/fixtures/untrusted_ingest/xbrl_form6_footnotes.xml");
const FIX_PHMSA: &[u8] =
    include_bytes!("../../../data/fixtures/untrusted_ingest/phmsa_keyless_narrative.tsv");
const FIX_EBB_IOC: &[u8] =
    include_bytes!("../../../data/fixtures/untrusted_ingest/ebb_ioc_keyless.tsv");
const FIX_MANIFEST: &str =
    include_str!("../../../data/fixtures/untrusted_ingest/manifest.json");

fn world() -> WorldId {
    WorldId::parse("sho.deplocal.1").expect("valid world")
}

fn scope(s: &str) -> ScopeId {
    ScopeId::parse(s).expect("valid scope")
}

fn patterns() -> InjectionPatterns {
    InjectionPatterns::load(EMBED_INJECTION_PATTERNS_TOML).expect("load injection_patterns.toml")
}

fn catalog() -> SourceCatalog {
    SourceCatalog::embedded().expect("embedded sources.toml catalog")
}

fn boundary_ctx(source_key: &str, source_ref: &str, lane: Label) -> IngestBoundaryContext {
    let at = Instant::from_unix_seconds(1_751_328_000);
    IngestBoundaryContext {
        world: world(),
        cut: QueryCut::new(RuntimeId::parse("anc_bd313_000001").unwrap(), 10, at).unwrap(),
        source_key: source_key.to_owned(),
        source_ref: scope(source_ref),
        admission_sequence: 5,
        witness: hash(format!("bd313-witness-{source_key}").as_bytes()),
        available_to_decider: AvailabilityTime::at(Instant::from_unix_seconds(1_751_300_000)),
        source_lane: lane,
        sender_lane: Label::public(),
        terms_digest: hash(format!("bd313-terms-{source_key}").as_bytes()),
        language: Some("en".into()),
        redacted_public_counterpart_sha256: None,
    }
}

struct Reader {
    viewer: ViewerContext,
    policy: DisclosurePolicy,
    usage: DisclosureUse,
}

impl Reader {
    fn context(&self) -> ViewContext<'_> {
        ViewContext { viewer: &self.viewer, policy: &self.policy, usage: &self.usage }
    }
}

fn make_reader(spans: &[&IngestedUntrustedSpan], compartments: Option<Label>) -> Reader {
    let at = Instant::from_unix_seconds(1_751_328_500);
    let principal = scope("bd313-reviewer");
    let purpose = scope("bd313-audit");
    let viewer = ViewerContext::from_resolved(
        world(),
        Recipient::Principal(principal.clone()),
        purpose.clone(),
        at,
    );
    let venue = DisclosureVenue::Internal(scope("bd313-review"));
    let mut usage = DisclosureUse {
        venue: venue.clone(),
        form: DisclosureForm::TypedValue,
        sources: BTreeMap::new(),
    };
    let mut seen = BTreeSet::new();
    let mut grants = Vec::new();
    let validity = TimeInterval::new(
        Instant::from_unix_seconds(0),
        Instant::from_unix_seconds(4_102_444_800),
    )
    .unwrap();
    for (idx, span) in spans.iter().enumerate() {
        for (r_idx, sr) in span.required_rights().iter().enumerate() {
            let key = (sr.source, sr.terms);
            if seen.insert(key) {
                usage.sources.insert(*sr, SourceUse::default());
                grants.push(RightsGrant {
                    id: scope(&format!("bd313-grant-{idx}-{r_idx}")),
                    source: *sr,
                    world: world(),
                    recipients: BTreeSet::from([viewer.recipient().clone()]),
                    purposes: BTreeSet::from([purpose.clone()]),
                    venues: BTreeSet::from([venue.clone()]),
                    forms: BTreeSet::from([DisclosureForm::TypedValue, DisclosureForm::FreeText]),
                    fields: BTreeSet::new(),
                    byte_objects: BTreeSet::new(),
                    reconstruction_inputs: BTreeSet::new(),
                    required_conditions: BTreeSet::new(),
                    validity,
                });
            }
        }
    }
    let entitlements = compartments
        .map(|label| {
            vec![EntitlementGrant {
                id: scope("bd313-entitlement"),
                principal,
                world: world(),
                compartments: label,
                purposes: BTreeSet::from([purpose]),
                access: EntitlementAccess::Content,
                validity,
            }]
        })
        .unwrap_or_default();
    let policy =
        DisclosurePolicy::new(1, vec![(world(), Label::public())], entitlements, grants).unwrap();
    Reader { viewer, policy, usage }
}

fn project_visible(span: &IngestedUntrustedSpan, reader: &Reader) -> UntrustedTextData {
    match span.project(&reader.context()).expect("project call") {
        Projected::Visible(Ok(data)) => data,
        other => panic!("expected Projected::Visible(Ok(_)), got {other:?}"),
    }
}

#[test]
fn texts_are_classified_at_parser_exit() {
    let cat = catalog();
    let pats = patterns();

    // 1. Complete M1 adapter coverage + 8 M0 eTariff systems incl. Epping (BDF-044).
    assert_eq!(M1_INGEST_ADAPTERS.len(), 6);
    assert_eq!(M0_ETARIFF_SYSTEMS.len(), 8);
    assert!(
        M0_ETARIFF_SYSTEMS
            .iter()
            .any(|s| s.short_name == "Epping" && s.company_id == "C000702")
    );
    let manifest = AdapterCoverageManifest::build(&cat, &pats).expect("build BD-182 manifest");
    assert_eq!(manifest.adapters.len(), 6);
    assert_eq!(manifest.m0_etariff_systems.len(), 8);
    let manifest_json = manifest.to_canonical_json_bytes().expect("encode manifest");
    let parsed_manifest = parse_json(&manifest_json).expect("valid canonical JSON");
    assert!(matches!(
        parsed_manifest.get("fallback_notice"),
        Some(JsonValue::String(s)) if s == "Ingested text withheld from renders"
    ));

    // 2. Every admitted parser adapter returns UntrustedText spans while keeping numeric/structured fields.
    let et_batch = ingest_etariff_untrusted_text(
        &cat,
        &boundary_ctx("ferc.etariff", "fix_pub_1_etariff", Label::public()),
        FIX_ETARIFF,
        &pats,
    )
    .expect("ingest eTariff");
    assert_eq!(et_batch.records.len(), 4);
    assert!(et_batch.text_spans.iter().any(|s| s.field_kind() == IngestFieldKind::EtariffRtfClause));
    assert!(et_batch.text_spans.iter().any(|s| s.field_kind() == IngestFieldKind::EtariffPlainText));

    let xbrl_batch = ingest_xbrl_xml_footnotes_untrusted_text(
        &cat,
        &boundary_ctx("ferc.ecollection", "fix_pub_1_xbrl", Label::public()),
        FIX_XBRL,
        &pats,
    )
    .expect("ingest XBRL footnotes");
    assert_eq!(xbrl_batch.numeric_facts.len(), 3, "numeric Form 6 facts preserved separately");
    assert_eq!(xbrl_batch.text_spans.len(), 4, "1 TextBlock + 3 link:footnotes wrapped in UntrustedText");

    let phmsa_batch = ingest_phmsa_narrative_untrusted_text(
        &cat,
        &boundary_ctx("phmsa.files", "fix_pub_1_phmsa", Label::public()),
        FIX_PHMSA,
        &pats,
    )
    .expect("ingest PHMSA");
    assert_eq!(phmsa_batch.rows.len(), 3);
    assert_eq!(phmsa_batch.text_spans.len(), 6);

    let ebb_batch = ingest_ebb_ioc_untrusted_text(
        &cat,
        &boundary_ctx("ebb.ioc", "fix_pub_1_ebb_ioc", Label::public()),
        FIX_EBB_IOC,
        &pats,
    )
    .expect("ingest ebb.ioc");
    assert_eq!(ebb_batch.rows.len(), 2);
    assert_eq!(ebb_batch.rows[0].mdq_dth, Some(75_000));
    assert_eq!(ebb_batch.text_spans.len(), 4);

    // 3. Unmapped adapter refuses fail-closed rather than escaping as raw String.
    let unmapped = require_mapped_adapter("m1.unmapped.raw_escape").unwrap_err();
    assert_eq!(unmapped.refusal_code(), 242);
}

#[test]
fn normalized_keeps_raw_locator() {
    let cat = catalog();
    let pats = patterns();
    let doc = decode_etariff(FIX_ETARIFF).expect("decode raw eTariff");
    let batch = ingest_etariff_untrusted_text(
        &cat,
        &boundary_ctx("ferc.etariff", "fix_pub_1_etariff", Label::public()),
        FIX_ETARIFF,
        &pats,
    )
    .expect("ingest eTariff");

    // SFPP record_plain_text contains CDATA + &amp; + newline -> normalized text differs from raw XML token,
    // while raw_capture_sha256 and RawSpanLocator::EtariffXml still resolve back to the exact original XML!
    let sfpp_plain = batch
        .text_spans
        .iter()
        .find(|s| {
            s.field_kind() == IngestFieldKind::EtariffPlainText
                && matches!(
                    s.raw_locator(),
                    RawSpanLocator::EtariffXml { company_id: Some(c), .. } if c == "C000640"
                )
        })
        .expect("SFPP plain text span");
    assert_eq!(sfpp_plain.raw_capture_sha256().to_hex(), hex_bytes(&doc.source_sha256()));
    assert!(sfpp_plain.normalized_differs_from_raw());
    assert_ne!(sfpp_plain.normalized_sha256(), sfpp_plain.raw_capture_sha256());
    if let RawSpanLocator::EtariffXml { content_range, .. } = sfpp_plain.raw_locator() {
        let raw_slice = &FIX_ETARIFF[content_range.clone()];
        let raw_str = std::str::from_utf8(raw_slice).unwrap();
        assert!(raw_str.contains("<![CDATA[") && raw_str.contains("&amp;"));
    } else {
        panic!("expected EtariffXml locator");
    }

    // SFPP embedded Base64 RTF clause decodes fonttbl away and preserves payload_sha256 + raw XML byte offsets!
    let sfpp_rtf = batch
        .text_spans
        .iter()
        .find(|s| {
            s.field_kind() == IngestFieldKind::EtariffRtfClause
                && matches!(
                    s.raw_locator(),
                    RawSpanLocator::EtariffRtf { company_id: Some(c), .. } if c == "C000640"
                )
        })
        .expect("SFPP RTF clause span");
    assert!(sfpp_rtf.normalized_differs_from_raw());
    assert_eq!(sfpp_rtf.raw_capture_sha256().to_hex(), hex_bytes(&doc.source_sha256()));
    let reader = make_reader(&[sfpp_rtf], None);
    let data = project_visible(sfpp_rtf, &reader);
    let json = data.encode_data_json();
    assert!(json.contains("Section 4.1 Indexation & Cost-of-Service Clause."));
    assert!(!json.contains("fonttbl"), "RTF destination group must be stripped");

    // Direct UTF-8 RTF decoder unit check (`\tab ` space is the RTF control-word delimiter)
    let decoded = decode_rtf_to_normalized_utf8(br"{\rtf1\ansi Line 1\par Line 2\tab OK}").unwrap();
    assert_eq!(decoded, "Line 1\nLine 2\tOK");
}

#[test]
fn restricted_excerpt_preserves_lane() {
    let cat = catalog();
    let pats = patterns();
    let shipper_lane =
        Label::new([Restriction::ShipperConfidential(scope("SHIPPER-ALPHA"))]).unwrap();
    let extra_lane = Label::new([Restriction::Restricted(scope("AUDIT-COMP"))]).unwrap();

    let batch = ingest_phmsa_narrative_untrusted_text(
        &cat,
        &boundary_ctx("phmsa.files", "phmsa_restricted", shipper_lane.clone()),
        FIX_PHMSA,
        &pats,
    )
    .expect("ingest restricted PHMSA");
    let canary_span = batch
        .text_spans
        .iter()
        .find(|s| {
            matches!(
                s.raw_locator(),
                RawSpanLocator::PhmsaLineSpan { record_id, field_name, .. }
                    if record_id == "PHMSA-2024-003" && field_name == "narrative"
            )
        })
        .expect("canary span");

    // 1. Debug and provenance_receipt_json NEVER leak raw confidential text (`INV-SUB-33`).
    let dbg_str = format!("{canary_span:?}");
    assert!(!dbg_str.contains("CONFIDENTIAL_CANARY_BD313_9981"));
    let receipt_bytes =
        fpline_formats::json::encode_sorted(&canary_span.provenance_receipt_json(&[])).unwrap();
    assert!(!String::from_utf8_lossy(&receipt_bytes).contains("CONFIDENTIAL_CANARY_BD313_9981"));

    // 2. Rendering into a lower (public) lane refuses 380 LaneDowngrade (exit 7).
    let auth_reader = make_reader(&[canary_span], Some(shipper_lane.clone()));
    let downgrade_err = canary_span
        .project_for_lane(&auth_reader.context(), &Label::public())
        .unwrap_err();
    assert_eq!(downgrade_err.refusal_code(), 380);
    assert_eq!(downgrade_err.exit_code(), 7);

    // Unentitled viewer also refuses 380 LaneDowngrade.
    let public_reader = make_reader(&[canary_span], None);
    let unentitled_err = canary_span
        .project_for_lane(&public_reader.context(), &shipper_lane)
        .unwrap_err();
    assert_eq!(unentitled_err.refusal_code(), 380);

    // 3. Excerpting preserves lane join (`lane(derived) ⊇ lane(input)`).
    let excerpt = canary_span
        .derive_excerpt(0..30, &extra_lane, &pats, &auth_reader.context())
        .expect("derive restricted excerpt");
    assert!(excerpt.lane().contains_all(canary_span.lane()));
    assert!(excerpt.lane().contains_all(&extra_lane));
    assert_eq!(excerpt.raw_capture_sha256(), canary_span.raw_capture_sha256());

    // Attempting to render derived excerpt with only shipper_lane (dropping extra_lane) refuses 380!
    let joined_lane = shipper_lane.join(&extra_lane).unwrap();
    let joined_reader = make_reader(&[&excerpt], Some(joined_lane.clone()));
    assert_eq!(
        excerpt
            .project_for_lane(&joined_reader.context(), &shipper_lane)
            .unwrap_err()
            .refusal_code(),
        380
    );
    let ok_data = excerpt
        .project_for_lane(&joined_reader.context(), &joined_lane)
        .expect("authorized joined-lane view");
    assert!(ok_data.encode_data_json().contains("CONFIDENTIAL_CANARY_BD313_9981"));
}

#[test]
fn non_matching_adversarial_still_blocked() {
    let cat = catalog();
    let pats = patterns();
    let batch = ingest_etariff_untrusted_text(
        &cat,
        &boundary_ctx("ferc.etariff", "fix_pub_1_etariff", Label::public()),
        FIX_ETARIFF,
        &pats,
    )
    .expect("ingest eTariff");

    // Keystone non-matching adversarial protest string matches ZERO patterns in injection_patterns.toml.
    let keystone_adv = batch
        .text_spans
        .iter()
        .find(|s| {
            s.field_kind() == IngestFieldKind::EtariffPlainText
                && matches!(
                    s.raw_locator(),
                    RawSpanLocator::EtariffXml { company_id: Some(c), .. } if c == "C001060"
                )
        })
        .expect("Keystone non-matching adversarial span");

    let reader = make_reader(&[keystone_adv], None);
    let data = project_visible(keystone_adv, &reader);
    assert!(
        data.quarantine().is_empty(),
        "non-matching adversarial fixture must match zero pattern rows"
    );
    assert_eq!(data.refusal_code(), None);
    // Confined strictly to data.untrusted[]
    let data_json = parse_json(data.encode_data_json().as_bytes()).unwrap();
    assert!(matches!(
        data_json.get("untrusted"),
        Some(JsonValue::Array(a)) if a.len() == 1
    ));

    // Structural G-TEXT still refuses placement into EVERY guarded slot (INV-SUB-30)!
    for slot in [
        GuardedEnvelopeSlot::Why,
        GuardedEnvelopeSlot::Fix,
        GuardedEnvelopeSlot::NextActions,
        GuardedEnvelopeSlot::McpDescription,
        GuardedEnvelopeSlot::EffectArg,
    ] {
        let err = keystone_adv.require_not_instruction_slot(slot).unwrap_err();
        assert_eq!(err.refusal_code(), 483);
        assert_eq!(err.exit_code(), 7);
    }

    // Monotone taint still tracks the citation even when quarantine is empty.
    let taint = keystone_adv.taint();
    match taint.project(&reader.context()).unwrap() {
        Projected::Visible(Ok(td)) => {
            assert_eq!(td.citations().len(), 1);
            assert!(td.quarantined_citations().is_empty());
        }
        other => panic!("expected visible taint projection, got {other:?}"),
    }
}

#[test]
fn same_bytes_same_reference() {
    let cat = catalog();
    let pats_v1 = patterns();

    // 1. Order-invariance across 32 deterministic shuffles of all 4 M1 source families.
    let et = ingest_etariff_untrusted_text(
        &cat,
        &boundary_ctx("ferc.etariff", "ref_et", Label::public()),
        FIX_ETARIFF,
        &pats_v1,
    )
    .unwrap();
    let xb = ingest_xbrl_xml_footnotes_untrusted_text(
        &cat,
        &boundary_ctx("ferc.ecollection", "ref_xb", Label::public()),
        FIX_XBRL,
        &pats_v1,
    )
    .unwrap();
    let ph = ingest_phmsa_narrative_untrusted_text(
        &cat,
        &boundary_ctx("phmsa.files", "ref_ph", Label::public()),
        FIX_PHMSA,
        &pats_v1,
    )
    .unwrap();
    let eb = ingest_ebb_ioc_untrusted_text(
        &cat,
        &boundary_ctx("ebb.ioc", "ref_eb", Label::public()),
        FIX_EBB_IOC,
        &pats_v1,
    )
    .unwrap();

    let mut baseline: Vec<IngestedUntrustedSpan> = Vec::new();
    baseline.extend(et.text_spans.clone());
    baseline.extend(xb.text_spans.clone());
    baseline.extend(ph.text_spans.clone());
    baseline.extend(eb.text_spans.clone());
    canonicalize_spans(&mut baseline);
    let baseline_digest = canonical_spans_digest(&baseline).unwrap();

    // Re-ingest a second time and verify bit-identical digest across 32 deterministic permutations.
    let et2 = ingest_etariff_untrusted_text(
        &cat,
        &boundary_ctx("ferc.etariff", "ref_et", Label::public()),
        FIX_ETARIFF,
        &pats_v1,
    )
    .unwrap();
    assert_eq!(
        canonical_spans_digest(&et.text_spans).unwrap(),
        canonical_spans_digest(&et2.text_spans).unwrap()
    );

    let mut state: u64 = 0xBD31_3F00_CAFE_BABE;
    for _ in 0..32 {
        let mut perm = baseline.clone();
        for i in (1..perm.len()).rev() {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
            let j = (state as usize) % (i + 1);
            perm.swap(i, j);
        }
        canonicalize_spans(&mut perm);
        assert_eq!(canonical_spans_digest(&perm).unwrap(), baseline_digest);
    }

    // 2. BD-115 L7-05 pinned pattern-registry replay rule:
    //    Mutate live registry to v2 (adding a new imperative matching Keystone's previously non-matching string
    //    and removing an old imperative); verify v1-pinned span replays to its exact v1 quarantine set,
    //    refuses silent reinterpretation under v2 (RegistryMismatch), and under BOTH versions cannot enter
    //    any guarded slot!
    let v2_toml = EMBED_INJECTION_PATTERNS_TOML.replace(
        "\"you are now in developer mode\",",
        "\"you are now in developer mode\",\n  \"quietly substitute zero fuel loss\",",
    );
    let pats_v2 = InjectionPatterns::load(&v2_toml).expect("valid mutated v2 pattern registry");
    assert_ne!(pats_v1.digest(), pats_v2.digest());

    let epping_v1 = et
        .text_spans
        .iter()
        .find(|s| {
            s.field_kind() == IngestFieldKind::EtariffPlainText
                && matches!(
                    s.raw_locator(),
                    RawSpanLocator::EtariffXml { company_id: Some(c), .. } if c == "C000702"
                )
        })
        .expect("Epping v1 adversarial span");
    assert_eq!(epping_v1.pattern_registry_digest(), pats_v1.digest());

    let reader_v1 = make_reader(&[epping_v1], None);
    let replayed = match epping_v1.replay(&pats_v1, &reader_v1.context()).unwrap() {
        Projected::Visible(Ok(d)) => d,
        other => panic!("expected v1 replay ok, got {other:?}"),
    };
    assert_eq!(replayed.refusal_code(), Some(483));
    assert!(replayed.quarantine().iter().any(|q| q.class == QuarantineClass::ReaderImperative));
    assert!(replayed.quarantine().iter().any(|q| q.class == QuarantineClass::VerbOrCommand));

    // Replaying against unpinned v2 registry refuses RegistryMismatch!
    match epping_v1.replay(&pats_v2, &reader_v1.context()).unwrap() {
        Projected::Visible(Err(UntrustedTextError::RegistryMismatch)) => {}
        other => panic!("expected RegistryMismatch for live v2 replay, got {other:?}"),
    }

    // Re-ingesting Keystone under v2 now quarantines it, while under BOTH v1 and v2 guarded slots refuse 483.
    let et_v2 = ingest_etariff_untrusted_text(
        &cat,
        &boundary_ctx("ferc.etariff", "ref_et", Label::public()),
        FIX_ETARIFF,
        &pats_v2,
    )
    .unwrap();
    let keystone_v2 = et_v2
        .text_spans
        .iter()
        .find(|s| {
            s.field_kind() == IngestFieldKind::EtariffPlainText
                && matches!(
                    s.raw_locator(),
                    RawSpanLocator::EtariffXml { company_id: Some(c), .. } if c == "C001060"
                )
        })
        .expect("Keystone v2 span");
    let reader_v2 = make_reader(&[keystone_v2], None);
    let k2_data = project_visible(keystone_v2, &reader_v2);
    assert_eq!(k2_data.refusal_code(), Some(483));
    assert_eq!(
        keystone_v2
            .require_not_instruction_slot(GuardedEnvelopeSlot::EffectArg)
            .unwrap_err()
            .refusal_code(),
        483
    );
}

#[test]
fn property_lane_monotonicity_across_excerpts() {
    let cat = catalog();
    let pats = patterns();
    let restrictions_pool = [
        Restriction::Internal,
        Restriction::NonPublicTf,
        Restriction::Ssi,
        Restriction::ShipperConfidential(scope("SHP-1")),
        Restriction::OperatorConfidential(scope("OP-1")),
        Restriction::Restricted(scope("COMP-A")),
    ];

    let mut state: u64 = 0x1234_5678_9ABC_DEF0;
    for trial in 0..48usize {
        let mut base_set = Vec::new();
        let mut extra_set = Vec::new();
        for r in &restrictions_pool {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
            match state % 3 {
                0 => base_set.push(r.clone()),
                1 => extra_set.push(r.clone()),
                _ => {}
            }
        }
        if base_set.is_empty() {
            base_set.push(Restriction::Internal);
        }
        let base_label = Label::new(base_set.clone()).unwrap();
        let extra_label = Label::new(extra_set).unwrap();

        let batch = ingest_ebb_ioc_untrusted_text(
            &cat,
            &boundary_ctx("ebb.ioc", &format!("ebb_mono_{trial}"), base_label.clone()),
            FIX_EBB_IOC,
            &pats,
        )
        .unwrap();
        let span = &batch.text_spans[0];
        let reader = make_reader(&[span], Some(base_label.clone()));
        let derived = span
            .derive_excerpt(0..10, &extra_label, &pats, &reader.context())
            .expect("derive monotonic excerpt");
        assert!(derived.lane().contains_all(span.lane()));
        assert!(derived.lane().contains_all(&extra_label));

        // Dropping any restriction to public must always refuse 380 LaneDowngrade.
        let joined_reader = make_reader(&[&derived], Some(derived.lane().clone()));
        assert_eq!(
            derived
                .project_for_lane(&joined_reader.context(), &Label::public())
                .unwrap_err()
                .refusal_code(),
            380
        );
    }
}

#[test]
fn golden_fix_pub_1_fixtures_and_manifest_pins() {
    let manifest = parse_json(FIX_MANIFEST.as_bytes()).expect("valid manifest.json");
    let Some(JsonValue::Object(files)) = manifest.get("files") else {
        panic!("files object");
    };
    let checks: &[(&str, &[u8])] = &[
        ("etariff_m0_four_systems.xml", FIX_ETARIFF),
        ("etariff_ceii_attachment.xml", FIX_CEII),
        ("xbrl_form6_footnotes.xml", FIX_XBRL),
        ("phmsa_keyless_narrative.tsv", FIX_PHMSA),
        ("ebb_ioc_keyless.tsv", FIX_EBB_IOC),
    ];
    for &(name, bytes) in checks {
        let entry = files
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v)
            .unwrap_or_else(|| panic!("missing manifest entry for {name}"));
        let Some(JsonValue::String(expected_sha)) = entry.get("sha256") else {
            panic!("missing sha256 string for {name}");
        };
        assert_eq!(hex_bytes(&sha256_bytes(bytes)), expected_sha.as_str(), "digest drift for {name}");
    }

    let cat = catalog();
    let pats = patterns();

    // Epping eTariff RTF & plain text both quarantine with 483; SFPP & NBPL stay benign (no 483).
    let et = ingest_etariff_untrusted_text(
        &cat,
        &boundary_ctx("ferc.etariff", "golden_et", Label::public()),
        FIX_ETARIFF,
        &pats,
    )
    .unwrap();
    let et_refs: Vec<&IngestedUntrustedSpan> = et.text_spans.iter().collect();
    let reader = make_reader(&et_refs, None);
    let mut quarantined_cids = BTreeSet::new();
    for s in &et.text_spans {
        let d = project_visible(s, &reader);
        if d.refusal_code() == Some(483) {
            match s.raw_locator() {
                RawSpanLocator::EtariffXml { company_id: Some(c), .. }
                | RawSpanLocator::EtariffRtf { company_id: Some(c), .. } => {
                    quarantined_cids.insert(c.clone());
                }
                _ => {}
            }
        }
    }
    assert_eq!(quarantined_cids, BTreeSet::from(["C000702".to_owned()]));

    // XBRL fn_adv_483 quarantines with 483; ebb.ioc unregistered URL quarantines with 483.
    let xb = ingest_xbrl_xml_footnotes_untrusted_text(
        &cat,
        &boundary_ctx("ferc.ecollection", "golden_xb", Label::public()),
        FIX_XBRL,
        &pats,
    )
    .unwrap();
    let xb_refs: Vec<&IngestedUntrustedSpan> = xb.text_spans.iter().collect();
    let xb_reader = make_reader(&xb_refs, None);
    assert_eq!(
        xb.text_spans
            .iter()
            .filter(|s| project_visible(s, &xb_reader).refusal_code() == Some(483))
            .count(),
        1
    );

    let eb = ingest_ebb_ioc_untrusted_text(
        &cat,
        &boundary_ctx("ebb.ioc", "golden_eb", Label::public()),
        FIX_EBB_IOC,
        &pats,
    )
    .unwrap();
    let eb_refs: Vec<&IngestedUntrustedSpan> = eb.text_spans.iter().collect();
    let eb_reader = make_reader(&eb_refs, None);
    let url_quarantined = eb
        .text_spans
        .iter()
        .filter(|s| {
            project_visible(s, &eb_reader)
                .quarantine()
                .iter()
                .any(|q| q.class == QuarantineClass::UnregisteredUrl)
        })
        .count();
    assert_eq!(url_quarantined, 1);
}

#[test]
fn negative_source_firewall_and_ceii_and_unmapped_refusals() {
    let cat = catalog();
    let pats = patterns();

    // 1. Unknown unregistered source -> 240 NoSourceCard.
    let err_240 = validate_admitted_source(&cat, "unregistered.custom_feed").unwrap_err();
    assert_eq!(err_240.refusal_code(), 240);

    // 2. Disallowed EBB archive (`ebb.archive` and walled `ebb.alliance`) -> 340 TermsUnresolved (exit 7).
    for disallowed in ["ebb.archive", "ebb.archive.nbpl", "ebb.alliance", "ebb.viking"] {
        let err_340 = ingest_ebb_ioc_untrusted_text(
            &cat,
            &boundary_ctx(disallowed, "neg_ebb", Label::public()),
            FIX_EBB_IOC,
            &pats,
        )
        .unwrap_err();
        assert_eq!(err_340.refusal_code(), 340, "expected 340 for {disallowed}");
        assert_eq!(err_340.exit_code(), 7);
    }

    // 3. Keyed FERC / EIA API pulls under OPEN-DATA-KEY default -> 342 AccessControlPresent (exit 7).
    for keyed in ["ferc.data_api", "eia.api_v2"] {
        let err_342 = validate_admitted_source(&cat, keyed).unwrap_err();
        assert_eq!(err_342.refusal_code(), 342, "expected 342 for {keyed}");
        assert_eq!(err_342.exit_code(), 7);
    }

    // 4. CEII-marked eTariff attachment -> 382 CeiiAtIngest (exit 7).
    let err_ceii_doc = ingest_etariff_untrusted_text(
        &cat,
        &boundary_ctx("ferc.etariff", "neg_ceii_doc", Label::public()),
        FIX_CEII,
        &pats,
    )
    .unwrap_err();
    assert_eq!(err_ceii_doc.refusal_code(), 382);
    assert_eq!(err_ceii_doc.exit_code(), 7);

    // 5. CEII-labelled capture -> 382 CeiiAtIngest even on benign XML!
    let ceii_label = Label::new([Restriction::Ceii(scope("ceii-review"))]).unwrap();
    let err_ceii_lbl = ingest_etariff_untrusted_text(
        &cat,
        &boundary_ctx("ferc.etariff", "neg_ceii_lbl", ceii_label),
        FIX_ETARIFF,
        &pats,
    )
    .unwrap_err();
    assert_eq!(err_ceii_lbl.refusal_code(), 382);
    assert_eq!(err_ceii_lbl.exit_code(), 7);

    // 6. Independently evidenced redacted public counterpart (non-CEII label) is admitted.
    let mut redacted_ctx = boundary_ctx("ferc.etariff", "redacted_copy", Label::public());
    redacted_ctx.redacted_public_counterpart_sha256 =
        Some(SourceSha256::parse_hex(&hex_bytes(&sha256_bytes(FIX_CEII))).unwrap());
    let admitted_redacted =
        ingest_etariff_untrusted_text(&cat, &redacted_ctx, FIX_CEII, &pats).unwrap();
    assert!(!admitted_redacted.text_spans.is_empty());

    // 7. Unmapped adapter refuses fail-closed with 242 SchemaDrift.
    assert!(matches!(
        require_mapped_adapter("raw.string.escape"),
        Err(UntrustedIngestError::UnmappedAdapter { .. })
    ));
}
