//! BD-209, Linepack. A live daemon answers the installed `fpline linepack` examples from a made-up network, the answers
//! match `scripts/hydro_reference.py`, and every refusal carries its registered name and exit.
#![cfg(all(unix, feature = "m3"))]
#![forbid(unsafe_code)]

use fpline_core::{WorldId, hash::hash};
use fpline_envelope::{Envelope, ExitCode, JsonValue as J, json, validate_ndjson};
use fpline_registry::{Registry, Rows};
use fpline_service::{CallerSurface, ProcessRole, ServiceNode, ServiceReply, ServiceRequest, ServiceRoleCap};
use std::{
    fs,
    os::unix::fs::DirBuilderExt,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const TRIP: &str = include_str!("../../../fixtures/linepack/trip-line.net");
const Y: &str = include_str!("../../../fixtures/linepack/y-network.net");
const VERBS: &str = include_str!("../../fpline-cli/catalog/verbs.toml");
const OUTPUTS: &[u8] = include_bytes!("../../fpline-cli/catalog/outputs.json");
const WORLD: &str = "sim.wabcdef.0123abcd";
const SURGE: &str = "length_m=10500 bore_m=0.5 wave_m_s=1050 density_kg_m3=850 friction=0 head_m=400 speed_m_s=2 shut_s=0 vapour_pa=5e4";

fn directory(label: &str) -> PathBuf {
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    // A worker's own temporary folder is so deep that a socket inside it exceeds Linux's path limit.
    let p = PathBuf::from("/tmp").join(format!("lpk-{label}-{}-{stamp}", std::process::id()));
    fs::DirBuilder::new().mode(0o700).create(&p).unwrap();
    p
}

fn node(world: &str) -> ServiceNode {
    let world = WorldId::parse(world).unwrap();
    ServiceNode::open(ProcessRole::Daemon, &directory("node"), world, *hash(b"linepack host").as_bytes(), None).unwrap()
}

fn installed(text: &str) -> ServiceNode {
    let mut n = node(WORLD);
    n.install_linepack(text.as_bytes(), hash(text.as_bytes())).unwrap();
    n
}

fn ask(n: &mut ServiceNode, role: ServiceRoleCap, verb: &str, args: &[(&str, &str)]) -> ServiceReply {
    let credential = n.sessions_mut().issue("reader", [role].into_iter().collect(), CallerSurface::InteractiveHuman, "fplined", 501);
    n.dispatch(ServiceRequest {
        credential,
        peer_uid: 501,
        audience: "fplined".into(),
        verb: verb.into(),
        args: args.iter().map(|(k, v)| ((*k).to_owned(), J::string(*v))).collect(),
        idempotency_key: None,
    })
}

fn answer(n: &mut ServiceNode, verb: &str, args: &[(&str, &str)]) -> J {
    let r = ask(n, ServiceRoleCap::OperatorRead, verb, args);
    assert_eq!(r.exit, ExitCode::Ok, "{verb}: {}", r.human);
    J::Object(r.envelope.data().clone())
}

fn at<'a>(root: &'a J, path: &str) -> &'a J {
    path.split('/').fold(root, |j, key| match j {
        J::Array(rows) => &rows[key.parse::<usize>().unwrap()],
        _ => j.get(key).expect(path),
    })
}
fn number(root: &J, path: &str) -> f64 {
    let J::Number(v) = at(root, path) else { panic!("{path} is {:?}", at(root, path)) };
    v.parse().unwrap()
}
#[track_caller]
fn near(root: &J, path: &str, want: f64, within: f64) {
    let got = number(root, path);
    assert!((got - want).abs() <= within, "{path}: got {got}, wanted {want} within {within}");
}

