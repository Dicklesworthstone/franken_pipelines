//! BD-1008. The compiled reader sees the source and bill, never the answers.
#![forbid(unsafe_code)]
use fpline_core::hash::hash;
use fpline_formats::{
    json::{Value as V, encode_sorted, parse},
    testlog,
};
use fpline_money::Rational as Q;
use fpline_tariff::capture::{
    Error,
    compressor::{BreakEven, Clause, GasDay, OwnerPreference, Terms, compare},
};
use fpline_time::CivilDate;
use fpline_units::rational::{format_rational, parse_rational_str};
use std::{fs, io::Read, path::Path, process::Command};

type Refusal = (&'static str, Error);
const INVALID: Refusal = ("source", Error::Incompatible);

fn field<'a>(v: &'a V, k: &str) -> Result<&'a V, Refusal> {
    v.get(k).ok_or(INVALID)
}
fn word<'a>(v: &'a V, k: &str) -> Result<&'a str, Refusal> {
    field(v, k)?.as_str().ok_or(INVALID)
}
fn q(v: &V, k: &str) -> Result<Q, Refusal> {
    let s = word(v, k)?;
    let value = parse_rational_str(s).map_err(|_| INVALID)?;
    if format_rational(value) != s {
        return Err(INVALID);
    }
    Ok(value)
}
fn date(v: &V, k: &str) -> Result<CivilDate, Refusal> {
    word(v, k)?.parse().map_err(|_| INVALID)
}
fn arm<'a>(source: &'a V, name: &str, day: CivilDate) -> Result<GasDay<'a>, Refusal> {
    let v = field(field(source, "arms")?, name)?;
    if v.get("synthetic") != Some(&V::Bool(true)) {
        return Err(INVALID);
    }
    let d = GasDay {
        day,
        service: word(v, "service")?,
        quality: word(v, "quality")?,
        receipts: q(v, "receipts")?,
        delivered: q(v, "delivered")?,
        fuel: q(v, "fuel")?,
        other_loss: q(v, "other_loss")?,
        opening: q(v, "opening")?,
        closing: q(v, "closing")?,
    };
    if d.residual() != Ok(Q::ZERO) {
        return Err(("residual", Error::Incompatible));
    }
    Ok(d)
}

fn read_case(src: &V) -> Result<V, Refusal> {
    let row = field(src, "case")?;
    let scope = field(src, "scope")?;
    if word(src, "schema")? != "fpline.synthetic.compressor/1"
        || row.get("expected").is_some()
        || [row, scope]
            .iter()
            .any(|v| v.get("synthetic") != Some(&V::Bool(true)))
    {
        return Err(INVALID);
    }
    let day = date(scope, "day")?;
    let effective = date(row, "effective")?;
    let end_exclusive = date(scope, "end_exclusive")?;
    if effective != day || day.checked_add_days(1).ok() != Some(end_exclusive) {
        return Err(("effective", Error::Incompatible));
    }
    let base = arm(src, "baseline", day)?;
    let action = arm(src, word(row, "arm")?, day)?;
    let clause = match field(row, "rule")? {
        V::Null => None,
        V::String(s) if s == "contract_fixed" => Some(Clause::Fixed {
            owner_share: q(row, "parameter")?,
        }),
        V::String(s) if s == "fixed_retention" => Some(Clause::Retention {
            fraction: q(row, "parameter")?,
        }),
        V::String(s) if s == "tracker_with_true_up" => Some(Clause::Tracker {
            provisional: q(row, "parameter")?,
        }),
        _ => return Err(INVALID),
    };
    let approved_cents_per_dth = match field(row, "approved_cents_per_dth")? {
        V::Null => None,
        _ => Some(q(row, "approved_cents_per_dth")?),
    };
    let terms = Terms {
        effective,
        end_exclusive,
        clause,
        approved_cents_per_dth,
        owner_cost_cents: q(scope, "owner_cost_cents")?,
    };
    let out = compare(base, action, terms).map_err(|e| match e {
        Error::MissingCapture => ("clause", e),
        Error::UnauthorizedFormula => ("price", e),
        _ => ("comparison", e),
    })?;
    if q(row, "billed_recovery_delta_dth")? != out.recovery_delta_dth {
        return Err(("recovery", Error::Edit));
    }
    let credits = if out.credit_dth == Q::ZERO {
        vec![]
    } else {
        vec![V::string(format_rational(out.credit_dth))]
    };
    if field(row, "credits_dth")? != &V::Array(credits) {
        return Err(("credit", Error::Edit));
    }
    let preferred = match out.owner_preference() {
        OwnerPreference::Intervention => "intervention",
        OwnerPreference::Baseline => "baseline",
        OwnerPreference::Tie => "tie",
    };
    let threshold = |point: Result<BreakEven, Error>| -> Result<String, Refusal> {
        Ok(match point.map_err(|e| ("comparison", e))? {
            BreakEven::At(q) => format_rational(q),
            BreakEven::EveryValue => "all".into(),
            BreakEven::Unreachable => "unreachable".into(),
        })
    };
    Ok(V::Object(
        [
            ("saved_dth", format_rational(out.saved_dth)),
            (
                "recovery_delta_dth",
                format_rational(out.recovery_delta_dth),
            ),
            ("tracker_due_dth", format_rational(out.tracker_due_dth)),
            ("credit_dth", format_rational(out.credit_dth)),
            ("owner_dth", format_rational(out.owner_dth)),
            ("shipper_dth", format_rational(out.shipper_dth)),
            (
                "exact_owner_net_cents",
                format_rational(out.exact_owner_net_cents),
            ),
            (
                "exact_shipper_value_cents",
                format_rational(out.exact_shipper_value_cents),
            ),
            ("owner_net_cents", out.owner_net_cents.to_string()),
            ("shipper_value_cents", out.shipper_value_cents.to_string()),
            ("preferred", preferred.to_owned()),
            ("break_even_price", threshold(out.break_even_price())?),
            (
                "break_even_fixed_share",
                threshold(out.break_even_fixed_share())?,
            ),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_owned(), V::string(v)))
        .collect(),
    ))
}

