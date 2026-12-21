//! Run the production station reader, including legal projection and both
//! signed closes. Expected economics come only from the Python driver.
use super::*;
use fpline_books::transport::FuelDeferral;
use fpline_claim::{ClaimError, RefusalCode, RightsManifest, SourceRights, SourceSha256};
use fpline_service::decision_evidence::recovery::RecoveryComparison;
use fpline_tariff::capture::{
    Split, Unit,
    recovery::{
        Bill, Choice, Financing, Mechanism, Position, Preference, Reset, Terms as RecoveryTerms,
    },
};
use fpline_time::Instant;

// Record both synthetic closes on March 3. The service's as-recorded clock
// and the commercial horizons for this retrospective comparison are distinct.
struct CloseClock;
impl fpline_service::clock::RecordClock for CloseClock {
    fn observe(&self) -> Result<fpline_time::TimeEvidence, String> {
        fpline_time::TimeEvidence::new(
            fpline_time::TimeSource::Manual,
            Instant::from_unix_seconds(1_772_539_200),
            None,
        )
        .map_err(|e| e.to_string())
    }
}

fn instant(row: &J, key: &str) -> Result<Instant, String> {
    word(row, key)
        .parse()
        .map(Instant::from_unix_seconds)
        .map_err(|_| format!("invalid {key} instant"))
}

fn terms(record: &J) -> Result<RecoveryTerms, String> {
    let q = |key| quantity(record, key);
    let mechanism = match word(record, "class") {
        "contract_fixed" => Mechanism::ContractFixed,
        "fixed_retention" => Mechanism::FixedRetention {
            fraction: q("fraction"),
        },
        "cos_embedded" => Mechanism::CosEmbedded,
        "pass_through" => Mechanism::PassThrough,
        "tracker_with_true_up" => Mechanism::Tracker {
            opening_credit: q("opening"),
            baseline: Bill {
                recovery: q("base_bill"),
                paid_credit: q("base_paid"),
            },
            action: Bill {
                recovery: q("action_bill"),
                paid_credit: q("action_paid"),
            },
            financing: record.get("timing").map(|_| Financing {
                timing_now: q("timing"),
                interest_at_settlement: q("interest"),
                provisional_factor: q("factor"),
                settlement_factors: [q("low"), q("middle"), q("high")],
            }),
        },
        other => return Err(format!("unknown fixture rule {other}")),
    };
    Ok(RecoveryTerms {
        mechanism,
        quote: Digest::parse_hex(word(record, "quote")).map_err(|_| "invalid price pin")?,
        cents_per_dth: q("price"),
        until: instant(record, "until")?,
        reset: match word(record, "reset") {
            "reprice_to_cost" => Reset::RepriceToCost,
            "unspecified" => Reset::Unspecified,
            other => return Err(format!("unknown fixture successor {other}")),
        },
    })
}

fn amount(q: Q) -> J {
    J::string(format_rational(q))
}

fn choice(c: Choice) -> J {
    obj([
        ("low", amount(c.low_cents)),
        ("high", amount(c.high_cents)),
        (
            "preference",
            J::string(match c.preference {
                Preference::Baseline => "baseline",
                Preference::Intervention => "intervention",
                Preference::Unresolved => "unresolved",
            }),
        ),
    ])
}

fn split(s: Split) -> J {
    obj([
        (
            "unit",
            J::string(match s.unit {
                Unit::Dth => "Dth",
                Unit::UsdMinor => "USD cents",
                Unit::CadMinor => "CAD cents",
            }),
        ),
        ("owner", amount(s.owner)),
        ("shipper", amount(s.holder)),
        ("unattributed", amount(s.system)),
    ])
}

fn balance(p: Position, d: FuelDeferral) -> J {
    let posting = d.posting().map(|(dr, cr, n)| {
        vec![
            J::string(dr),
            J::string(cr),
            J::string(n.minor().to_string()),
        ]
    });
    obj([
        ("opening", amount(p.incurred.opening_credit)),
        ("eligible", amount(p.incurred.eligible_cost)),
        ("recovered", amount(p.incurred.recovery)),
        ("paid", amount(p.incurred.separately_settled)),
        ("due", amount(p.credit_before_sweep)),
        ("returned", amount(p.returned_credit)),
        ("collected", amount(p.additional_recovery)),
        ("closing", amount(p.closing_credit)),
        ("posting", J::Array(posting.unwrap_or_default())),
    ])
}

