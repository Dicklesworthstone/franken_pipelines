#![forbid(unsafe_code)]

//! Real-binary Cargo integration test wrapper and compiled offline M1 parser probe for
//! `tests/e2e/ingest_untrusted_text_round_trip.sh` (`BD-313` / `IW-06` / `GATE-SEC-TEXT-01`).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::Command;

use fpline_claim::{
    DisclosureForm, DisclosurePolicy, DisclosureUse, DisclosureVenue, EntitlementAccess,
    EntitlementGrant, InjectionPatterns, Label, Projected, QueryCut, Recipient, Restriction,
    RightsGrant, ScopeId, SourceUse, ViewContext, ViewerContext,
};
use fpline_core::hash::hash;
use fpline_core::{RuntimeId, WorldId};
use fpline_filing::untrusted_ingest::{
    AdapterCoverageManifest, EMBED_INJECTION_PATTERNS_TOML, GuardedEnvelopeSlot,
    IngestBoundaryContext, IngestedUntrustedSpan, canonical_spans_digest,
    ingest_ebb_ioc_untrusted_text, ingest_etariff_untrusted_text,
    ingest_phmsa_narrative_untrusted_text, ingest_xbrl_xml_footnotes_untrusted_text,
    require_mapped_adapter, validate_admitted_source,
};
use fpline_formats::json::{Value as JsonValue, encode_sorted};
use fpline_formats::testlog::decode as decode_testlog;
use fpline_harvest::SourceCatalog;
use fpline_time::{AvailabilityTime, Instant, TimeInterval};

const CONFIDENTIAL_CANARY: &str = "CONFIDENTIAL_CANARY_BD313_9981";

fn make_ctx(source_key: &str, source_ref: &str, lane: Label) -> IngestBoundaryContext {
    let at = Instant::from_unix_seconds(1_751_328_000);
    IngestBoundaryContext {
        world: WorldId::parse("sho.deplocal.1").unwrap(),
        cut: QueryCut::new(RuntimeId::parse("anc_bd313_e2e001").unwrap(), 10, at).unwrap(),
        source_key: source_key.to_owned(),
        source_ref: ScopeId::parse(source_ref).unwrap(),
        admission_sequence: 5,
        witness: hash(format!("bd313-e2e-witness-{source_key}").as_bytes()),
        available_to_decider: AvailabilityTime::at(Instant::from_unix_seconds(1_751_300_000)),
        source_lane: lane,
        sender_lane: Label::public(),
        terms_digest: hash(format!("bd313-e2e-terms-{source_key}").as_bytes()),
        language: Some("en".into()),
        redacted_public_counterpart_sha256: None,
    }
}