#[test]
#[ignore = "invoked once per case by tests/e2e/bd_1008.sh"]
fn read_compressor_case() {
    let mut bytes = Vec::new();
    std::io::stdin()
        .take(65537)
        .read_to_end(&mut bytes)
        .unwrap();
    assert!(bytes.len() <= 65536);
    let src = parse(&bytes).unwrap();
    let answer = read_case(&src).unwrap_or_else(|(field, err)| {
        V::Object(vec![
            ("refused".into(), V::string(field)),
            (
                "code".into(),
                V::string(format!("FPLINE-REF-{:03}", err.refusal())),
            ),
        ])
    });
    println!(
        "BD1008_JSON:{}",
        String::from_utf8(encode_sorted(&answer).unwrap()).unwrap()
    );
}

#[test]
fn reader_rejects_parent_path_and_digest_substitution() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let probe = std::env::current_exe().unwrap();
    let digest = hash(&fs::read(&probe).unwrap()).to_hex();
    for (path, pin, reason) in [
        (
            Path::new("/usr/bin/false"),
            format!("blake3:{digest}"),
            "expected the Cargo integration test binary",
        ),
        (
            probe.as_path(),
            format!("blake3:{}", hash(b"wrong reader").to_hex()),
            "unexpected reader executable",
        ),
    ] {
        let run = Command::new("bash")
            .current_dir(&root)
            .arg("tests/e2e/bd_1008.sh")
            .env("BD1008_PROBE", path)
            .env("BD1008_PROBE_DIGEST", pin)
            .env_remove("FPLINE_TESTLOG_OUT")
            .output()
            .unwrap();
        let stderr = String::from_utf8_lossy(&run.stderr);
        assert!(!run.status.success() && run.stdout.is_empty());
        assert!(stderr.trim_end().ends_with(reason), "{stderr}");
    }
}

#[test]
fn gas_day_compressor_contracts() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let probe = std::env::current_exe().unwrap();
    let digest = hash(&fs::read(&probe).unwrap()).to_hex();
    let run = Command::new("bash")
        .current_dir(&root)
        .arg("tests/e2e/bd_1008.sh")
        .env("BD1008_PROBE", probe)
        .env("BD1008_PROBE_DIGEST", format!("blake3:{digest}"))
        .output()
        .unwrap();
    assert!(
        run.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&run.stderr),
        String::from_utf8_lossy(&run.stdout)
    );
    let report = parse(&run.stdout).unwrap();
    let word = |k: &str| report.get(k).and_then(V::as_str).unwrap();
    assert_eq!(word("verdict"), "PASS");
    let bytes = fs::read(root.join(word("log_path"))).unwrap();
    assert_eq!(
        word("log_digest"),
        format!("blake3:{}", hash(&bytes).to_hex())
    );
    let rows = testlog::decode(&bytes).unwrap();
    let mut trace = vec![];
    let mut steps = vec![];
    let mut refused = vec![];
    for row in &rows {
        trace.extend(row.encode_trace_line().unwrap());
        assert_eq!(row.get("verdict").and_then(V::as_str), Some("PASS"));
        if matches!(row.get("exec"), Some(V::Object(_))) {
            let step = row.get("step").and_then(V::as_str).unwrap();
            steps.push(step);
            if matches!(row.get("refusal"), Some(V::Object(_))) {
                refused.push(step);
            }
        }
    }
    assert_eq!(
        word("trace_digest"),
        format!("blake3:{}", hash(&trace).to_hex())
    );
    assert_eq!(
        steps,
        [
            "fixed",
            "tracker",
            "retention",
            "share_tie",
            "share_low",
            "share_high",
            "price_low",
            "price_tie",
            "price_high",
            "no_saving",
            "negative",
            "missing_clause",
            "unauthorized",
            "tracker_worse",
            "tracker_baseline",
            "retention_worse",
            "retention_baseline",
            "shared_price_below",
            "shared_price_above",
            "full_price_below",
            "full_price_above",
            "capture_below",
            "capture_above",
            "sign",
            "duplicate",
            "shift",
            "imbalance",
            "inventory",
            "quality",
            "scope",
            "misclassified",
            "reversed_debit",
            "double_debit",
            "zero_credit"
        ]
    );
    // Only the two missing authorities and the deliberate edits refuse.
    assert_eq!(refused, [&steps[11..13], &steps[23..]].concat());
    assert_eq!(rows.len(), steps.len() + 2);
}