fn observation(
    c: RecoveryComparison,
    authority: &CaptureAttribution,
    arms: [&J; 2],
) -> Result<J, String> {
    assert_eq!(c.clause, authority.decision_reference());
    assert_eq!(
        c.label,
        Label::new([Restriction::Internal, Restriction::NonPublicTf]).unwrap()
    );
    assert_eq!(c.ceiling, Ceiling::Reported);
    for (index, arm) in arms.into_iter().enumerate() {
        let proof = field(arm, "decision_pins");
        assert_eq!(word(proof, "reviewed"), c.revisions[index].to_hex());
        assert_eq!(word(proof, "window"), c.windows[index].to_hex());
        let pins = rows(field(arm, "pins"));
        assert_eq!(pins.len(), 4);
        assert!(
            pins.iter()
                .all(|p| word(p, "signed_month") == c.months[index].to_hex())
        );
    }
    let o = c.outcome;
    let ledger = match (o.tracker, c.deferrals) {
        (Some(t), Some([before, after])) => obj([
            ("baseline", balance(t.baseline, before)),
            ("action", balance(t.action, after)),
            ("net_bill_delta", amount(t.billed_delta)),
            ("due_delta", amount(t.outstanding_delta)),
        ]),
        (None, None) => obj([]),
        _ => return Err("tracker valuation and balances must travel together".into()),
    };
    let time = |i: Instant| J::string(i.unix_seconds().to_string());
    Ok(obj([
        ("physical", J::string(c.physical_digest.to_hex())),
        ("version", J::string(c.version)),
        ("class", J::string(c.rule.class())),
        ("holding", J::string(c.rule.holding())),
        ("start", time(c.interval.start())),
        ("until", time(c.interval.end())),
        ("at", time(c.at)),
        ("active", J::Bool(o.active)),
        ("owner_holds", J::Bool(o.owner_holds)),
        (
            "receipts",
            J::Array(
                [c.inputs.baseline.receipts, c.inputs.action.receipts]
                    .map(amount)
                    .into(),
            ),
        ),
        (
            "fuel",
            J::Array(
                [c.inputs.baseline.fuel, c.inputs.action.fuel]
                    .map(amount)
                    .into(),
            ),
        ),
        ("saved", amount(o.saved_dth)),
        ("principal", split(o.principal)),
        ("owner_principal", amount(o.owner_principal_cents)),
        ("shipper", amount(o.shipper_cents)),
        ("cost", amount(o.cost_cents)),
        ("cash", amount(o.owner_cash_cents)),
        ("outstanding", amount(o.outstanding_cents)),
        ("financing_cash", amount(o.carry.cash_cents)),
        ("financing_value", amount(o.carry.value_cents)),
        (
            "sensitivity",
            J::Array(o.carry.sensitivity_cents.map(amount).into()),
        ),
        ("net", amount(o.owner_net_cents)),
        ("booked", J::string(c.booked_saving_cents.to_string())),
        ("invoice_carry", amount(c.invoice_carry_cents)),
        ("tracker", ledger),
        ("decision", choice(o.decision)),
        ("next", split(o.continuation_cents)),
        ("repeat", choice(o.repeat)),
    ]))
}

// Keep the signed interpretation independent of the terms being evaluated.
// The negative cases change terms while holding the approved mapping fixed.
fn read_case(packet: &J) -> Result<J, String> {
    let baseline = field(packet, "baseline");
    let action = field(packet, "action");
    let world = WorldId::parse(word(baseline, "world")).unwrap();
    let approved = field(packet, "approved");
    let period = TimeInterval::new(instant(approved, "start")?, instant(approved, "until")?)
        .map_err(|_| "invalid eligibility interval")?;
    let rights = if word(packet, "case") == "rights" {
        RightsManifest::new([SourceRights {
            source: hash(word(approved, "clause").as_bytes()),
            terms: hash(b"synthetic rights requiring a separate grant"),
        }])
        .unwrap()
    } else {
        RightsManifest::default()
    };
    let selected = selected_fuel_authority(
        &world,
        period,
        terms(approved)?.mechanism.rule(),
        "anc_0000000000000001",
        word(approved, "clause"),
        Some(SourceSha256::parse_hex(word(approved, "mapping")).unwrap()),
        rights,
    );
    let authority = match selected {
        Ok(a) => a,
        Err(ClaimError::Refused(r)) if r.code == RefusalCode::GrantConditionsExceeded => {
            return Ok(obj([
                ("observed", obj([("refused", J::string(r.code.title()))])),
                (
                    "refusal",
                    obj([
                        (
                            "code",
                            J::string(format!("FPLINE-REF-{:03}", r.code.number())),
                        ),
                        ("title", J::string(r.code.title())),
                    ]),
                ),
            ]));
        }
        Err(e) => return Err(format!("unexpected selection error: {e:?}")),
    };
    let clauses = BTreeMap::from([("reviewed", authority)]);
    let close = |arm: &J| -> Result<_, String> {
        let mut scenario = FuelScenario {
            clauses: &clauses,
            arms: BTreeMap::new(),
        };
        let (result, _) =
            run_case_with_clock(arm, false, Some(&mut scenario), Box::new(CloseClock))?;
        Ok((
            result,
            scenario
                .arms
                .remove("reviewed")
                .ok_or("missing reviewed arm")?,
        ))
    };
    let (left, before) = close(baseline)?;
    let (right, after) = close(action)?;
    let selected = &clauses["reviewed"];
    let authority = (word(packet, "case") != "unknown").then_some(selected);
    let priced = packet.get("valuation").map(terms).transpose()?;
    let uncertainty = quantity(packet, "uncertainty");
    let mut readings = Vec::new();
    for date in rows(field(packet, "horizons")) {
        let at = Instant::from_unix_seconds(
            date.as_str()
                .ok_or("no horizon")?
                .parse()
                .map_err(|_| "invalid horizon")?,
        );
        match before.compare_recovery(&after, authority, priced, at, uncertainty) {
            Ok(c) => readings.push(observation(c, selected, [&left, &right])?),
            Err(reason) => {
                assert_eq!(rows(field(packet, "horizons")).len(), 1);
                return Ok(obj([("observed", obj([("refused", J::string(reason))]))]));
            }
        }
    }
    let pins = |arm: &J| {
        obj([
            ("decision_pins", field(arm, "decision_pins").clone()),
            ("pins", field(arm, "pins").clone()),
        ])
    };
    Ok(obj([
        ("baseline", pins(&left)),
        ("action", pins(&right)),
        ("authority", parse(selected.body()).unwrap()),
        ("observed", J::Array(readings)),
    ]))
}

