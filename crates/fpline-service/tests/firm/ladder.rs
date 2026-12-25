//! BD-141. The two origin servers are synthetic. The archived, aggregate
//! KA-CAP-02 observation has an independent provenance and CAS receipt.
use super::witness::{self, Suite, ValidationContext, text, value};
use super::*;
use fpline_service::firm::ParentSelection;

const FILES: &[witness::Source] = witness::inputs! {
    "harness" => "tests/e2e/firm_pilot.py", include_bytes!("../../../../tests/e2e/firm_pilot.py");
    "right_schema" => "crates/fpline-cli/catalog/firm-right-show.schema.json", include_bytes!("../../../../crates/fpline-cli/catalog/firm-right-show.schema.json");
    "driver" => "tests/e2e/bd-141-firm-ladder.py", include_bytes!("../../../../tests/e2e/bd-141-firm-ladder.py");
    "script" => "tests/e2e/bd-141-firm-ladder.sh", include_bytes!("../../../../tests/e2e/bd-141-firm-ladder.sh");
    "test" => "crates/fpline-service/tests/e2e_bd_141.rs", include_bytes!("../../../../crates/fpline-service/tests/e2e_bd_141.rs");
    "evidence" => "crates/fpline-service/tests/firm/ladder.rs", include_bytes!("../../../../crates/fpline-service/tests/firm/ladder.rs");
    "ladder_schema" => "crates/fpline-cli/catalog/firm-ladder-show.schema.json", include_bytes!("../../../../crates/fpline-cli/catalog/firm-ladder-show.schema.json");
    "ka" => "fixtures/wp15/ka_cap_02_2025q2.csv", include_bytes!("../../../../fixtures/wp15/ka_cap_02_2025q2.csv");
    "history" => "fixtures/wp15/ka_cap_02_2025q2.ndjson", include_bytes!("../../../../fixtures/wp15/ka_cap_02_2025q2.ndjson");
    "oracle" => "tests/e2e/bd141_nbpl.py", include_bytes!("../../../../tests/e2e/bd141_nbpl.py");
    "doc_s01" => "fixtures/wp15/ladder_s01_design.csv", include_bytes!("../../../../fixtures/wp15/ladder_s01_design.csv");
    "doc_s02" => "fixtures/wp15/ladder_s02_design.csv", include_bytes!("../../../../fixtures/wp15/ladder_s02_design.csv");
};
const SLOTS: &[&str] = &["s01", "s02"];
const FAULTS: &[witness::Fault] = &[
    ("key", "keyless", 342),
    ("archive", "route", 340),
    ("filer", "filer_scope", 242),
    ("expiry", "expiry", 151),
    ("vintage", "vintage", 221),
    ("substitution", "receipt", 614),
    ("wrong_document", "document", 614),
    ("unknown", "terms", 340),
    ("missing", "coverage", 201),
    ("quarter", "period", 201),
    ("future", "anchor", 208),
    ("narrow", "value_only", 344),
    ("revoked", "disclosure", 344),
    ("revoked_future", "cut_disclosure", 344),
];

fn cases(slot: &str) -> Vec<witness::Fault> {
    FAULTS
        .iter()
        .copied()
        .filter(|(name, _, _)| !matches!(*name, "expiry" | "vintage") || slot == "s01")
        .collect()
}
fn steps(slot: &str) -> Vec<String> {
    let mut names = [
        "ladder", "right0", "right1", "right2", "repeat", "original", "withheld",
    ]
    .map(|step| format!("exec.{slot}.{step}"))
    .to_vec();
    if slot == "s01" {
        names.push(format!("fault.{slot}_vintage"));
        names.push(format!("exec.{slot}.latest"));
        names.extend((0..3).map(|i| format!("exec.{slot}.revised_right{i}")));
    }
    names.extend(
        [
            "unknown",
            "missing",
            "quarter",
            "future",
            "narrow",
            "revoked",
            "revoked_future",
        ]
        .map(|step| format!("fault.{slot}_{step}")),
    );
    names
}

