use std::collections::BTreeMap;

use fpline_envelope::{ExitCode, JsonValue, json};
use fpline_ledger::ContextId;
use fpline_service::FilingForecastMeasure;

use super::{hash, log, refused};
use super::metric_common::{MetricRig, alternate_energy_basis, changed_basis_source, dimensions};

#[test]
fn annual_revenue_volume_fuel_and_signed_filed_lauf_resolve_from_retained_xbrl() {
    for (measure, value, quantity, unit) in [
        (FilingForecastMeasure::Page700Revenue, "1234.56", "page700_revenue", "USD"),
        (FilingForecastMeasure::Page700BarrelMiles, "3456.75", "page700_barrel_miles", "bbl-mi"),
        (FilingForecastMeasure::Page520Fuel, "87.125", "page520_fuel", "Dth"),
        (FilingForecastMeasure::Page520FiledLauf, "-3.5", "page520_filed_lauf", "Dth"),
    ] {
        let (mut rig, registration) = MetricRig::prepare(measure);
        assert_eq!(registration.source.measure().quantity(), quantity);
        assert_eq!(registration.source.measure().unit(), unit);
        let attached = rig.attach_receipt(&registration);
        assert_eq!(attached.exit, ExitCode::Ok, "{quantity}: {}", attached.human);
        let source_cut = attached.envelope.anchor().unwrap().to_owned();
        let resolved = rig.resolve_source(&registration, &source_cut);
        assert_eq!(resolved.exit, ExitCode::Ok, "{quantity}: {}", resolved.human);
        assert_eq!(resolved.envelope.data()["source_resolved"], JsonValue::Bool(true));
        assert_eq!(resolved.envelope.data()["source_anchor"].as_str(), Some(source_cut.as_str()));
        let cut = resolved.envelope.anchor().unwrap().to_owned();
        let head = rig.node.ledger().head(ContextId::CellFcst);
        let batch = rig.node.ledger().batches_for(ContextId::CellFcst).last().unwrap();
        let resolution = batch.deltas.iter().find(|delta| delta.kind == "forecast.resolve").unwrap();
        let record = json::parse(&resolution.payload).unwrap();
        let outcome = record.get("outcome").unwrap();
        assert_eq!(outcome.get("quantity").and_then(JsonValue::as_str), Some(quantity));
        assert_eq!(outcome.get("unit").and_then(JsonValue::as_str), Some(unit));
        assert_eq!(outcome.get("value_bits"),
            Some(&JsonValue::string(value.parse::<f64>().unwrap().to_bits().to_string())));
        let verified = rig.verify(&registration, Some(&cut));
        assert_eq!(verified.exit, ExitCode::Ok, "{quantity}: {}", verified.human);
        assert_eq!(verified.envelope.data()["receipt_authentication"].as_str(), Some("independently_verified"));
        assert_eq!(verified.envelope.data()["counted_eligible"], JsonValue::Bool(true));
        assert_eq!(verified.envelope.data()["observation_source_digest"].as_str(),
            Some(hash(rig.xml.as_bytes()).to_hex().as_str()));
        assert_eq!(rig.node.ledger().head(ContextId::CellFcst), head);
        refused(&rig.verify(&registration, Some(&registration.before_source)));

        let replayed = rig.resolve_source(&registration, &source_cut);
        assert_eq!(replayed.exit, ExitCode::Ok, "{quantity}: {}", replayed.human);
        assert_eq!(replayed.envelope.data()["already_prepared"], JsonValue::Bool(true));
        assert_eq!(rig.node.ledger().head(ContextId::CellFcst), head);

        let mut rig = rig.reopen();
        refused(&rig.verify(&registration, Some(&cut)));
        rig.configure(registration.source.clone()).unwrap();
        log(&mut rig.node);
        let replayed = rig.verify(&registration, Some(&cut));
        assert_eq!(replayed.exit, ExitCode::Ok, "{quantity}: {}", replayed.human);
        assert_eq!(replayed.envelope.data(), verified.envelope.data());
        let replayed = rig.resolve_source(&registration, &source_cut);
        assert_eq!(replayed.exit, ExitCode::Ok, "{quantity}: {}", replayed.human);
        assert_eq!(replayed.envelope.data()["already_prepared"], JsonValue::Bool(true));
        assert_eq!(rig.node.ledger().head(ContextId::CellFcst), head);
        rig.revoke_source(registration.source.clone());
        refused(&rig.verify(&registration, Some(&cut)));
        refused(&rig.resolve_source(&registration, &source_cut));
        assert_eq!(rig.node.ledger().head(ContextId::CellFcst), head);
    }
}

#[test]
fn filed_lauf_never_resolves_from_the_receipts_minus_deliveries_residual() {
    // This same admitted filing reports receipts 1000, deliveries 900, and
    // signed filed LAUF -3.5. The 100 Dth residual is a different observation.
    let (mut rig, registration) = MetricRig::prepare(FilingForecastMeasure::Page520FiledLauf);
    let resolved = rig.resolve(&registration, "100");
    assert_eq!(resolved.exit, ExitCode::Ok, "{}", resolved.human);
    let head = rig.node.ledger().head(ContextId::CellFcst);
    refused(&rig.verify(&registration, None));
    assert_eq!(rig.node.ledger().head(ContextId::CellFcst), head);
}

