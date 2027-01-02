//! BD-411 replays recorded Canada Energy Regulator rows through the real CSV reader, heat check and as-of history.
//! The bytes, their addresses and their times are real and pinned in `fixtures/oracles/cer-energy`. The authority,
//! rights and revision order around them are made up here. `tests/e2e/bd_411.py` reads the same bytes with Python's
//! own CSV module and decides every expectation; this file only runs the product and reports what it answered.
#![cfg(feature = "testlog")]
#![forbid(unsafe_code)]

#[path = "../../fpline-harvest/tests/cer_common/mod.rs"]
mod cer_common;

use cer_common::{Disclosure, at, capture, cut, schema, sha};
use fpline_claim::{Label, Projected, SourceSha256};
use fpline_core::{
    Digest,
    hash::{Hasher, hash, sha256_bytes},
};
use fpline_coupon::mutation::{
    ControlId, LibraryRegistry, MutationClassEntry, MutationKind, MutationLibrary,
    RegisteredLibrary, RequiredInputKind,
};
use fpline_coupon::testlog::{ValidationContext, append_validated_log};
use fpline_envelope::{JsonValue as V, json};
use fpline_formats::testlog::decode;
use fpline_harvest::cer::*;
use fpline_object::CasStore;
use fpline_registry::Registry;
use fpline_time::{AvailabilityTime, CivilDate, Instant, SupportedTime};
use fpline_units::{Rational, rational::parse_exact_decimal_rational};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;

type Check<T = ()> = Result<T, Box<dyn std::error::Error>>;

const SCRIPT: &str = "tests/e2e/bd411_cer_energy_replay.sh";
const TOLERANCE: &str = "TOL-DATA-02-ENERGY";
/// Seeded faults, with the check that must catch each one.
const SEEDED: [(&str, &str); 8] = [
    ("omitted_row", "day_coverage"),
    ("duplicate_day", "day_coverage"),
    ("raw_byte_changed", "source_digest"),
    ("unmatched_point", "series_key"),
    ("post_cut_vintage", "availability_cut"),
    ("misdated_exception", "exact_row"),
    ("unlisted_exception", "frozen_membership"),
    ("recalculated_energy", "exact_token"),
];

fn field<'a>(value: &'a V, key: &str) -> Check<&'a V> {
    value
        .get(key)
        .ok_or_else(|| format!("missing {key}").into())
}

fn text<'a>(value: &'a V, key: &str) -> Check<&'a str> {
    field(value, key)?
        .as_str()
        .ok_or_else(|| format!("expected text for {key}").into())
}

fn list<'a>(value: &'a V, key: &str) -> Check<&'a [V]> {
    match field(value, key)? {
        V::Array(items) => Ok(items),
        _ => Err(format!("expected an array for {key}").into()),
    }
}

fn number<T: std::str::FromStr>(value: &V) -> Check<T> {
    match value {
        V::Number(n) => n.parse().map_err(|_| "an integer is out of range".into()),
        _ => Err("expected an integer".into()),
    }
}

fn key(row: &V) -> Check<CerSeriesKey> {
    Ok(CerSeriesKey {
        company: text(row, "company")?.to_owned(),
        pipeline: text(row, "pipeline")?.to_owned(),
        point: text(row, "point")?.to_owned(),
        direction: text(row, "direction")?.to_owned(),
        trade_type: text(row, "trade")?.to_owned(),
        commodity: None,
        product: None,
    })
}

/// One recorded file. It became public between the server's own stamp for it and the time it was fetched.
fn vintage(row: &V) -> Check<Result<CerGasSnapshot, CerError>> {
    let bytes = std::fs::read(text(row, "path")?)?;
    let time = |name: &str| -> Check<Instant> {
        Ok(Instant::from_unix_seconds(number(field(row, name)?)?))
    };
    let fetched = time("captured")?;
    let mut meta = capture(&bytes, number(field(row, "revision")?)?, 0);
    meta.source_sha256 = SourceSha256::parse_hex(text(row, "sha256")?)?;
    meta.publication = AvailabilityTime::Supported(SupportedTime::new(time("modified")?, fetched)?);
    meta.retrieved_at = fetched;
    meta.admission.available_to_decider = AvailabilityTime::at(fetched);
    Ok(CerGasSnapshot::parse(&bytes, schema(), meta))
}