fn disclosure(slot: &str) -> (&'static [u8], ParentSelection) {
    let key = format!("doc_{slot}");
    let doc = FILES.iter().find(|(k, _, _)| *k == key).unwrap().2;
    let s = std::str::from_utf8(doc).unwrap();
    let line = s.lines().nth(1).unwrap();
    let cols: [&str; 5] = line.split(',').collect::<Vec<_>>().try_into().unwrap();
    let token = cols[4].split_whitespace().nth_back(1).unwrap();
    let start = s.find(token).unwrap();
    let statement = s.find(line).unwrap();
    let entities = cols[3]
        .split_whitespace()
        .filter(|v| v.starts_with('C'))
        .map(id)
        .collect();
    let review = ParentSelection {
        document: proof::sha(doc),
        filing: id(cols[0]),
        entities,
        system: cols[3]
            .starts_with("SYS-")
            .then(|| id(cols[3].split_whitespace().next().unwrap())),
        period_end: cols[1].parse().unwrap(),
        measured_at: cols[2].parse().unwrap(),
        mdq_weighted: cols[4].contains("MDQ-weighted"),
        statement: statement..statement + line.len(),
        years: start..start + token.len(),
        explanation: None,
    };
    (doc, review)
}

fn check_moments(known: &V) {
    for (key, number) in [
        ("contracts", 176_u64),
        ("path_mdq", 4_851_750),
        ("weighted_days", 7_852_056_630),
        ("negotiated_mdq", 470_189),
        ("affiliate_mdq", 733_121),
        ("warcl_hundredths", 443),
        ("affiliate_pct", 15),
        ("negotiated_pct", 10),
    ] {
        assert_eq!(text(value(known, key), "t"), "int");
        assert_eq!(text(value(known, key), "v"), number.to_string());
    }
}

/// Restore the actual aggregate-only historical run. A central worker does
/// not receive the original customer rows, or claim to have retrieved them.
#[test]
fn historical_same_export_log_has_its_own_cas_receipt() -> Check {
    use fpline_coupon::testlog::{append_validated_log, validate_log_bytes};
    let source = |k: &str| FILES.iter().find(|(name, _, _)| *name == k).unwrap().2;
    let bytes = source("history");
    let archive = "blake3:d1974cb73bac00b739336e06d0eb69051558d12324e5750ba7e6ef85ed02370a";
    let sha = "sha256:3f289c800b8b518d341bcfe316fdb87d6f71c08e406d36790405cb0e5c464f97";
    let ka = format!("blake3:{}", hash(source("ka")));
    let inputs = BTreeMap::from([
        (
            "driver".to_owned(),
            format!("blake3:{}", hash(source("oracle"))),
        ),
        ("archive".to_owned(), archive.to_owned()),
        ("archive_sha256".to_owned(), sha.to_owned()),
        (
            "fixtures".to_owned(),
            format!("blake3:{}", hash(format!("{ka}\n{archive}").as_bytes())),
        ),
        ("ka".to_owned(), ka),
    ]);
    let mut ctx = ValidationContext {
        expected_inputs: inputs,
        canaries: ["/Users/", "/Volumes/", "C000626", "D_Contract_Number"]
            .map(str::to_owned)
            .into_iter()
            .collect(),
        ..ValidationContext::default()
    };
    let records = fpline_formats::testlog::decode(bytes)?;
    assert_eq!(fpline_formats::testlog::encode(&records)?, bytes);
    assert_eq!(records.len(), 4);
    for (record, step) in
        records
            .iter()
            .zip(["run.start", "ka.same_export", "ka.by_expiry", "run.end"])
    {
        let row = record.as_value();
        assert_eq!(text(row, "step"), step);
        assert_eq!(text(row, "bead"), "BD-141");
        assert_eq!(text(row, "verdict"), "PASS");
        if step.starts_with("ka.") {
            assert_eq!(text(row, "gate"), "KA-CAP-02");
            assert_eq!(text(row, "cmp"), "eq");
            assert_eq!(text(value(row, "inputs"), "archive"), archive);
            assert_eq!(text(value(row, "inputs"), "archive_sha256"), sha);
            assert_eq!(value(row, "tolerance_id"), &V::Null);
            let observed = value(value(row, "observed"), "v");
            if step == "ka.same_export" {
                check_moments(observed);
            } else {
                assert!(matches!(observed, V::Array(years) if years.len() == 17));
            }
        }
    }
    let root = fresh().join("ka-cap-02.cas");
    let mut cas = CasStore::open(&root)?;
    let receipt = append_validated_log(bytes, &mut cas, &ctx)?;
    assert_eq!(
        receipt.trace_digest,
        "blake3:cbba8bfd2badd75e143ed1653709e633d54b84899ff6d8704b341b43a31097b4"
    );
    assert_eq!(receipt.restore_verified(&cas, &ctx)?, bytes);
    drop(cas);
    CasStore::inspect_existing(&root, |store| -> Check {
        assert_eq!(receipt.restore_verified(store, &ctx)?, bytes);
        Ok(())
    })??;
    println!(
        "KA-CAP-02 archived observation log={} trace={} store={}",
        receipt.log_digest,
        receipt.trace_digest,
        root.display()
    );
    ctx.expected_inputs
        .insert("archive".into(), format!("blake3:{}", hash(source("ka"))));
    let invalid = validate_log_bytes(bytes, &mut ctx);
    assert_eq!(invalid.exit_code(), 8);
    assert!(
        invalid
            .failures
            .iter()
            .any(|f| f.rule.log_invalid_reason() == "log_invalid:V-18")
    );
    let mut cas = CasStore::open(&root)?;
    assert!(receipt.restore_verified(&cas, &ctx).is_err());
    assert!(append_validated_log(bytes, &mut cas, &ctx).is_err());
    Ok(())
}

