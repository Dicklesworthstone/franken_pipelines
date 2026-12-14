//! Bind the evaluator to the embedded registry and render the same evidence
//! for a preview, the immutable CI record and a replay of its ledger prefix.

use std::collections::BTreeMap;

use fpline_core::Digest;
use fpline_envelope::JsonValue;
use fpline_ratebase::gate_rb01::{GateRb01Error, GateRb01Stage, GateRb01Verdict};
use fpline_registry::canonical::CanonicalGates;

pub(super) fn validate_bindings() -> Result<(), GateRb01Error> {
    let rows = CanonicalGates::embedded().ratebase_children();
    if rows.len() != GateRb01Stage::ALL.len()
        || GateRb01Stage::ALL.iter().zip(rows).any(|(slot, row)| {
            slot.stage_key() != row.slot
                || slot.child_gate_and_stage() != (row.gate_id.as_str(), row.stage.as_str())
                || slot.producer_bead() != row.producer
                || slot.class_token() != row.acceptance_class
        })
    {
        return Err(GateRb01Error::InvalidCut(
            "Ratebase gate bindings differ from the registry",
        ));
    }
    Ok(())
}

pub(super) fn threshold(slot: GateRb01Stage) -> Option<Digest> {
    CanonicalGates::embedded()
        .ratebase_children()
        .iter()
        .find(|row| row.slot == slot.stage_key())
        .map(|row| row.threshold_row_digest)
}

fn digest(value: Option<Digest>) -> JsonValue {
    value.map_or(JsonValue::Null, |d| JsonValue::string(d.to_hex()))
}

pub(super) fn evidence(v: &GateRb01Verdict) -> BTreeMap<String, JsonValue> {
    let mut blocking = Vec::new();
    let mut reports = Vec::new();
    for slot in GateRb01Stage::ALL {
        let (gate, stage) = slot.child_gate_and_stage();
        let mut row = BTreeMap::from([
            ("stage_key".into(), JsonValue::string(slot.stage_key())),
            ("child_gate".into(), JsonValue::string(gate)),
            ("child_stage".into(), JsonValue::string(stage)),
            ("producer".into(), JsonValue::string(slot.producer_bead())),
            ("class".into(), JsonValue::string(slot.class_token())),
            ("subject".into(), JsonValue::string(&v.cut.subject)),
            (
                "threshold_row".into(),
                JsonValue::string(format!("gate_row:{gate}")),
            ),
            ("threshold_row_digest".into(), digest(threshold(slot))),
        ]);
        let (id, witness, outcome, reason, dest) = if slot.is_blocking() {
            let ev = &v.blocking_stages[&slot];
            row.insert("eligible".into(), JsonValue::Bool(ev.eligible));
            row.insert(
                "domain_failure_reason".into(),
                ev.domain_failure_reason
                    .as_deref()
                    .map_or(JsonValue::Null, JsonValue::string),
            );
            (
                ev.selected_record_id.as_deref(),
                ev.selected_record_digest,
                ev.outcome,
                ev.missing_reason,
                &mut blocking,
            )
        } else {
            let rep = &v.report_stages[&slot];
            row.insert("attendance_met".into(), JsonValue::Bool(rep.attendance_met));
            row.insert(
                "downstream_claim_allowed".into(),
                JsonValue::Bool(rep.downstream_claim_allowed),
            );
            (
                rep.selected_record_id.as_deref(),
                rep.selected_record_digest,
                rep.outcome,
                rep.missing_reason,
                &mut reports,
            )
        };
        row.insert(
            "selected_record_id".into(),
            id.map_or(JsonValue::Null, JsonValue::string),
        );
        row.insert("selected_record_digest".into(), digest(witness));
        row.insert(
            "outcome".into(),
            outcome.map_or(JsonValue::Null, |o| JsonValue::string(o.as_str())),
        );
        row.insert(
            "missing_reason".into(),
            reason.map_or(JsonValue::Null, |r| JsonValue::string(r.as_str())),
        );
        dest.push(JsonValue::Object(row));
    }
    let stop = v.stop_request.as_ref().map_or(JsonValue::Null, |sr| {
        JsonValue::Object(BTreeMap::from([
            ("gate_id".into(), JsonValue::string(sr.gate_id)),
            (
                "failing_stages".into(),
                JsonValue::Array(sr.failing_stages.iter().map(|s| JsonValue::string(*s)).collect()),
            ),
            (
                "failing_children".into(),
                JsonValue::Array(
                    v.blocking_stages
                        .values()
                        .filter(|ev| sr.failing_stages.contains(&ev.stage_key))
                        .filter_map(|ev| ev.selected_record_id.as_deref().map(JsonValue::string))
                        .collect(),
                ),
            ),
            (
                "ka_rb_01_fix_cycle".into(),
                JsonValue::unsigned(sr.ka_rb_01_fix_cycle),
            ),
            (
                "b5_t0_spine_diagnosis".into(),
                sr.b5_t0_spine_diagnosis
                    .map_or(JsonValue::Null, JsonValue::string),
            ),
        ]))
    });
    BTreeMap::from([
        ("disposition".into(), JsonValue::string(v.disposition.as_str())),
        (
            "acceptance_permitted".into(),
            JsonValue::Bool(v.acceptance_permitted),
        ),
        ("subject".into(), JsonValue::string(&v.cut.subject)),
        ("scope".into(), JsonValue::string(&v.cut.scope)),
        (
            "bd_107_report_attendance_met".into(),
            JsonValue::Bool(v.bd_107_report_attendance_met),
        ),
        (
            "staff_comparable_gas_claim_allowed".into(),
            JsonValue::Bool(v.staff_comparable_gas_claim_allowed),
        ),
        (
            "independent_lineage_claim_allowed".into(),
            JsonValue::Bool(v.independent_lineage_claim_allowed),
        ),
        ("blocking_stages".into(), JsonValue::Array(blocking)),
        ("report_stages".into(), JsonValue::Array(reports)),
        ("stop_request".into(), stop),
    ])
}

#[test]
fn registry_matches_each_typed_slot() {
    validate_bindings().expect("GATE-RB-01 registry and evaluator must agree");
}