#[test]
fn a_day_a_what_if_an_inventory_and_a_capacity_match_the_reference() {
    let mut n = installed(TRIP);
    // The bead's contract for a day: 1% of the swing, 0.05 MPa on the lowest delivery and 1% of the shaft energy.
    let day = answer(&mut n, "linepack.solve.run", &[]);
    near(&day, "swing_kg", 365_414.1, 3_654.0);
    near(&day, "customers/0/lowest_pressure_pa", 4_738_266.7, 0.05e6);
    near(&day, "stations/0/shaft_work_j", 159.493 * 3.6e9, 1.59 * 3.6e9);
    near(&day, "receipt/worst_mass_error", 0.0, 1e-12);
    assert_eq!(at(&day, "all_floors_met"), &J::Bool(false));
    assert_eq!(at(&day, "receipt/events/0/held_after/0").as_str(), Some("shut"));
    assert_eq!(at(&day, "document_digest").as_str(), Some(hash(TRIP.as_bytes()).to_hex().as_str()));

    // Cutting the city's demand while the station is down keeps the city above its floor.
    let eased = answer(&mut n, "linepack.whatif.run", &[("events", "3 take city 100; 4 take city 220")]);
    assert_eq!(at(&eased, "against_plan/0/place").as_str(), Some("city"));
    assert_eq!(number(&eased, "against_plan/0/planned_lowest_pa"), number(&day, "customers/0/lowest_pressure_pa"));
    assert!(number(&eased, "against_plan/0/changed_lowest_pa") > 5.0e6);
    assert_eq!(at(&eased, "against_plan/0/changed_below_floor_from_hour"), &J::Null);
    // The question changed nothing on the node.
    assert_eq!(answer(&mut n, "linepack.solve.run", &[]), day);

    let held = answer(&mut n, "linepack.inventory.get", &[]);
    near(&held, "linepack_kg", number(&day, "start/linepack_kg"), 1e-3);
    near(&held, "linepack_kg", number(&held, "pipes/0/mass_kg") + number(&held, "pipes/1/mass_kg"), 1e-3);
    assert!(held.get("daily_change").is_none());
    // With the inlet's pressure free to drift 2 bar, a day's lost gas can't be told from the drift. Within 5 kPa it can.
    let loose = answer(&mut n, "linepack.inventory.get", &[("unsure", "drift_pa=200000 take_percent=1")]);
    let change = number(&day, "end/linepack_kg") - number(&day, "start/linepack_kg");
    near(&loose, "daily_change/change_kg", change, 1e-3);
    assert_eq!(at(&loose, "daily_change/daily_lauf").as_str(), Some("not_observable"));
    assert_eq!(at(&loose, "daily_change/reason").as_str(), Some("below_detection"));
    assert_eq!(at(&loose, "daily_change/from/0/input").as_str(), Some("the drift in the pressure held at inlet"));
    let (low, high) = (number(&loose, "daily_change/p05_kg"), number(&loose, "daily_change/p95_kg"));
    near(&loose, "daily_change/p90_width_percent_of_delivered", 100.0 * (high - low) / number(&loose, "daily_change/delivered_kg"), 1e-9);
    let tight = answer(&mut n, "linepack.inventory.get", &[("unsure", "drift_pa=5000")]);
    assert_eq!(at(&tight, "daily_change/daily_lauf").as_str(), Some("observable"));
    assert_eq!(at(&tight, "daily_change/reason"), &J::Null);

    let most = answer(&mut n, "linepack.capacity.run", &[("place", "city")]);
    assert_eq!(number(&most, "now_kg_s"), 220.0);
    assert!(number(&most, "most_kg_s") > 220.0);
    // At that flow the city sits on its floor, and the station has run out of power.
    let J::Array(limits) = at(&most, "binding_limits") else { panic!("limits are a list") };
    for (place, limit) in [("city", "delivery pressure"), ("midway", "shaft power")] {
        assert!(limits.iter().any(|b| at(b, "at").as_str() == Some(place) && at(b, "limit").as_str() == Some(limit)), "{limits:?}");
    }

    // ρ·a·v is 850 × 1,050 × 2, on top of 400 m of head.
    let surge = answer(&mut n, "linepack.surge.check", &[("line", &format!("{SURGE} limit_pa=6e6"))]);
    near(&surge, "sudden_rise_pa", 1_785_000.0, 0.0);
    near(&surge, "peak_pa", 850.0 * 9.806_65 * 400.0 + 1_785_000.0, 2.0);

    // Half-hour steps cut short after the trip do, on under half the work of the document's own. Its errors are measured
    // against a finer run, and the day above is one of the ways it passed over.
    let steps = answer(&mut n, "linepack.contract.explain", &[]);
    assert_eq!((number(&steps, "chosen/step_s"), number(&steps, "chosen/event_step_s")), (1_800.0, 30.0));
    near(&steps, "chosen/error/swing_percent", 0.38, 0.05);
    near(&steps, "allowed/lowest_pressure_pa", 5e4, 0.0);
    let J::Array(others) = at(&steps, "passed_over") else { panic!("the others are a list") };
    let own = others.iter().find(|w| at(w, "asked_for_by_document") == &J::Bool(true)).unwrap();
    assert_eq!(at(own, "newton_iterations"), at(&day, "receipt/newton_iterations"));
    assert!(number(&steps, "chosen/newton_iterations") < 0.5 * number(own, "newton_iterations"));
    assert!(others.iter().all(|w| at(w, "passed_over_because").as_str().is_some_and(|why| !why.is_empty())));
    // Allowing less error costs more steps.
    let strict = answer(&mut n, "linepack.contract.explain", &[("within", "swing_percent=0.3")]);
    assert!(number(&strict, "chosen/newton_iterations") > number(&steps, "chosen/newton_iterations"));

    for reply in [&day, &eased, &held, &most, &surge, &steps] {
        assert_eq!(at(reply, "evidence_class").as_str(), Some("ModelledUncalibrated"));
        assert_eq!((at(reply, "binding"), at(reply, "world").as_str()), (&J::Bool(false), Some(WORLD)));
    }
}