fn fraction(value: Rational) -> String {
    format!("{}/{}", value.numerator(), value.denominator())
}

fn token(value: &Option<CerDecimal>) -> &str {
    value.as_ref().map_or("", CerDecimal::raw_token)
}

fn refused(error: &CerError) -> V {
    let code = error
        .refusal_code()
        .map_or(V::Null, |code| V::unsigned(u64::from(code)));
    V::Object(BTreeMap::from([
        ("error".to_owned(), V::string(format!("{error:?}"))),
        ("code".to_owned(), code),
    ]))
}

fn print_row(id: &str, row: &CerGasRow, class: &str, value: &str) {
    println!(
        "BD411_ROW:{id},{},{},{},{},{class},{value}",
        row.record,
        row.date,
        token(&row.volume),
        token(&row.energy)
    );
}

/// Every row of each asked series, with the heat check's finding for it.
fn heat(snapshot: &CerGasSnapshot, request: &V) -> Check<Result<V, CerError>> {
    let by_record: BTreeMap<u64, &CerGasRow> =
        snapshot.rows().iter().map(|r| (r.record, r)).collect();
    for asked in list(request, "series")? {
        let key = key(asked)?;
        let listed = list(asked, "listed")?
            .iter()
            .map(|pair| {
                let V::Array(pair) = pair else {
                    return Err("an exception must be a date and a record".into());
                };
                Ok(CerHeatException {
                    source_sha256: snapshot.capture().source_sha256,
                    key: key.clone(),
                    date: pair[0].as_str().ok_or("expected a date")?.parse()?,
                    record: number(&pair[1])?,
                    evidence: sha(b"KA-DATA-02 Monchy 2020"),
                })
            })
            .collect::<Check<Vec<_>>>()?;
        let source = sha(b"KA-DATA-02");
        let basis = match field(asked, "basis")?.as_str() {
            Some(factor) => CerHeatBasis::Fixed {
                gj_per_thousand_m3: parse_exact_decimal_rational(factor)
                    .map_err(|()| "the factor is not an exact decimal")?,
                source,
            },
            None => CerHeatBasis::Daily { source },
        };
        let check = match snapshot.check_heat(&key, basis, &listed) {
            Ok(check) => check,
            Err(error) => return Ok(Err(error)),
        };
        for (record, date, found) in &check.rows {
            let row = by_record[record];
            assert_eq!((row.date, &row.key), (*date, &key));
            let (class, value) = match found {
                CerHeatDisposition::FixedComparison {
                    reported_gj,
                    signed_delta_gj,
                    within_point_zero_one,
                    ..
                } => {
                    assert_eq!(
                        Some(*reported_gj),
                        row.energy.as_ref().map(CerDecimal::value)
                    );
                    let class = if *within_point_zero_one {
                        "within"
                    } else {
                        "outside"
                    };
                    (class, fraction(*signed_delta_gj))
                }
                CerHeatDisposition::ListedException { .. } => ("listed", String::new()),
                CerHeatDisposition::Daily {
                    implied_gj_per_thousand_m3,
                } => (
                    "daily",
                    implied_gj_per_thousand_m3.map_or_else(String::new, fraction),
                ),
                CerHeatDisposition::MissingObservation => ("blank", String::new()),
            };
            print_row(text(asked, "id")?, row, class, &value);
        }
    }
    Ok(Ok(V::Object(BTreeMap::from([
        ("rows".to_owned(), V::unsigned(snapshot.rows().len() as u64)),
        (
            "snapshot".to_owned(),
            V::string(snapshot.fingerprint().to_hex()),
        ),
    ]))))
}

/// One series as it stood at a cut.
fn as_of(snapshots: Vec<CerGasSnapshot>, request: &V) -> Check<Result<V, CerError>> {
    let asked = &list(request, "series")?[0];
    let disclosure = Disclosure::new(&snapshots);
    let cut = cut(
        number(field(request, "sequence")?)?,
        number::<i64>(field(request, "cut")?)? - at(0).unix_seconds(),
    );
    let history = CerGasHistory::new(snapshots)?;
    let seen =
        history.project_series(&key(asked)?, &cut, &Label::public(), &disclosure.context())?;
    let series = match seen {
        Projected::Visible(Ok(series)) => series,
        Projected::Visible(Err(error)) => return Ok(Err(error)),
        other => return Err(format!("no view of the series: {other:?}").into()),
    };
    for row in series.rows() {
        print_row(text(asked, "id")?, row, "", "");
    }
    Ok(Ok(V::Object(BTreeMap::from([
        (
            "source".to_owned(),
            V::string(series.capture().source_sha256.to_hex()),
        ),
        (
            "series".to_owned(),
            V::string(series.fingerprint().to_hex()),
        ),
    ]))))
}