fn check(bytes: &[u8], traces: &[(&str, &Trace)], ctx: &ValidationContext<'_>) -> Check {
    let records = fpline_formats::testlog::decode(bytes)?;
    assert_eq!(fpline_formats::testlog::encode(&records)?, bytes);
    let mut index = BTreeMap::new();
    for line in std::str::from_utf8(bytes)?.lines() {
        let record = json(line.as_bytes())?;
        assert_eq!(text(&record, "bead"), "BD-141");
        assert_eq!(text(&record, "verdict"), "PASS");
        let step = text(&record, "step").to_owned();
        if !matches!(step.as_str(), "run.start" | "run.end") {
            assert_eq!(text(value(&record, "seed"), "kind"), "lab");
            assert_eq!(text(value(&record, "seed"), "value"), "141");
            assert_eq!(text(&record, "cmp"), "eq");
            assert_eq!(value(&record, "tolerance_id"), &V::Null);
            assert_eq!(text(value(&record, "expected"), "src"), "spec:BD-141");
            if step == "ka.projection_only" {
                assert_eq!(text(&record, "gate"), "KA-CAP-02");
                assert_eq!(
                    text(value(&record, "inputs"), "ka"),
                    ctx.expected_inputs["ka"]
                );
            } else {
                assert_eq!(text(&record, "gate"), "GATE-CAP-01");
                assert_eq!(text(&record, "stage"), "GATE-CAP-01/M4/posted-index");
            }
        }
        assert!(index.insert(step, record).is_none());
    }
    let mut expected = ["run.start", "exec.help", "ka.projection_only", "run.end"]
        .map(str::to_owned)
        .to_vec();
    assert_eq!(text(value(&index["exec.help"], "exec"), "bin"), "fplined");
    check_moments(value(value(&index["ka.projection_only"], "observed"), "v"));
    assert_eq!(traces.len(), 2);
    for &(slot, trace) in traces {
        let mut required = BTreeMap::new();
        for (name, result, _) in &trace.steps {
            let step = if cases(slot).iter().any(|(id, _, _)| id == name) {
                format!("fault.{slot}_{name}")
            } else {
                format!("ingest.{slot}.{name}")
            };
            assert!(required.insert(step, Some(*result)).is_none());
        }
        for name in steps(slot) {
            let code = cases(slot)
                .iter()
                .find(|(k, _, _)| name == format!("fault.{slot}_{k}"))
                .map_or(0, |f| u64::from(f.2));
            assert!(required.insert(name, Some(code)).is_none());
        }
        for name in ["rows", "comparison"] {
            required.insert(format!("{name}.{slot}"), None);
        }
        if slot == "s01" {
            assert!(trace.resubmission.is_some());
            required.insert("rows.s01_revised".to_owned(), None);
        } else {
            assert!(trace.resubmission.is_none());
        }
        for (step, number) in required {
            let r = &index[&step];
            let inputs = value(r, "inputs");
            assert_eq!(text(inputs, slot), ctx.expected_inputs[slot]);
            assert_eq!(
                text(inputs, "snapshot"),
                format!("blake3:{}", trace.snapshot.unwrap())
            );
            if let Some((_, snapshot)) = &trace.resubmission {
                assert_eq!(text(inputs, "resubmission"), format!("blake3:{snapshot}"));
            }
            let key = format!("doc_{slot}");
            assert_eq!(text(inputs, &key), ctx.expected_inputs[&key]);
            for (i, ff) in trace.facts.iter().enumerate() {
                assert_eq!(text(inputs, &format!("ff_{i:03}")), format!("blake3:{ff}"));
            }
            if let Some(n) = number {
                for label in ["expected", "observed"] {
                    let v = value(r, label);
                    assert_eq!(text(v, "t"), "int");
                    assert_eq!(text(v, "v"), n.to_string());
                }
            } else {
                assert!(
                    Digest::parse_hex(
                        text(inputs, "ladder_digest")
                            .strip_prefix("blake3:")
                            .unwrap()
                    )
                    .is_ok()
                );
                assert!(
                    Digest::parse_hex(
                        text(inputs, "comparison_digest")
                            .strip_prefix("blake3:")
                            .unwrap()
                    )
                    .is_ok()
                );
                let report = value(value(r, "observed"), "v");
                if step.starts_with("rows.") {
                    assert_eq!(text(value(report, "path_rows"), "v"), "2");
                    assert_eq!(
                        text(value(report, "path_mdq"), "v"),
                        if slot == "s01" { "2501" } else { "1800" }
                    );
                } else {
                    let aligned = slot == "s02";
                    assert_eq!(
                        text(value(report, "status"), "v"),
                        if aligned { "compared" } else { "undecidable" }
                    );
                    assert_eq!(
                        text(value(report, "denominator"), "v"),
                        if aligned { "1" } else { "0" }
                    );
                    assert_eq!(text(value(report, "class"), "v"), "record");
                }
            }
            if let Some(class) = step.strip_prefix("fault.") {
                let (_, control, code) = cases(slot)
                    .into_iter()
                    .find(|(name, _, _)| class == format!("{slot}_{name}"))
                    .unwrap();
                assert_eq!(text(r, "decision"), "caught");
                assert_eq!(text(value(r, "fault"), "class"), class);
                assert_eq!(text(value(r, "fault"), "control"), control);
                assert_eq!(
                    text(value(r, "refusal"), "code"),
                    format!("FPLINE-REF-{code}")
                );
            } else {
                assert_eq!(text(r, "decision"), "accepted");
                assert_eq!(value(r, "fault"), &V::Null);
                assert_eq!(value(r, "refusal"), &V::Null);
            }
            if ctx.require_exec_steps.contains(&step) {
                let exec = value(r, "exec");
                assert_eq!(text(exec, "bin"), "fpline");
                let code = number.unwrap();
                assert_eq!(
                    text(exec, "envelope_event"),
                    if code == 0 { "result" } else { "refusal" }
                );
                assert_eq!(
                    value(exec, "exit"),
                    &V::unsigned(match code {
                        0 => 0,
                        1..=299 => 3,
                        _ => 7,
                    })
                );
            } else {
                assert_eq!(value(r, "exec"), &V::Null);
            }
            expected.push(step);
        }
    }
    expected.sort();
    assert_eq!(index.into_keys().collect::<Vec<_>>(), expected);
    Ok(())
}