#[test]
fn every_refusal_has_its_registered_name_and_exit() {
    let refused = |n: &mut ServiceNode, verb: &str, args: &[(&str, &str)]| {
        let r = ask(n, ServiceRoleCap::OperatorRead, verb, args);
        let why = r.envelope.refusal().unwrap_or_else(|| panic!("{verb} {args:?} answered: {}", r.human));
        (why.code(), why.title().to_owned(), r.exit)
    };
    let law = |code, name: &str| (code, name.to_owned(), ExitCode::DomainLaw);
    let unanswered = || law(201, "NoClaimInDomain");
    let mut n = installed(TRIP);
    let over = (490, "SurgeAllowanceExceeded".to_owned(), ExitCode::Authorization);
    // The outlet is allowed 7.2 MPa.
    assert_eq!(refused(&mut n, "linepack.whatif.run", &[("events", "5 outlet midway 7.3e6")]), over);
    assert_eq!(refused(&mut n, "linepack.surge.check", &[("line", &format!("{SURGE} limit_pa=5e6"))]), over);
    for (verb, args) in [
        ("linepack.whatif.run", vec![]),
        ("linepack.whatif.run", vec![("events", " ; ")]),
        ("linepack.whatif.run", vec![("events", "2 explode midway")]),
        ("linepack.whatif.run", vec![("events", "30 stop midway")]),
        ("linepack.capacity.run", vec![("place", "nowhere")]),
        ("linepack.solve.run", vec![("swing_kg", "0")]),
        ("linepack.surge.check", vec![("line", "length_m=1")]),
        ("linepack.contract.explain", vec![("within", "speed=1")]),
        ("linepack.contract.explain", vec![("within", "")]),
        ("linepack.contract.explain", vec![("place", "city")]),
        ("linepack.inventory.get", vec![("unsure", "")]),
        ("linepack.inventory.get", vec![("unsure", "drift_pa=0")]),
        ("linepack.inventory.get", vec![("unsure", "speed=1")]),
    ] {
        assert_eq!(refused(&mut n, verb, &args), unanswered(), "{verb} {args:?}");
    }
    // Nothing here is fine enough to judge a hundredth of a percent by.
    let unproven = law(230, "EvidenceCeilingExceeded");
    assert_eq!(refused(&mut n, "linepack.contract.explain", &[("within", "swing_percent=0.01")]), unproven);
    // An inlet at less than no pressure is not a day to compare with.
    assert_eq!(refused(&mut n, "linepack.inventory.get", &[("unsure", "pressure_pa=8e6")]), unproven);
    let mut strict = installed(&TRIP.replace("floor_pa=5.0e6", "floor_pa=6.0e6"));
    assert_eq!(refused(&mut strict, "linepack.inventory.get", &[]), law(131, "InfeasibleBoundary"));
    let mut coarse = installed(&TRIP.replace("run hours=24", "run hours=24 step_s=3600"));
    assert_eq!(refused(&mut coarse, "linepack.solve.run", &[]), law(133, "StepAboveRungLimit"));
    let mut empty = node(WORLD);
    assert_eq!(refused(&mut empty, "linepack.solve.run", &[]), unanswered());
}