#[test]
#[ignore = "invoked by the recovery replay over each independently priced pair"]
fn recovery_reader() -> Result<(), String> {
    let mut bytes = vec![];
    std::io::stdin()
        .take(1048577)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    assert!(bytes.len() <= 1048576);
    let result = read_case(&parse(&bytes).map_err(|_| "malformed input")?)?;
    println!(
        "BD1018_JSON:{}",
        String::from_utf8(encode(&result).unwrap()).unwrap()
    );
    Ok(())
}

fn replay(second: bool) -> Result<Vec<u8>, String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let probe = std::env::current_exe().unwrap();
    let mut command = Command::new("bash");
    command
        .current_dir(&root)
        .arg("tests/e2e/bd_1018.sh")
        .env("FPLINED_BIN", env!("CARGO_BIN_EXE_fplined"))
        .env("BD1017_PROBE", &probe)
        .env(
            "BD1017_PROBE_DIGEST",
            hash(&fs::read(&probe).unwrap()).to_hex(),
        );
    if second {
        // The first run owns any output path supplied by central verification.
        command.env_remove("FPLINE_TESTLOG_OUT");
    }
    let run = command.output().unwrap();
    assert!(
        run.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&run.stderr),
        String::from_utf8_lossy(&run.stdout)
    );
    let report = parse(&run.stdout).unwrap();
    let bytes = fs::read(root.join(word(&report, "log_path"))).unwrap();
    assert_eq!(
        word(&report, "log_digest"),
        format!("blake3:{}", hash(&bytes).to_hex())
    );
    let mut trace = Vec::new();
    let mut accepted = Vec::new();
    let mut refused = Vec::new();
    for row in testlog::decode(&bytes).unwrap() {
        trace.extend(row.encode_trace_line().unwrap());
        assert_eq!(row.get("verdict").and_then(V::as_str), Some("PASS"));
        let step = row.get("step").and_then(V::as_str).unwrap();
        if matches!(step, "run.start" | "run.end") {
            continue;
        }
        assert!(matches!(row.get("exec"), Some(V::Object(_))));
        assert_eq!(
            matches!(row.get("refusal"), Some(V::Object(_))),
            step == "rights"
        );
        match row.get("decision").and_then(V::as_str) {
            Some("accepted") => accepted.push(step.to_owned()),
            Some("refused") => refused.push(step.to_owned()),
            other => return Err(format!("missing decision for {step}: {other:?}")),
        }
    }
    assert_eq!(
        accepted,
        [
            "fixed",
            "tracker",
            "retention",
            "embedded",
            "pass",
            "partial",
            "inverted",
            "financing",
            "unknown_reset",
            "uncertain",
            "zero",
            "adverse",
            "zero_tracker",
            "adverse_tracker",
            "fractional",
        ]
    );
    assert_eq!(
        refused,
        [
            "unknown",
            "missing_price",
            "wrong_quote",
            "wrong_price",
            "rights",
            "short",
            "beyond_contract",
            "early",
            "changed_payment",
            "overpaid",
            "unapproved_interest",
            "changed_reset",
        ]
    );
    assert_eq!(
        word(&report, "trace_digest"),
        format!("blake3:{}", hash(&trace).to_hex())
    );
    Ok(trace)
}

#[test]
fn replay_dated_recovery() -> Result<(), String> {
    let first = replay(false)?;
    assert_eq!(
        hash(&first),
        hash(&replay(true)?),
        "non-deterministic recovery trace"
    );
    Ok(())
}
