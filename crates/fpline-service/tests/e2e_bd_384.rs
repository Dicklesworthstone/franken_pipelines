//! BD-384 replays pinned filing and posting dates through the calendar library and the real obligation service.
//! The expected dates live in `fixtures/oracles/business-days` and are worked out again, from the quoted rules, by
//! `tests/e2e/bd_384.py`. This file only runs the product and reports what it answered.
#![forbid(unsafe_code)]

use fpline_automata::clocks::{
    MonthlyRevisionDeadline, compute_nonotice_deadlines, schedule_oac_obligation,
};
use fpline_core::{
    DeploymentId, Digest, Opid, WorldId,
    hash::{Hasher, hash},
};
use fpline_coupon::mutation::{
    ControlId, LibraryRegistry, MutationClassEntry, MutationKind, MutationLibrary,
    RegisteredLibrary, RequiredInputKind,
};
use fpline_coupon::testlog::{ValidationContext, append_validated_log};
use fpline_envelope::{ExitCode, JsonValue as V, json};
use fpline_formats::testlog::decode;
use fpline_ledger::ContextId;
use fpline_object::CasStore;
use fpline_projection::calendar_codec::parse_business_calendar_json;
use fpline_service::clock::RecordClock;
use fpline_service::{
    CallerSurface, ProcessRole, ServiceNode, ServiceReply, ServiceRequest, ServiceRoleCap,
    SessionCredential,
};
use fpline_time::business::{
    BusinessCalendarRegistry, CalendarError, CalendarRequest, CalendarSource,
    CalendarUnavailableCause, DateRange, FilingCalendar, FilingForm, FilingPeriod, Quarter,
};
use fpline_time::chicago::resolve_chicago_gas_day;
use fpline_time::{CivilDate, Cycle, Instant, TimeEvidence, TimeSource};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{
    Arc,
    atomic::{AtomicU8, Ordering},
};

type Check<T = ()> = Result<T, Box<dyn std::error::Error>>;
type Fields = BTreeMap<String, V>;

const CASES: &[u8] = include_bytes!("../../../fixtures/oracles/business-days/cases.json");
const SCRIPT: &str = "tests/e2e/bd-384-business-day-replay.sh";
const CUTS: [(&str, &str); 3] = [
    ("staged", "prefix_unchanged"),
    ("durable", "committed_once"),
    ("published", "published_once"),
];
/// Seeded faults that no crash is needed for, with the check that must catch each one.
const SEEDED: [(&str, &str); 5] = [
    ("source_byte_changed", "source_digest"),
    ("weekend_only_calendar", "pinned_due_date"),
    ("elapsed_hours_spring", "pinned_cutoff"),
    ("elapsed_hours_fall", "pinned_cutoff"),
    ("deadline_as_availability", "receipt_required"),
];
const REFUSALS: [&str; 5] = [
    "revise_expired",
    "abort_next_year",
    "estimate_at_cutoff",
    "cycle_d_plus_3",
    "rebind_missing",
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

fn rows<'a>(value: &'a V, key: &str) -> Check<&'a [V]> {
    match field(value, key)? {
        V::Array(list) => Ok(list),
        _ => Err(format!("expected an array for {key}").into()),
    }
}

fn number<T: std::str::FromStr>(value: &V, key: &str) -> Check<T> {
    match field(value, key)? {
        V::Number(n) => n
            .parse()
            .map_err(|_| format!("{key} is out of range").into()),
        _ => Err(format!("expected an integer for {key}").into()),
    }
}