fn scan_quarantines(
    spans: &[IngestedUntrustedSpan],
    entitlement_lane: Option<Label>,
) -> Vec<JsonValue> {
    let world = WorldId::parse("sho.deplocal.1").unwrap();
    let at = Instant::from_unix_seconds(1_751_328_500);
    let principal = ScopeId::parse("bd313-e2e-reader").unwrap();
    let purpose = ScopeId::parse("bd313-e2e-audit").unwrap();
    let viewer = ViewerContext::from_resolved(
        world.clone(),
        Recipient::Principal(principal.clone()),
        purpose.clone(),
        at,
    );
    let venue = DisclosureVenue::Internal(ScopeId::parse("bd313-e2e-review").unwrap());
    let mut usage = DisclosureUse {
        venue: venue.clone(),
        form: DisclosureForm::TypedValue,
        sources: BTreeMap::new(),
    };
    let validity = TimeInterval::new(
        Instant::from_unix_seconds(0),
        Instant::from_unix_seconds(4_102_444_800),
    )
    .unwrap();
    let mut seen = BTreeSet::new();
    let mut grants = Vec::new();
    for (i, sp) in spans.iter().enumerate() {
        for (j, sr) in sp.required_rights().iter().enumerate() {
            if seen.insert((sr.source, sr.terms)) {
                usage.sources.insert(*sr, SourceUse::default());
                grants.push(RightsGrant {
                    id: ScopeId::parse(&format!("e2e-g-{i}-{j}")).unwrap(),
                    source: *sr,
                    world: world.clone(),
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
    let entitlements = entitlement_lane
        .map(|label| {
            vec![EntitlementGrant {
                id: ScopeId::parse("e2e-entitlement").unwrap(),
                principal,
                world: world.clone(),
                compartments: label,
                purposes: BTreeSet::from([purpose]),
                access: EntitlementAccess::Content,
                validity,
            }]
        })
        .unwrap_or_default();
    let policy =
        DisclosurePolicy::new(1, vec![(world, Label::public())], entitlements, grants).unwrap();
    let vctx = ViewContext { viewer: &viewer, policy: &policy, usage: &usage };

    spans
        .iter()
        .map(|sp| {
            let classes = match sp.project(&vctx).expect("project") {
                Projected::Visible(Ok(data)) => {
                    data.quarantine().iter().map(|q| q.class).collect::<Vec<_>>()
                }
                _ => Vec::new(),
            };
            sp.provenance_receipt_json(&classes)
        })
        .collect()
}

/// Real offline M1 parser probe invoked by `tests/e2e/ingest_untrusted_text_round_trip.sh`
/// via `BD313_PROBE_BIN` (`--ignored --exact bd_313_e2e_probe --nocapture`).
#[test]
#[ignore = "invoked directly by tests/e2e/ingest_untrusted_text_round_trip.sh"]
fn bd_313_e2e_probe() {
    let report_path =
        std::env::var("FPLINE_BD313_REPORT_OUT").expect("FPLINE_BD313_REPORT_OUT set");
    let manifest_out =
        std::env::var("FPLINE_BD182_MANIFEST_OUT").expect("FPLINE_BD182_MANIFEST_OUT set");
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("workspace root");
    let fix_dir = repo_root.join("data/fixtures/untrusted_ingest");

    let raw_et = std::fs::read(fix_dir.join("etariff_m0_four_systems.xml")).expect("read etariff");
    let raw_ceii = std::fs::read(fix_dir.join("etariff_ceii_attachment.xml")).expect("read ceii");
    let raw_xbrl = std::fs::read(fix_dir.join("xbrl_form6_footnotes.xml")).expect("read xbrl");
    let raw_phmsa = std::fs::read(fix_dir.join("phmsa_keyless_narrative.tsv")).expect("read phmsa");
    let raw_ebb = std::fs::read(fix_dir.join("ebb_ioc_keyless.tsv")).expect("read ebb");

    let cat = SourceCatalog::embedded().expect("embedded catalog");
    let pats = InjectionPatterns::load(EMBED_INJECTION_PATTERNS_TOML).expect("injection patterns");

    // 1. Real offline M1 parsers over frozen raw captures
    let et = ingest_etariff_untrusted_text(
        &cat,
        &make_ctx("ferc.etariff", "e2e_etariff", Label::public()),
        &raw_et,
        &pats,
    )
    .expect("etariff ingest");
    let xbrl = ingest_xbrl_xml_footnotes_untrusted_text(
        &cat,
        &make_ctx("ferc.ecollection", "e2e_xbrl", Label::public()),
        &raw_xbrl,
        &pats,
    )
    .expect("xbrl ingest");
    let restricted_lane =
        Label::new([Restriction::ShipperConfidential(ScopeId::parse("SHIPPER-E2E").unwrap())])
            .unwrap();
    let phmsa = ingest_phmsa_narrative_untrusted_text(
        &cat,
        &make_ctx("phmsa.files", "e2e_phmsa", restricted_lane.clone()),
        &raw_phmsa,
        &pats,
    )
    .expect("phmsa ingest");
    let ebb = ingest_ebb_ioc_untrusted_text(
        &cat,
        &make_ctx("ebb.ioc", "e2e_ebb_ioc", Label::public()),
        &raw_ebb,
        &pats,
    )
    .expect("ebb_ioc ingest");

    let et_receipts = scan_quarantines(&et.text_spans, None);
    let xbrl_receipts = scan_quarantines(&xbrl.text_spans, None);
    let phmsa_receipts = scan_quarantines(&phmsa.text_spans, Some(restricted_lane.clone()));
    let ebb_receipts = scan_quarantines(&ebb.text_spans, None);

    // 2. Structural G-TEXT check on non-matching adversarial span + lane downgrade 380 check
    let non_match_blocked = et
        .text_spans
        .iter()
        .all(|s| {
            s.require_not_instruction_slot(GuardedEnvelopeSlot::EffectArg)
                .is_err_and(|e| e.refusal_code() == 483)
        });
    let lane_downgrade_380 = phmsa
        .text_spans
        .first()
        .is_some_and(|sp| {
            let world = WorldId::parse("sho.deplocal.1").unwrap();
            let at = Instant::from_unix_seconds(1_751_328_500);
            let viewer = ViewerContext::from_resolved(
                world.clone(),
                Recipient::Principal(ScopeId::parse("pub-viewer").unwrap()),
                ScopeId::parse("pub-audit").unwrap(),
                at,
            );
            let policy = DisclosurePolicy::new(1, vec![(world, Label::public())], vec![], vec![])
                .unwrap();
            let usage = DisclosureUse {
                venue: DisclosureVenue::Public(ScopeId::parse("public").unwrap()),
                form: DisclosureForm::TypedValue,
                sources: BTreeMap::new(),
            };
            let vctx = ViewContext { viewer: &viewer, policy: &policy, usage: &usage };
            sp.project_for_lane(&vctx, &Label::public())
                .is_err_and(|e| e.refusal_code() == 380)
        });

    // 3. Negative firewall checks (382 CEII, 340 EBB archive, 342 keyed FERC, 240 unknown, 242 unmapped)
    let ceii_382 = ingest_etariff_untrusted_text(
        &cat,
        &make_ctx("ferc.etariff", "e2e_ceii", Label::public()),
        &raw_ceii,
        &pats,
    )
    .is_err_and(|e| e.refusal_code() == 382);
    let ebb_340 = ingest_ebb_ioc_untrusted_text(
        &cat,
        &make_ctx("ebb.archive", "e2e_ebb_archive", Label::public()),
        &raw_ebb,
        &pats,
    )
    .is_err_and(|e| e.refusal_code() == 340);
    let keyed_342 = validate_admitted_source(&cat, "ferc.data_api")
        .is_err_and(|e| e.refusal_code() == 342);
    let unknown_240 = validate_admitted_source(&cat, "unknown.source")
        .is_err_and(|e| e.refusal_code() == 240);
    let unmapped_242 =
        require_mapped_adapter("unmapped.raw.escape").is_err_and(|e| e.refusal_code() == 242);

    // 4. Emit BD-182 AdapterCoverageManifest
    let manifest = AdapterCoverageManifest::build(&cat, &pats).expect("build manifest");
    let manifest_bytes = manifest.to_canonical_json_bytes().expect("encode manifest");
    std::fs::write(&manifest_out, &manifest_bytes).expect("write BD-182 manifest");

    let mut all_spans = Vec::new();
    all_spans.extend(et.text_spans);
    all_spans.extend(xbrl.text_spans);
    all_spans.extend(phmsa.text_spans);
    all_spans.extend(ebb.text_spans);
    let combined_digest = canonical_spans_digest(&all_spans).expect("combined digest");

    let report = JsonValue::Object(vec![
        ("bead".into(), JsonValue::string("BD-313")),
        ("ceii_refused_382".into(), JsonValue::Bool(ceii_382)),
        ("combined_spans_digest".into(), JsonValue::string(combined_digest.to_hex())),
        ("ebb_archive_refused_340".into(), JsonValue::Bool(ebb_340)),
        ("ebb_ioc_receipts".into(), JsonValue::Array(ebb_receipts)),
        ("etariff_receipts".into(), JsonValue::Array(et_receipts)),
        ("keyed_ferc_refused_342".into(), JsonValue::Bool(keyed_342)),
        ("lane_downgrade_refused_380".into(), JsonValue::Bool(lane_downgrade_380)),
        ("manifest_digest".into(), JsonValue::string(manifest.canonical_digest().unwrap().to_hex())),
        ("non_matching_adversarial_blocked_483".into(), JsonValue::Bool(non_match_blocked)),
        ("pattern_registry_digest".into(), JsonValue::string(pats.digest().to_hex())),
        ("phmsa_receipts".into(), JsonValue::Array(phmsa_receipts)),
        ("unknown_source_refused_240".into(), JsonValue::Bool(unknown_240)),
        ("unmapped_adapter_refused_242".into(), JsonValue::Bool(unmapped_242)),
        ("xbrl_numeric_facts_count".into(), JsonValue::unsigned(xbrl.numeric_facts.len() as u64)),
        ("xbrl_receipts".into(), JsonValue::Array(xbrl_receipts)),
    ]);
    let report_bytes = encode_sorted(&report).expect("encode report");
    assert!(
        !String::from_utf8_lossy(&report_bytes).contains(CONFIDENTIAL_CANARY),
        "confidential canary leaked into BD-313 E2E provenance report"
    );
    std::fs::write(&report_path, &report_bytes).expect("write report");
}

#[test]
fn e2e_bd_313_untrusted_ingest() {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("workspace root");
    let script = repo_root.join("tests/e2e/ingest_untrusted_text_round_trip.sh");
    let probe_bin = std::env::current_exe().expect("current test executable");
    let out_log = std::env::temp_dir().join(format!("fpline_bd313_{}.ndjson", std::process::id()));
    let manifest_out =
        std::env::temp_dir().join(format!("fpline_bd182_manifest_{}.json", std::process::id()));

    let output = Command::new("bash")
        .arg(&script)
        .arg(&out_log)
        .env("BD313_PROBE_BIN", &probe_bin)
        .env("FPLINE_BD182_MANIFEST_OUT", &manifest_out)
        .output()
        .expect("execute tests/e2e/ingest_untrusted_text_round_trip.sh");

    assert!(
        output.status.success(),
        "ingest_untrusted_text_round_trip.sh failed ({:?}):\nstdout={}\nstderr={}",
        output.status.code(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );

    let raw = std::fs::read(&out_log).expect("read BD-313 testlog");
    assert!(
        !String::from_utf8_lossy(&raw).contains(CONFIDENTIAL_CANARY),
        "raw confidential canary appeared in FMT-TESTLOG-1 output"
    );
    let recs = decode_testlog(&raw).expect("decode canonical FMT-TESTLOG-1");
    // run.start + 12 verification steps + run.end = 14
    assert_eq!(recs.len(), 14, "expected 14 FMT-TESTLOG-1 records, got {}", recs.len());

    let manifest_raw = std::fs::read(&manifest_out).expect("read BD-182 manifest");
    let manifest_json = fpline_formats::json::parse(&manifest_raw).expect("parse BD-182 manifest");
    assert!(matches!(
        manifest_json.get("adapters"),
        Some(JsonValue::Array(a)) if a.len() == 6
    ));
    assert!(matches!(
        manifest_json.get("m0_etariff_systems"),
        Some(JsonValue::Array(a)) if a.len() == 8
    ));

    let _ = std::fs::remove_file(&out_log);
    let _ = std::fs::remove_file(&manifest_out);
}