#[test]
fn a_valid_receipt_cannot_change_the_registered_quantity_to_a_neighboring_line() {
    // Both USD lines exist in one source, and both Dth lines exist in another.
    // Their shared currency/unit and source digest do not make them interchangeable.
    for (source, law) in [
        (FilingForecastMeasure::Page700Revenue, FilingForecastMeasure::Page700Cos),
        (FilingForecastMeasure::Page520Fuel, FilingForecastMeasure::Page520FiledLauf),
    ] {
        let (mut rig, registration) = MetricRig::prepare_with(source, law, |_| {});
        let attached = rig.attach_receipt(&registration);
        assert_eq!(attached.exit, ExitCode::Ok, "{}", attached.human);
        let cut = attached.envelope.anchor().unwrap();
        let head = rig.node.ledger().head(ContextId::CellFcst);
        refused(&rig.resolve_source(&registration, cut));
        assert_eq!(rig.node.ledger().head(ContextId::CellFcst), head);
    }
}

#[test]
fn physical_forecasts_require_the_declared_basis_and_current_registry_interpretation() {
    for change_source_only in [false, true] {
        let (mut rig, registration) = MetricRig::prepare_with(
            FilingForecastMeasure::Page520Fuel, FilingForecastMeasure::Page520Fuel,
            |source| {
                let observation = source.observation.as_mut().unwrap();
                observation.basis = Some(if change_source_only {
                    changed_basis_source(observation.basis.as_ref().unwrap())
                } else { alternate_energy_basis() });
            },
        );
        let attached = rig.attach_receipt(&registration);
        assert_eq!(attached.exit, ExitCode::Ok, "{}", attached.human);
        let cut = attached.envelope.anchor().unwrap();
        let head = rig.node.ledger().head(ContextId::CellFcst);
        refused(&rig.resolve_source(&registration, cut));
        assert_eq!(rig.node.ledger().head(ContextId::CellFcst), head);
    }
}

#[test]
fn exact_dimensions_are_required_and_empty_dimensions_do_not_mean_any_system() {
    for (measure, declared_dimensions) in [
        (FilingForecastMeasure::Page520Fuel, BTreeMap::new()),
        (FilingForecastMeasure::Page520Fuel, dimensions("Other")),
        (FilingForecastMeasure::Page700Revenue, dimensions("Main")),
    ] {
        let (mut rig, registration) = MetricRig::prepare_with(measure, measure,
            |source| source.observation.as_mut().unwrap().dimensions = declared_dimensions);
        let attached = rig.attach_receipt(&registration);
        assert_eq!(attached.exit, ExitCode::Ok, "{}", attached.human);
        let cut = attached.envelope.anchor().unwrap();
        let head = rig.node.ledger().head(ContextId::CellFcst);
        refused(&rig.resolve_source(&registration, cut));
        assert_eq!(rig.node.ledger().head(ContextId::CellFcst), head);
    }
}

#[test]
fn a_matching_value_and_source_hash_cannot_fill_a_different_reporting_period() {
    let (mut rig, registration) = MetricRig::prepare_with(
        FilingForecastMeasure::Page700BarrelMiles, FilingForecastMeasure::Page700BarrelMiles,
        |source| source.target_start_unix_secs += 86_400,
    );
    let attached = rig.attach_receipt(&registration);
    assert_eq!(attached.exit, ExitCode::Ok, "{}", attached.human);
    let cut = attached.envelope.anchor().unwrap();
    let head = rig.node.ledger().head(ContextId::CellFcst);
    refused(&rig.resolve_source(&registration, cut));
    assert_eq!(rig.node.ledger().head(ContextId::CellFcst), head);
}

#[test]
fn source_policy_freezes_measure_dimension_and_full_basis_before_publication() {
    let (mut rig, registration) = MetricRig::prepare(FilingForecastMeasure::Page520Fuel);
    let original = registration.source.source_policy_digest();
    let mut changed = registration.source.clone();
    changed.observation.as_mut().unwrap().measure = FilingForecastMeasure::Page520FiledLauf;
    assert_ne!(changed.source_policy_digest(), original);
    let mut changed = registration.source.clone();
    changed.observation.as_mut().unwrap().dimensions = dimensions("Other");
    assert_ne!(changed.source_policy_digest(), original);
    let mut changed = registration.source.clone();
    let observation = changed.observation.as_mut().unwrap();
    observation.basis = Some(changed_basis_source(observation.basis.as_ref().unwrap()));
    assert_ne!(changed.source_policy_digest(), original);

    let resolved = rig.resolve(&registration, "87.125");
    assert_eq!(resolved.exit, ExitCode::Ok, "{}", resolved.human);
    rig.configure(changed).unwrap();
    refused(&rig.verify(&registration, None));
    rig.configure(registration.source.clone()).unwrap();
    assert_eq!(rig.verify(&registration, None).exit, ExitCode::Ok);
}

#[test]
fn incompatible_quantity_shapes_are_refused_when_installing_the_source_selector() {
    let (mut rig, registration) = MetricRig::prepare(FilingForecastMeasure::Page520Fuel);
    let mut missing_basis = registration.source.clone();
    missing_basis.observation.as_mut().unwrap().basis = None;
    assert!(rig.configure(missing_basis).is_err());

    let mut wrong_kind = registration.source.clone();
    wrong_kind.observation.as_mut().unwrap().measure = FilingForecastMeasure::Page700BarrelMiles;
    assert!(rig.configure(wrong_kind).is_err());

    let mut monetary_basis = registration.source.clone();
    monetary_basis.observation.as_mut().unwrap().measure = FilingForecastMeasure::Page700Revenue;
    assert!(rig.configure(monetary_basis).is_err());
}