fn object(pairs: impl IntoIterator<Item = (&'static str, V)>) -> V {
    V::Object(pairs.into_iter().map(|(k, v)| (k.to_owned(), v)).collect())
}

fn cases() -> Check<V> {
    Ok(json::parse(CASES)?)
}

/// The pinned title and digest of each source an entry names.
fn sources(cases: &V, ids: &[V]) -> Check<Vec<(String, String)>> {
    ids.iter()
        .map(|id| {
            let row = rows(cases, "sources")?
                .iter()
                .find(|row| row.get("id") == Some(id))
                .ok_or("unknown source")?;
            Ok((
                text(row, "title")?.to_owned(),
                text(row, "blake3")?.to_owned(),
            ))
        })
        .collect()
}

/// A pinned calendar in the service's own input format, with the changes a case asks for.
fn calendar(cases: &V, name: &str, change: Option<&V>) -> Check<V> {
    let all = field(cases, "calendars")?;
    let V::Object(mut row) = field(all, name)?.clone() else {
        return Err("a calendar must be an object".into());
    };
    row.remove("note");
    if let Some(V::String(other)) = row.get("holidays").cloned() {
        row.insert(
            "holidays".into(),
            field(field(all, &other)?, "holidays")?.clone(),
        );
    }
    let named = match row.get("sources") {
        Some(V::Array(ids)) => sources(cases, ids)?,
        _ => return Err("a calendar needs sources".into()),
    };
    let listed = named
        .into_iter()
        .map(|(reference, digest)| {
            object([
                ("reference", V::string(reference)),
                ("digest", V::string(digest)),
            ])
        })
        .collect();
    row.insert("sources".into(), V::Array(listed));
    if let Some(V::Object(change)) = change {
        row.extend(change.clone());
    }
    Ok(V::Object(row))
}

fn book(calendar: &V) -> Check<(BusinessCalendarRegistry, CalendarRequest)> {
    parse_business_calendar_json(&json::encode(calendar)?, text(calendar, "zone")?)?
        .ok_or_else(|| "no calendar was given".into())
}

/// The calendar a packet names, or none.
fn packet_calendar(cases: &V, input: &V) -> Check<Option<V>> {
    match input.get("calendar") {
        None | Some(V::Null) => Ok(None),
        Some(named) => calendar(cases, text(named, "name")?, named.get("change")).map(Some),
    }
}

fn filing(input: &V) -> Check<V> {
    let cases = cases()?;
    let case = field(input, "case")?;
    let (_, request) = book(&calendar(&cases, text(input, "request")?, None)?)?;
    let registry = match packet_calendar(&cases, input)? {
        Some(row) => book(&row)?.0,
        None => BusinessCalendarRegistry::new(vec![])?,
    };
    let form = match text(case, "form")? {
        "form2" => FilingForm::Form2,
        "form6" => FilingForm::Form6,
        "form3q_major" => FilingForm::Form3QMajor,
        "form3q_nonmajor" => FilingForm::Form3QNonmajor,
        "form6q" => FilingForm::Form6Q,
        other => return Err(format!("unknown form {other}").into()),
    };
    let year = number(case, "year")?;
    let period = if case.get("quarter").is_some() {
        FilingPeriod::Quarter(Quarter::new(year, number(case, "quarter")?)?)
    } else {
        FilingPeriod::Year(year)
    };
    let cited = sources(&cases, &[field(case, "source")?.clone()])?
        .into_iter()
        .map(|(title, digest)| Ok(CalendarSource::new(title, Digest::parse_hex(&digest)?)?))
        .collect::<Check<Vec<_>>>()?;
    let effective = DateRange::new("2005-01-01".parse()?, "2031-01-01".parse()?)?;
    let rule = FilingCalendar::new(form, text(case, "rule")?, effective, request, cited)?;
    match rule.deadline(period, &registry) {
        Ok(due) => {
            let adjusted = due.adjusted();
            let receipt = adjusted.calendars().last().ok_or("no calendar receipt")?;
            let digests = |list: &[CalendarSource]| {
                V::Array(
                    list.iter()
                        .map(|s| V::string(s.digest().to_hex()))
                        .collect(),
                )
            };
            Ok(object([
                ("nominal", V::string(adjusted.nominal().to_string())),
                ("due", V::string(adjusted.date().to_string())),
                ("zone", V::string(receipt.request().zone())),
                ("rule", V::string(due.rule().edition())),
                ("rule_sources", digests(due.rule().sources())),
                ("calendar_sources", digests(receipt.sources())),
            ]))
        }
        Err(CalendarError::Unavailable(gap)) => Ok(object([
            ("unavailable", V::string(gap.reason())),
            ("cause", V::string(format!("{:?}", gap.cause()))),
            ("at", V::string(gap.at().to_string())),
        ])),
        Err(error) => Err(error.into()),
    }
}

// Armed only after boot. The writer reads the clock once the transition has passed conservation, and again when it
// publishes the new cut, so the two exits fall before and after the durable write.
#[derive(Clone, Default)]
struct CutClock(Arc<AtomicU8>);

impl RecordClock for CutClock {
    fn observe(&self) -> Result<TimeEvidence, String> {
        match self.0.load(Ordering::SeqCst) {
            1 => std::process::exit(73),
            2 => self.0.store(3, Ordering::SeqCst),
            3 => std::process::exit(74),
            _ => {}
        }
        TimeEvidence::new(
            TimeSource::Manual,
            Instant::from_unix_seconds(1_831_000_000),
            Some(17),
        )
        .map_err(|e| e.to_string())
    }
}

struct Rig {
    node: ServiceNode,
    session: SessionCredential,
    clock: CutClock,
}

impl Rig {
    fn open(dir: &Path) -> Check<Self> {
        let clock = CutClock::default();
        let world = WorldId::ShadowOperator {
            deployment: DeploymentId::new("deplocal")?,
            opid: Opid::new(1)?,
        };
        let mut node = ServiceNode::open_with_clock(
            ProcessRole::Daemon,
            dir,
            world,
            *hash(b"BD-384 local replay").as_bytes(),
            None,
            Box::new(clock.clone()),
        )?;
        let caps = [
            ServiceRoleCap::PublicRead,
            ServiceRoleCap::OperatorRead,
            ServiceRoleCap::FilingWrite,
        ];
        let session = node.sessions_mut().issue(
            "calendar-replay",
            BTreeSet::from(caps),
            CallerSurface::InteractiveHuman,
            "fplined",
            1000,
        );
        Ok(Self {
            node,
            session,
            clock,
        })
    }

    fn call(&mut self, verb: &str, args: Fields, key: Option<String>) -> ServiceReply {
        self.node.dispatch(ServiceRequest {
            credential: self.session.clone(),
            peer_uid: 1000,
            audience: "fplined".into(),
            verb: verb.into(),
            args,
            idempotency_key: key,
        })
    }

    fn register(&mut self, input: &V) -> Check<ServiceReply> {
        let V::Object(mut args) = field(input, "args")?.clone() else {
            return Err("missing registration fields".into());
        };
        if let Some(row) = packet_calendar(&cases()?, input)? {
            args.insert("business_calendar".into(), row);
        }
        let key = format!(
            "fpline1:sho.deplocal.1:post:bd384:{}:1:g0",
            text(input, "name")?
        );
        Ok(self.call("obligation.register", args, Some(key)))
    }

    /// Every obligation at the newest cut, or at an older one, with the anchor that names the cut.
    fn list(&mut self, anchor: Option<&str>) -> Check<(V, String)> {
        let mut args = Fields::from([("live".into(), V::Bool(false))]);
        if let Some(cut) = anchor {
            args.insert("as_of".into(), V::string(cut));
        }
        let reply = self.call("obligation.list", args, None);
        if reply.exit != ExitCode::Ok {
            return Err(format!("obligation.list: {:?}", reply.envelope.refusal()).into());
        }
        let data = V::Object(reply.envelope.data().clone());
        for key in ["conservation_verified", "quiescent"] {
            assert_eq!(field(&data, key)?, &V::Bool(true));
        }
        let cut = reply
            .envelope
            .anchor()
            .ok_or("the reply names no anchor")?
            .to_owned();
        Ok((field(&data, "obligations")?.clone(), cut))
    }

    fn head(&self) -> u64 {
        self.node.ledger().head(ContextId::CellPost).seq
    }
}

fn state_dir(phase: &str) -> Check<PathBuf> {
    let base = PathBuf::from(std::env::var_os("BD384_STATE").ok_or("missing isolated state")?);
    Ok(base.join(if phase == "published" {
        "published"
    } else {
        "interrupted"
    }))
}

fn read_packet() -> Check<V> {
    let mut data = Vec::new();
    std::io::stdin().take(65_537).read_to_end(&mut data)?;
    if data.len() > 65_536 {
        return Err("oversized packet".into());
    }
    Ok(json::parse(&data)?)
}

#[test]
#[ignore = "child of transition(), stops at one requested service boundary"]
fn interrupt_write() -> Check {
    let input = read_packet()?;
    let phase = text(&input, "phase")?;
    let mut rig = Rig::open(&state_dir(phase)?)?;
    let before = rig.head();
    assert_eq!(before + 1, number::<u64>(&input, "seq")?);
    let cut = match phase {
        "staged" => 1,
        "durable" => 2,
        "published" => 0,
        _ => return Err("unknown stop point".into()),
    };
    rig.clock.0.store(cut, Ordering::SeqCst);
    let reply = rig.register(&input)?;
    assert_eq!(reply.exit, ExitCode::Ok, "{:?}", reply.envelope.refusal());
    assert_eq!(
        phase, "published",
        "the writer missed its requested boundary"
    );
    assert_eq!(rig.head(), before + 1);
    std::process::exit(75)
}

/// Stop a real writer at the requested boundary, reopen its state, and report what the service then says.
fn transition(input: &V) -> Check<V> {
    let phase = text(input, "phase")?;
    let mut child = Command::new(std::env::current_exe()?)
        .args([
            "--ignored",
            "--exact",
            "interrupt_write",
            "--nocapture",
            "--test-threads=1",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()?;
    child
        .stdin
        .take()
        .ok_or("no child input")?
        .write_all(&json::encode(input)?)?;
    let stopped = child.wait()?.code().ok_or("the writer was killed")?;
    let mut rig = Rig::open(&state_dir(phase)?)?;
    let head = rig.head();
    let (records, anchor) = rig.list(None)?;
    let replayed = phase != "staged";
    if replayed {
        // The same request again must find the first commit and add nothing.
        let reply = rig.register(input)?;
        assert_eq!(
            reply.exit,
            ExitCode::Ok,
            "lost commit on retry: {:?}",
            reply.envelope.refusal()
        );
        assert_eq!(
            reply.envelope.data().get("already_prepared"),
            Some(&V::Bool(true))
        );
        assert_eq!(rig.head(), head);
        assert_eq!(rig.list(None)?, (records.clone(), anchor.clone()));
    }
    Ok(object([
        ("child_exit", V::Number(stopped.to_string())),
        ("seq", V::unsigned(head)),
        (
            "ledger",
            V::string(rig.node.ledger().head(ContextId::CellPost).digest.to_hex()),
        ),
        ("anchor", V::string(anchor)),
        ("records", records),
        ("replayed", V::Bool(replayed)),
    ]))
}

fn refusal(input: &V) -> Check<V> {
    let mut rig = Rig::open(&state_dir("durable")?)?;
    let before = rig.head();
    let reply = rig.register(input)?;
    let refused = reply
        .envelope
        .refusal()
        .ok_or("the service accepted a request it must refuse")?;
    Ok(object([
        ("exit", V::unsigned(reply.exit as u64)),
        (
            "code",
            V::string(format!("FPLINE-REF-{:03}", refused.code())),
        ),
        ("title", V::string(refused.title())),
        ("wrote", V::Bool(rig.head() != before)),
    ]))
}

#[test]
#[ignore = "probe run by tests/e2e/bd_384.py"]
fn replay_reader() -> Check {
    let input = read_packet()?;
    let result = match text(&input, "mode")? {
        "filing" => filing(&input)?,
        "transition" => transition(&input)?,
        "refusal" => refusal(&input)?,
        "as_of" => {
            let (records, _) =
                Rig::open(&state_dir("durable")?)?.list(Some(text(&input, "anchor")?))?;
            object([("records", records)])
        }
        _ => return Err("unknown BD-384 mode".into()),
    };
    println!("BD384_JSON:{}", String::from_utf8(json::encode(&result)?)?);
    Ok(())
}

#[test]
fn a_calendar_applies_from_its_first_day_until_just_before_its_last() -> Check {
    let (registry, request) = book(&calendar(&cases()?, "commission", None)?)?;
    let at = |date: &str| {
        Ok::<_, Box<dyn std::error::Error>>(registry.select(&request, date.parse()?).map(|_| ()))
    };
    assert_eq!(at("2026-01-01")?, Ok(()));
    assert_eq!(at("2027-12-31")?, Ok(()));
    for outside in ["2025-12-31", "2028-01-01"] {
        let Err(CalendarError::Unavailable(gap)) = at(outside)? else {
            return Err(format!("{outside} is outside the calendar's interval").into());
        };
        assert_eq!(
            gap.cause(),
            CalendarUnavailableCause::OutsideEffectiveInterval
        );
    }
    Ok(())
}

#[test]
fn adding_a_holiday_never_moves_a_due_date_earlier() -> Check {
    let cases = cases()?;
    let plain = calendar(&cases, "synthetic", None)?;
    let (registry, request) = book(&plain)?;
    let month_end: CivilDate = "2027-04-30".parse()?;
    let due = registry.add_business_days(&request, month_end, 10)?.date();
    let mut moved = 0;
    for offset in 1..=21 {
        let added = month_end.checked_add_days(offset)?;
        let holidays = BTreeSet::from(["2027-05-03".to_owned(), added.to_string()]);
        let list = V::Array(holidays.into_iter().map(V::string).collect());
        let (registry, request) = book(&calendar(
            &cases,
            "synthetic",
            Some(&object([("holidays", list)])),
        )?)?;
        let later = registry.add_business_days(&request, month_end, 10)?.date();
        assert!(later >= due, "a holiday on {added} moved {due} to {later}");
        let counts =
            added <= due && added.weekday().iso_number() < 6 && added.to_string() != "2027-05-03";
        assert_eq!(later > due, counts, "a holiday on {added}");
        moved += usize::from(counts);
    }
    assert_eq!(moved, 10, "each of the ten counted days must matter");
    Ok(())
}

#[test]
fn a_business_calendar_never_moves_a_gas_day_clock() -> Check {
    let cases = cases()?;
    let V::Object(duties) = field(&cases, "duties")? else {
        return Err("duties must be an object".into());
    };
    let (registry, request) = book(&calendar(&cases, "synthetic", None)?)?;
    for duty in duties.values() {
        let (zones, day) = resolve_chicago_gas_day(text(duty, "gas_day")?.parse()?)
            .map_err(|e| format!("{e:?}"))?;
        let without = compute_nonotice_deadlines(&day, &zones, None, None)?;
        let with = compute_nonotice_deadlines(&day, &zones, Some(&registry), Some(&request))?;
        assert_eq!(
            with.estimate_cutoff_exclusive,
            without.estimate_cutoff_exclusive
        );
        assert!(matches!(
            without.monthly_revision,
            MonthlyRevisionDeadline::Unavailable { .. }
        ));
        for cycle in Cycle::ALL {
            let schedule = schedule_oac_obligation(&day, cycle);
            assert!(
                schedule
                    .attach_d_plus_3_deadline(with.estimate_cutoff_exclusive)
                    .is_err()
            );
        }
    }
    Ok(())
}

fn file_digest(path: &Path) -> Check<String> {
    let mut file = std::fs::File::open(path)?;
    let mut hasher = Hasher::new();
    let mut buffer = [0; 65_536];
    loop {
        let n = file.read(&mut buffer)?;
        if n == 0 {
            return Ok(format!("blake3:{}", hasher.finalize().to_hex()));
        }
        hasher.update(&buffer[..n]);
    }
}

fn register_faults(
    cas: &mut CasStore,
    binary: Digest,
    registry: Digest,
    names: &[String],
) -> Check<RegisteredLibrary> {
    let crashes = names
        .iter()
        .flat_map(|name| CUTS.map(|(cut, control)| (format!("{cut}_{name}"), control)));
    let seeded = SEEDED
        .iter()
        .map(|(class, control)| ((*class).to_owned(), *control));
    let entries = crashes
        .chain(seeded)
        .map(|(class_id, control)| MutationClassEntry {
            description: format!("BD-384 {class_id}"),
            kind: MutationKind::Deterministic,
            trials: 1,
            seed_rule: "none: fixed case".into(),
            applicability: "BD-384 pinned calendars and a local CELL-POST ledger".into(),
            fixture_digest: hash(CASES),
            capture_record_id: format!("BD-384/{class_id}"),
            inputs: vec![RequiredInputKind::ServiceLedger],
            controls: vec![ControlId::new(control)],
            ka_check: Some(format!("fault.{class_id}")),
            expected_refusal_code: None,
            in_gate_rb04_denominator: false,
            owner_bead: "BD-384".into(),
            class_id,
        })
        .collect();
    let library = MutationLibrary::build("bd384-calendar-v1", binary, registry, entries)?;
    Ok(LibraryRegistry::new().register_in_cas(cas, library)?)
}

#[test]
fn pinned_dates_hold_through_crashes_and_replay() -> Check {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()?;
    let probe = std::env::current_exe()?.canonicalize()?;
    let binary = file_digest(&probe)?;
    let base = std::env::var_os("BIG_SCRATCH").map_or_else(std::env::temp_dir, PathBuf::from);
    let ns = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_nanos();
    let dir = base.join(format!("bd384-{}-{ns}", std::process::id()));
    std::fs::create_dir(&dir)?;
    let mut cas = CasStore::open(dir.join("evidence.cas"))?;

    let cases = cases()?;
    let list = |key: &str, name: &str| -> Check<Vec<String>> {
        rows(&cases, key)?
            .iter()
            .map(|row| Ok(text(row, name)?.to_owned()))
            .collect()
    };
    let transitions = list("transitions", "name")?;
    let gates = hash(&std::fs::read(repo.join("registries/gates.toml"))?);
    let bare = |digest: &str| Digest::parse_hex(digest.trim_start_matches("blake3:"));
    let registered = register_faults(&mut cas, bare(&binary)?, gates, &transitions)?;

    let mut pinned = BTreeMap::new();
    let files = [
        ("fixtures", "fixtures/oracles/business-days/cases.json"),
        ("civil_days", "fixtures/oracles/time/civil_1900_2200.csv"),
        ("cycles", "fixtures/oracles/time/cycles_oracle.toml"),
        ("registry", "registries/gates.toml"),
        ("stack_lock", "franken-stack.lock"),
        ("script", SCRIPT),
        ("driver", "tests/e2e/bd_384.py"),
        ("cargo_parent", "tests/e2e/cargo_parent.py"),
    ];
    for (label, path) in files {
        let raw = std::fs::read(repo.join(path))?;
        cas.put_bytes(&raw)?;
        pinned.insert(label.to_owned(), format!("blake3:{}", hash(&raw).to_hex()));
    }
    pinned.insert(
        "mutation_library".into(),
        registered.library.digest_prefixed(),
    );
    pinned.insert(
        "mutation_cas".into(),
        format!("blake3:{}", registered.cas_root.to_hex()),
    );

    let faults: BTreeSet<_> = registered
        .library
        .entries()
        .map(|e| format!("fault.{}", e.class_id))
        .collect();
    let mut ran: BTreeSet<_> = list("filings", "id")?
        .iter()
        .map(|id| format!("exec.filing.{id}"))
        .collect();
    ran.extend(["missing", "expired", "mismatch"].map(|name| format!("exec.unavailable.{name}")));
    ran.extend(REFUSALS.map(|name| format!("exec.refused.{name}")));
    ran.insert("exec.old_anchor".into());
    ran.insert("fault.weekend_only_calendar".into());
    for name in &transitions {
        ran.extend(CUTS.map(|(cut, _)| format!("fault.{cut}_{name}")));
    }
    let ctx = ValidationContext {
        expected_inputs: pinned,
        known_fixture_bins: BTreeSet::from(["service".to_owned()]),
        expected_bin_digests: BTreeMap::from([("service".into(), binary.clone())]),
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
        .env("BD384_STATE", &dir)
        .env("BD384_PROBE", &probe)
        .env("BD384_LIBRARY", registered.library.to_v10_json())
        .env("BD384_LIBRARY_ROOT", registered.cas_root.to_hex())
        .env("FPLINE_TESTLOG_OUT", &output)
        .output()?;
    if !run.status.success() {
        let (out, err) = (
            String::from_utf8_lossy(&run.stdout),
            String::from_utf8_lossy(&run.stderr),
        );
        return Err(format!("BD-384 ({}) {out} {err}", run.status).into());
    }

    let bytes = std::fs::read(output)?;
    let report = json::parse(&run.stdout)?;
    let receipt = append_validated_log(&bytes, &mut cas, &ctx)?;
    assert_eq!(receipt.restore_verified(&cas, &ctx)?, bytes);
    assert_eq!(receipt.raw_log_digest, text(&report, "log_digest")?);
    let mut expected: BTreeSet<_> = ran.union(&faults).cloned().collect();
    expected.extend(
        ["sources", "holidays", "filings", "postings", "cycles"]
            .map(|name| format!("oracle.{name}")),
    );
    for record in &decode(&bytes)? {
        let value = |key: &str| record.get(key).and_then(|v| v.as_str());
        assert_eq!(
            (value("bead"), value("verdict")),
            (Some("BD-384"), Some("PASS"))
        );
        let step = value("step").ok_or("missing step")?;
        if !matches!(step, "run.start" | "run.end") {
            assert!(expected.remove(step), "unexpected or repeated {step}");
        }
    }
    assert!(expected.is_empty(), "steps that did not run: {expected:?}");
    for stream in ["interrupted", "published"] {
        let rig = Rig::open(&dir.join(stream))?;
        assert_eq!(rig.head(), transitions.len() as u64);
        assert_eq!(
            rig.node.ledger().head(ContextId::CellPost).digest.to_hex(),
            text(&report, "head")?
        );
    }
    println!(
        "BD-384 fixture=blake3:{} log={}",
        hash(CASES).to_hex(),
        receipt.log_digest
    );
    Ok(())
}