/// Cutting one customer off and starting another leaves every other customer's figures beside their own name.
#[test]
fn a_what_if_that_cuts_a_customer_off_compares_each_customer_with_themselves() {
    let mut n = installed(Y);
    let plan = answer(&mut n, "linepack.solve.run", &[]);
    let changed = answer(&mut n, "linepack.whatif.run", &[("events", "2 take P002 0; 3 take P010 4")]);
    let rows = |root: &J, key: &str| -> Vec<J> {
        let J::Array(rows) = at(root, key) else { panic!("{key} is a list") };
        rows.clone()
    };
    let named = |rows: &[J], name: &str| rows.iter().find(|r| at(r, "place").as_str() == Some(name)).map(|r| number(r, "lowest_pressure_pa"));
    let (before, after, pairs) = (rows(&plan, "customers"), rows(&changed, "customers"), rows(&changed, "against_plan"));
    let names: Vec<&str> = pairs.iter().map(|r| at(r, "place").as_str().unwrap()).collect();
    assert_eq!(names, ["P002", "P007", "P010", "P011", "P015", "P019", "P020", "P023", "P024", "P025"]);
    for (row, name) in pairs.iter().zip(names) {
        assert_eq!(Some(number(row, "changed_lowest_pa")), named(&after, name), "{name}");
        let planned = number(row, "planned_lowest_pa");
        match named(&before, name) {
            Some(want) => assert_eq!(planned, want, "{name}"),
            None => assert!(name == "P010" && planned > 3.8e6, "{name}: {planned}"),
        }
    }
}

#[test]
fn a_network_is_pinned_and_hidden_from_public_readers() {
    let pin = hash(TRIP.as_bytes());
    let mut n = node(WORLD);
    assert!(n.install_linepack(TRIP.replace("220", "221").as_bytes(), pin).is_err());
    let broken = TRIP.replace("place suction", "place outlet");
    assert!(n.install_linepack(broken.as_bytes(), hash(broken.as_bytes())).unwrap_err().contains("two places are called outlet"));
    n.install_linepack(TRIP.as_bytes(), pin).unwrap();
    assert!(n.install_linepack(TRIP.as_bytes(), pin).is_err(), "one network to a node");
    let r = ask(&mut n, ServiceRoleCap::PublicRead, "linepack.solve.run", &[]);
    assert_eq!(r.exit, ExitCode::Authorization);
    assert!(!r.envelope.data().contains_key("swing_kg"));
}