/// Which gas days of a window are not present exactly once with both quantities.
fn coverage(snapshots: Vec<CerGasSnapshot>, request: &V) -> Check<Result<V, CerError>> {
    let asked = &list(request, "series")?[0];
    let day = |name: &str| -> Check<CivilDate> { Ok(text(request, name)?.parse()?) };
    let wanted = CerCoverageRequest {
        key: key(asked)?,
        start: day("start")?,
        end_exclusive: day("end")?,
        required: BTreeSet::from([CerCoverageQuantity::Volume, CerCoverageQuantity::Energy]),
        schema: schema().fingerprint(),
        read: match field(request, "exact")? {
            V::Null => CerCoverageRead::LatestAtCut,
            exact => CerCoverageRead::ExactAtCut {
                revision: number(field(exact, "revision")?)?,
                source_sha256: SourceSha256::parse_hex(text(exact, "sha256")?)?,
            },
        },
    };
    let disclosure = Disclosure::new(&snapshots);
    let cut = cut(
        number(field(request, "sequence")?)?,
        number::<i64>(field(request, "cut")?)? - at(0).unix_seconds(),
    );
    let history = CerGasHistory::new(snapshots)?;
    let seen = history.project_coverage(&wanted, &cut, &Label::public(), &disclosure.context())?;
    let view = match seen {
        Projected::Visible(Ok(view)) => view,
        Projected::Visible(Err(error)) => return Ok(Err(error)),
        other => return Err(format!("no view of the window: {other:?}").into()),
    };
    let gaps = view
        .days()
        .iter()
        .filter(|day| day.state != CerCoverageDayState::Complete)
        .map(|day| {
            let (state, records) = match &day.state {
                CerCoverageDayState::Duplicate { records } => {
                    ("duplicate".to_owned(), records.clone())
                }
                other => (format!("{other:?}").to_lowercase(), Vec::new()),
            };
            V::Array(vec![
                V::string(day.date.to_string()),
                V::string(state),
                V::Array(records.into_iter().map(V::unsigned).collect()),
            ])
        })
        .collect();
    Ok(Ok(V::Object(BTreeMap::from([
        (
            "complete".to_owned(),
            V::unsigned(view.complete_count() as u64),
        ),
        ("gaps".to_owned(), V::Array(gaps)),
    ]))))
}

/// Run by `bd_411.py`, which sends one request on standard input.
#[test]
#[ignore = "answers one request from tests/e2e/bd_411.py"]
fn replay_reader() -> Check {
    let mut input = Vec::new();
    std::io::stdin().read_to_end(&mut input)?;
    let request = json::parse(&input)?;
    let mut snapshots = Vec::new();
    for row in list(&request, "vintages")? {
        match vintage(row)? {
            Ok(snapshot) => snapshots.push(snapshot),
            Err(error) => {
                println!(
                    "BD411_JSON:{}",
                    String::from_utf8(json::encode(&refused(&error))?)?
                );
                return Ok(());
            }
        }
    }
    let answer = match text(&request, "mode")? {
        "heat" => heat(&snapshots[0], &request)?,
        "as_of" => as_of(snapshots, &request)?,
        "coverage" => coverage(snapshots, &request)?,
        other => return Err(format!("unknown mode {other}").into()),
    };
    let answer = answer.unwrap_or_else(|error| refused(&error));
    println!("BD411_JSON:{}", String::from_utf8(json::encode(&answer)?)?);
    Ok(())
}

fn file_digest(path: &Path) -> Check<Digest> {
    let mut file = std::fs::File::open(path)?;
    let mut hasher = Hasher::new();
    let mut buffer = [0; 65_536];
    loop {
        let n = file.read(&mut buffer)?;
        if n == 0 {
            return Ok(hasher.finalize());
        }
        hasher.update(&buffer[..n]);
    }
}