#[test]
fn two_reopened_posted_indexes_and_independent_disclosures() -> Check {
    let suite = Suite {
        number: "141",
        script: "tests/e2e/bd-141-firm-ladder.sh",
        files: FILES,
        fixtures: &["s01", "s02", "p313", "tariff", "ka", "doc_s01", "doc_s02"],
        slots: SLOTS,
        faults: cases,
        cli_steps: steps,
        canaries: &[
            "C000516",
            "C000060",
            "C900001",
            "C900002",
            "west.invalid",
            "north.invalid",
            "Basin, One",
            "Example One",
            "Synthetic tariff",
            "Fixture Operator",
            "parent.invalid",
            "DESIGN-Q4-",
        ],
    };
    suite.run(
        |_, work| {
            let hosts = [
                Host::new(West, &private(work, "s01"), Some(disclosure("s01"))),
                Host::new(North, &private(work, "s02"), Some(disclosure("s02"))),
            ];
            Ok((hosts, vec![]))
        },
        check,
        |store, roots| {
            for slot in SLOTS {
                let (bytes, review) = disclosure(slot);
                let retained = store.get_verified(roots[format!("doc_{slot}").as_str()])?.1;
                assert_eq!(retained, bytes);
                assert_eq!(proof::sha(&retained), review.document);
            }
            Ok(())
        },
    )
}