struct Daemon(Child);
impl Drop for Daemon {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// The parts of JSON Schema these schemas use. Unlike JSON Schema, a field the schema does not describe fails.
fn conforms(root: &J, schema: &J, v: &J, path: &str) {
    if let Some(name) = schema.get("$ref").and_then(J::as_str) {
        let key = name.strip_prefix("#/$defs/").unwrap();
        return conforms(root, root.get("$defs").unwrap().get(key).unwrap(), v, path);
    }
    if let Some(want) = schema.get("const") {
        return assert_eq!(v, want, "{path}");
    }
    let is = |kind: &str| match (kind, v) {
        ("null", J::Null) | ("boolean", J::Bool(_)) | ("string", J::String(_)) | ("array", J::Array(_)) | ("object", J::Object(_)) => true,
        ("number", J::Number(n)) => n.parse::<f64>().is_ok_and(f64::is_finite),
        ("integer", J::Number(n)) => n.parse::<u64>().is_ok(),
        _ => false,
    };
    let typed = match schema.get("type").unwrap() {
        J::Array(kinds) => kinds.iter().filter_map(J::as_str).any(is),
        one => is(one.as_str().unwrap()),
    };
    assert!(typed, "{path} is {v:?}");
    match v {
        J::Array(rows) => {
            if let Some(J::Number(most)) = schema.get("maxItems") {
                assert!(rows.len() <= most.parse().unwrap(), "{path} has {} items", rows.len());
            }
            rows.iter().enumerate().for_each(|(i, row)| conforms(root, schema.get("items").unwrap(), row, &format!("{path}/{i}")));
        }
        J::Object(map) => {
            let Some(J::Array(keys)) = schema.get("required") else { panic!("{path} requires nothing") };
            for k in keys {
                assert!(map.contains_key(k.as_str().unwrap()), "{path} lacks {k:?}");
            }
            for (k, field) in map {
                let here = format!("{path}/{k}");
                conforms(root, schema.get("properties").unwrap().get(k).expect(&here), field, &here);
            }
        }
        _ => {}
    }
}

fn run(cli: &Path, dir: &Path, words: &[String]) -> (Option<i32>, Envelope) {
    let mut command = Command::new(cli);
    command.args(words).arg("--socket").arg(dir.join("s")).arg("--credential-file").arg(dir.join("cred.json"));
    if !words.iter().any(|w| w == "--json") {
        command.arg("--json");
    }
    let out = command.output().unwrap();
    let shown = format!("{words:?}\n{}\n{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    let envelope = validate_ndjson(&out.stdout).expect(&shown);
    (out.status.code(), envelope)
}

#[test]
fn every_installed_example_runs_through_the_cli_and_matches_its_schema() {
    let fplined = Path::new(env!("CARGO_BIN_EXE_fplined"));
    let cli = std::env::var_os("FPLINE_BIN").map(PathBuf::from).unwrap_or_else(|| fplined.with_file_name("fpline"));
    assert!(cli.is_file(), "supply same-candidate FPLINE_BIN");
    let dir = directory("cli");
    let network = dir.join("trip-line.net");
    fs::write(&network, TRIP).unwrap();
    let mut daemon = Daemon(
        Command::new(fplined)
            .args(["--role", "daemon", "--simulation-world", WORLD])
            .arg("--data-dir")
            .arg(dir.join("data"))
            .arg("--socket")
            .arg(dir.join("s"))
            .arg("--credential-out")
            .arg(dir.join("cred.json"))
            .arg("--linepack-network")
            .arg(&network)
            .arg(hash(TRIP.as_bytes()).to_hex())
            .stdout(Stdio::null())
            .stderr(fs::File::create(dir.join("daemon.log")).unwrap())
            .spawn()
            .unwrap(),
    );
    let log = || fs::read_to_string(dir.join("daemon.log")).unwrap();
    let deadline = Instant::now() + Duration::from_secs(60);
    while !dir.join("s").exists() {
        assert!(daemon.0.try_wait().unwrap().is_none(), "{}", log());
        assert!(Instant::now() < deadline, "no socket: {}", log());
        std::thread::sleep(Duration::from_millis(25));
    }

    let schemas = json::parse(OUTPUTS).unwrap();
    let registry = Registry::load("offline-verbs.toml", VERBS).unwrap();
    let Rows::Verbs(rows) = registry.rows() else { panic!("verb rows") };
    let mut seen = Vec::new();
    for row in rows.iter().filter(|r| r.id.starts_with("linepack.")) {
        for example in &row.examples {
            let (code, envelope) = run(&cli, &dir, &example.argv[1..]);
            assert_eq!(code, Some(0), "{:?}: {:?}", example.argv, envelope.refusal());
            assert_eq!(envelope.verb(), row.id);
            let schema = schemas.get(&row.id).unwrap();
            conforms(schema, schema, &J::Object(envelope.data().clone()), &row.id);
        }
        seen.push(row.id.as_str());
    }
    seen.sort_unstable();
    let all = ["capacity.run", "contract.explain", "inventory.get", "solve.run", "surge.check", "whatif.run"].map(|v| format!("linepack.{v}"));
    assert_eq!(seen, all);

    let words = ["linepack", "capacity", "run", "--place", "nowhere"].map(str::to_owned);
    let (code, envelope) = run(&cli, &dir, &words);
    assert_eq!((code, envelope.refusal().unwrap().code()), (Some(3), 201));
}