fn register_faults(
    cas: &mut CasStore,
    binary: Digest,
    registry: Digest,
    cases: Digest,
) -> Check<RegisteredLibrary> {
    let entries = SEEDED
        .iter()
        .map(|(class_id, control)| MutationClassEntry {
            class_id: (*class_id).to_owned(),
            description: format!("BD-411 {class_id}"),
            kind: MutationKind::Deterministic,
            trials: 1,
            seed_rule: "none: fixed case".into(),
            applicability: "BD-411 pinned CER files".into(),
            fixture_digest: cases,
            capture_record_id: format!("BD-411/{class_id}"),
            inputs: vec![RequiredInputKind::SurveyRawObject],
            controls: vec![ControlId::new(*control)],
            ka_check: Some(format!("fault.{class_id}")),
            expected_refusal_code: None,
            in_gate_rb04_denominator: false,
            owner_bead: "BD-411".into(),
        })
        .collect();
    let library = MutationLibrary::build("bd411-cer-energy-v1", binary, registry, entries)?;
    Ok(LibraryRegistry::new().register_in_cas(cas, library)?)
}

/// The replay must run completely and find the gate unmet, because the regulator now prints whole numbers. When that
/// changes, by a new file or by a decision about those rows, this test and `cases.json` change together.
#[test]
fn replay_agrees_with_the_pinned_rows_and_finds_ka_data_02_unmet() -> Check {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()?;
    let probe = std::env::current_exe()?.canonicalize()?;
    let binary = file_digest(&probe)?;
    let base = std::env::var_os("BIG_SCRATCH").map_or_else(std::env::temp_dir, PathBuf::from);
    let ns = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_nanos();
    let dir = base.join(format!("bd411-{}-{ns}", std::process::id()));
    std::fs::create_dir(&dir)?;
    let mut cas = CasStore::open(dir.join("evidence.cas"))?;

    let mut pinned = BTreeMap::new();
    for (label, path) in [
        ("fixtures", "fixtures/oracles/cer-energy/cases.json"),
        ("registry", "registries/gates.toml"),
        ("tolerances", "registries/tolerances.toml"),
        ("stack_lock", "franken-stack.lock"),
        ("script", SCRIPT),
        ("driver", "tests/e2e/bd_411.py"),
        ("cargo_parent", "tests/e2e/cargo_parent.py"),
    ] {
        let raw = std::fs::read(repo.join(path))?;
        cas.put_bytes(&raw)?;
        pinned.insert(label.to_owned(), hash(&raw));
    }
    let cases = json::parse(&std::fs::read(
        repo.join("fixtures/oracles/cer-energy/cases.json"),
    )?)?;
    for source in list(&cases, "sources")? {
        let file = repo
            .join("fixtures/oracles/cer-energy/sources")
            .join(text(source, "file")?);
        cas.put_bytes(&std::fs::read(file)?)?;
    }
    let registered = register_faults(&mut cas, binary, pinned["registry"], pinned["fixtures"])?;
    let mut pinned: BTreeMap<String, String> = pinned
        .into_iter()
        .map(|(label, digest)| (label, format!("blake3:{}", digest.to_hex())))
        .collect();
    pinned.insert(
        "mutation_library".into(),
        registered.library.digest_prefixed(),
    );
    pinned.insert(
        "mutation_cas".into(),
        format!("blake3:{}", registered.cas_root.to_hex()),
    );

    let tolerances = std::fs::read_to_string(repo.join("registries/tolerances.toml"))?;
    let tolerances = Registry::load("tolerances", &tolerances)?;
    let row = tolerances
        .tolerance(TOLERANCE)
        .map_err(|e| format!("{e:?}"))?;
    assert_eq!((row.value.numerator(), row.value.denominator()), (1, 100));

    let faults: BTreeSet<String> = SEEDED.iter().map(|(c, _)| format!("fault.{c}")).collect();
    let mut ran: BTreeSet<String> = faults
        .iter()
        .filter(|step| *step != "fault.recalculated_energy")
        .cloned()
        .collect();
    for source in ["foothills", "tcpl_mainline", "alliance"] {
        ran.extend([
            format!("exec.read_{source}"),
            format!("exec.reread_{source}"),
        ]);
    }
    ran.extend(
        [
            "permuted",
            "day_coverage",
            "as_of_alone",
            "as_of_before",
            "as_of_reversed",
            "as_of_after",
            "reported_energy",
        ]
        .map(|name| format!("exec.{name}")),
    );
    let bin = format!("blake3:{}", binary.to_hex());
    let ctx = ValidationContext {
        expected_inputs: pinned,
        extra_tolerance_ids: BTreeSet::from([TOLERANCE.to_owned()]),
        known_fixture_bins: BTreeSet::from(["reader".to_owned()]),
        expected_bin_digests: BTreeMap::from([("reader".into(), bin)]),
        require_exec_steps: ran.clone(),
        require_fault_steps: faults.clone(),
        fault_library: Some(&registered.library),
        ..ValidationContext::default()
    };
    let output = std::env::var_os("FPLINE_TESTLOG_OUT")
        .map_or_else(|| dir.join("replay.ndjson"), |v| repo.join(v));
    let run = Command::new("bash")
        .current_dir(&repo)
        .arg(SCRIPT)
        .env("BD411_PROBE", &probe)
        .env("BD411_LIBRARY", registered.library.to_v10_json())
        .env("BD411_LIBRARY_ROOT", registered.cas_root.to_hex())
        .env("BD411_WITNESS", dir.join("rows.csv"))
        .env("FPLINE_TESTLOG_OUT", &output)
        .output()?;
    let said = format!(
        "BD-411 ({}) {} {}",
        run.status,
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    // Exit 1 is the driver's report of a complete run with an unmet gate. A crash also exits 1, without a report.
    assert_eq!(run.status.code(), Some(1), "{said}");
    let report = json::parse(run.stdout.trim_ascii()).map_err(|e| format!("{e:?}: {said}"))?;
    assert_eq!(text(&report, "verdict")?, "FAIL");

    let bytes = std::fs::read(&output)?;
    let records = decode(&bytes)?;
    let end = records.last().ok_or("empty log")?;
    let pack = end
        .get("crash_pack")
        .and_then(|v| v.as_str())
        .ok_or("a FAIL run must cite its crash pack")?;
    let stored = cas
        .put_bytes(&std::fs::read(text(&report, "crash_pack")?)?)?
        .0;
    assert_eq!(format!("blake3:{}", stored.root.to_hex()), pack);
    let receipt = append_validated_log(&bytes, &mut cas, &ctx)?;
    assert_eq!(receipt.restore_verified(&cas, &ctx)?, bytes);

    let mut expected: BTreeSet<String> = ran.union(&faults).cloned().collect();
    expected.extend(
        [
            "sources",
            "roles",
            "exceptions_2020",
            "whole_numbers_2026",
            "tolerance",
        ]
        .map(|name| format!("oracle.{name}")),
    );
    expected.extend(
        ["emerson_i", "kingsgate", "monchy", "alliance_border"].map(|id| format!("compare.{id}")),
    );
    expected.insert("gate.ka_data_02".into());
    for record in &records {
        let value = |name: &str| record.get(name).and_then(|v| v.as_str());
        let step = value("step").ok_or("missing step")?;
        let unmet = matches!(step, "gate.ka_data_02" | "run.end");
        assert_eq!(
            (value("bead"), value("verdict")),
            (Some("BD-411"), Some(if unmet { "FAIL" } else { "PASS" })),
            "{step}: {said}"
        );
        if !matches!(step, "run.start" | "run.end") {
            assert!(expected.remove(step), "unexpected or repeated {step}");
        }
    }
    assert!(expected.is_empty(), "steps that did not run: {expected:?}");

    // The witness keeps one line per expected row, failing rows included.
    let witness = std::fs::read(dir.join("rows.csv"))?;
    assert_eq!(
        Digest::from_bytes(sha256_bytes(&witness)).to_hex(),
        text(&report, "witness_sha256")?
    );
    let kept = cas.put_bytes(&witness)?.0;
    let witness = String::from_utf8(witness)?;
    let found = |result: &str| witness.lines().filter(|l| l.ends_with(result)).count();
    assert_eq!(
        (found(",outside"), found(",listed"), witness.lines().count()),
        (365, 76, 1 + 4 * 7578)
    );
    println!(
        "BD-411 rows=blake3:{} log={}",
        kept.root.to_hex(),
        receipt.log_digest
    );
    Ok(())
}
