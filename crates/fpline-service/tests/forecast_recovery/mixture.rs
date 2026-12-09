//! Registration, mixed-measure scoring and private opening recovery through the real daemon.
use super::*;

const MIXED: &str = r#"[["atom","0","3"],["gaussian","2","1","7"]]"#;
const CONTINUOUS: &str = r#"[["gaussian","-2","0.5","1"],["gaussian","3","1.25","3"]]"#;

fn mixture_args(rows: &str, atoms: Option<&str>) -> BTreeMap<String, JsonValue> {
    let mut args = registration_args("discrete");
    args.insert("law_kind".into(), JsonValue::string("mixture"));
    args.insert("law_points".into(), json::parse(rows.as_bytes()).unwrap());
    if let Some(atoms) = atoms {
        args.insert("measure_atoms".into(), json::parse(atoms.as_bytes()).unwrap());
    }
    args
}

fn register_mixture(
    node: &mut ServiceNode, who: &SessionCredential, rows: &str, atoms: &str,
) -> (String, String) {
    let reply = call(node, who, "forecast.register", mixture_args(rows, Some(atoms)));
    assert_eq!(reply.exit, ExitCode::Ok, "{}", reply.human);
    let data = reply.envelope.data();
    (data["registration_id"].as_str().unwrap().into(), data["commitment_digest"].as_str().unwrap().into())
}

fn show(node: &mut ServiceNode, who: &SessionCredential, id: &str) -> ServiceReply {
    let reply = call(node, who, "forecast.show", BTreeMap::from([
        ("registration_id".into(), JsonValue::string(id)),
    ]));
    assert_eq!(reply.exit, ExitCode::Ok, "{}", reply.human);
    reply
}

// The service displays losses to twelve decimals. These independently evaluated
// absolute-moment and log-density references also drive the kernel's full-precision tests.
fn rendered_reference(case: &str) -> String {
    let value: f64 = include_str!("../../../fpline-forecast/fixtures/mixture_oracles.tsv").lines()
        .filter_map(|line| line.split_once('\t')).find(|(name, _)| *name == case)
        .expect("independent mixture reference").1.parse().unwrap();
    format!("{value:.12}")
}

#[test]
fn atom_mass_continuous_density_and_zero_mass_replay_from_the_frozen_measure() {
    let dir = scratch("mixture-replay");
    let mut node = open(&dir).unwrap();
    let who = owner(&mut node);
    let mut verified = Vec::new();
    for (rows, atoms, y, crps, log) in [
        (MIXED, r#"["0"]"#, "0", "zero_crps_0", Some("zero_log_0")),
        (MIXED, r#"["0"]"#, "2", "zero_crps_2", Some("zero_log_2")),
        (MIXED, r#"["0","2"]"#, "2", "zero_crps_2", None),
        (CONTINUOUS, "[]", "1", "continuous_crps_1", Some("continuous_log_1")),
    ] {
        let (id, commitment) = register_mixture(&mut node, &who, rows, atoms);
        let mut args = resolution_args(&id, &commitment, false);
        args.insert("outcome_value".into(), JsonValue::string(y));
        let reply = call(&mut node, &who, "forecast.resolve", args);
        assert_eq!(reply.exit, ExitCode::Ok, "{}", reply.human);
        let data = reply.envelope.data();
        assert_eq!(data["rule"].as_str(), Some("Crps"));
        assert_eq!(data["primary_loss"], JsonValue::string(rendered_reference(crps)));
        let expected_log = log.map_or_else(|| "+inf".to_owned(), rendered_reference);
        assert_eq!(data["log_loss"], JsonValue::string(expected_log));

        let reading = show(&mut node, &who, &id);
        let private = reading.envelope.data();
        let law = private["registration"].get("law").unwrap();
        assert_eq!(law.get("kind").and_then(JsonValue::as_str), Some("mixture"));
        assert_eq!(law.get("law_points"), Some(&json::parse(rows.as_bytes()).unwrap()));
        assert_eq!(law.get("measure_atoms"), Some(&json::parse(atoms.as_bytes()).unwrap()));
        assert_eq!(private["original_resolution"].get("resolution_digest"), data.get("resolution_digest"));
        verified.push((id, private["opening"].clone(), private["original_resolution"].clone()));
    }

    drop(node);
    let mut node = open(&dir).expect("decode every bit-exact component and measure");
    let who = owner(&mut node);
    for (id, opening, original) in verified {
        let reading = show(&mut node, &who, &id);
        assert_eq!(reading.envelope.data()["opening"], opening);
        assert_eq!(reading.envelope.data()["original_resolution"], original);
    }
}

#[test]
fn changing_only_the_dominating_measure_invalidates_a_private_opening() {
    let dir = scratch("mixture-measure-substitution");
    let mut node = open(&dir).unwrap();
    let who = owner(&mut node);
    let (original, _) = register_mixture(&mut node, &who, MIXED, r#"["0"]"#);
    let (other, _) = register_mixture(&mut node, &who, MIXED, r#"["0","2"]"#);
    drop(node);
    edit_vault(&dir, |entries| {
        let new_law = entries.iter().find(|v| v.get("registration_id").and_then(JsonValue::as_str) == Some(other.as_str()))
            .unwrap().get("law").unwrap().clone();
        let entry = entries.iter_mut().find(|v| v.get("registration_id").and_then(JsonValue::as_str) == Some(original.as_str())).unwrap();
        let JsonValue::Object(fields) = entry else { panic!("vault entry") };
        assert_ne!(fields.get("law"), Some(&new_law));
        fields.insert("law".into(), new_law);
    });
    assert!(open(&dir).is_err(), "altered measure opened a different commitment");
}

#[test]
fn malformed_components_and_incomplete_reference_measures_leave_no_writes() {
    let dir = scratch("mixture-invalid");
    let mut node = open(&dir).unwrap();
    let who = owner(&mut node);
    register_mixture(&mut node, &who, MIXED, r#"["0"]"#);
    let head = node.ledger().head(ContextId::CellFcst);
    let path = dir.join("ops/forecast_vault.json");
    let original = fs::read(&path).unwrap();
    for (rows, atoms) in [
        (MIXED, None),
        (MIXED, Some("[]")),
        (MIXED, Some(r#"["1","0"]"#)),
        (MIXED, Some(r#"["0","0"]"#)),
        (MIXED, Some("[0]")),
        (MIXED, Some("{}")),
        (r#"[["gaussian","0","0","1"]]"#, Some("[]")),
        (r#"[["gaussian","0","1"]]"#, Some("[]")),
        (r#"[["atom","0","0"]]"#, Some(r#"["0"]"#)),
        (r#"[["atom",0,"1"]]"#, Some(r#"["0"]"#)),
        (r#"[["unknown","0","1"]]"#, Some("[]")),
    ] {
        let reply = call(&mut node, &who, "forecast.register", mixture_args(rows, atoms));
        assert_ne!(reply.exit, ExitCode::Ok, "accepted {rows} with {atoms:?}");
    }
    let mut scalar = registration_args("gaussian");
    scalar.insert("measure_atoms".into(), JsonValue::Array(vec![]));
    assert_ne!(call(&mut node, &who, "forecast.register", scalar).exit, ExitCode::Ok);
    assert_eq!(node.ledger().head(ContextId::CellFcst), head);
    assert_eq!(fs::read(path).unwrap(), original);
}
