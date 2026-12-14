use fpline_core::hash::{Digest, hash};
use fpline_units::Rational;

use super::model::*;

fn count(out: &mut Vec<u8>, value: usize) {
    out.extend_from_slice(&u64::try_from(value).expect("bounded wire length").to_le_bytes());
}
fn text(out: &mut Vec<u8>, value: &str) { count(out, value.len()); out.extend_from_slice(value.as_bytes()); }
fn digest(out: &mut Vec<u8>, value: Digest) { out.extend_from_slice(value.as_bytes()); }
fn rational(out: &mut Vec<u8>, value: Rational) {
    out.extend_from_slice(&value.numerator().to_le_bytes());
    out.extend_from_slice(&value.denominator().to_le_bytes());
}
fn option<T>(out: &mut Vec<u8>, value: Option<T>, write: impl FnOnce(&mut Vec<u8>, T)) {
    out.push(u8::from(value.is_some()));
    if let Some(value) = value { write(out, value); }
}
pub(super) fn station(out: &mut Vec<u8>, value: &StationIdentity) {
    count(out, value.dimensions().len());
    for dimension in value.dimensions() {
        text(out, &dimension.container); text(out, &dimension.axis.to_clark());
        match &dimension.member {
            StationMember::Explicit(member) => { out.push(0); text(out, &member.to_clark()); }
            StationMember::Typed { domain, text: value } => {
                out.push(1); text(out, &domain.to_clark()); text(out, value);
            }
        }
    }
}
fn source(out: &mut Vec<u8>, value: &Form2Source) {
    text(out, &value.world.to_string());
    text(out, &value.record_id); digest(out, value.digest); digest(out, value.anchor_digest);
    for value in [&value.vintage, &value.form, &value.respondent_cid] { text(out, value); }
    out.extend_from_slice(&value.form_year.to_le_bytes());
    out.extend_from_slice(&value.period.start().unix_seconds().to_le_bytes());
    out.extend_from_slice(&value.period.end().unix_seconds().to_le_bytes());
    text(out, &value.concept.to_clark()); text(out, &value.unit);
    option(out, value.basis.as_deref(), text); text(out, &value.locator);
}

pub(super) fn snapshot_bytes(value: &Form2Snapshot) -> Vec<u8> {
    let mut out = b"fpline.stamp.form2.snapshot/1\0".to_vec();
    text(&mut out, &value.world.to_string());
    text(&mut out, &value.anchor_id); digest(&mut out, value.anchor_digest);
    text(&mut out, &value.respondent_cid); out.extend_from_slice(&value.form_year.to_le_bytes());
    text(&mut out, &value.vintage);
    out.extend_from_slice(&value.period.start().unix_seconds().to_le_bytes());
    out.extend_from_slice(&value.period.end().unix_seconds().to_le_bytes());
    option(&mut out, value.shadow_books, digest);
    count(&mut out, value.stations.len());
    for member in &value.stations { station(&mut out, member); }
    count(&mut out, value.observations.len());
    for observation in value.observations.values() {
        text(&mut out, &observation.concept_id);
        option(&mut out, observation.station.as_ref(), station);
        source(&mut out, &observation.source);
        match &observation.value {
            Form2Value::Quantity(value) => { out.push(0); rational(&mut out, *value); }
            Form2Value::Duration(value) => { out.push(1); text(&mut out, value); }
        }
    }
    count(&mut out, value.subtotals.len());
    for proof in &value.subtotals {
        station(&mut out, &proof.subtotal); source(&mut out, &proof.source);
        count(&mut out, proof.members.len());
        for member in &proof.members { station(&mut out, member); }
    }
    out
}

pub(super) fn rules_digest(value: &Form2Rules) -> Digest {
    let mut out = b"fpline.stamp.form2.rules/1\0".to_vec();
    out.extend_from_slice(&value.form_year.to_le_bytes());
    out.extend_from_slice(&value.concept_map_sha256);
    out.extend_from_slice(&value.calculation_sha256);
    text(&mut out, &value.rule_source);
    let mut calculations: Vec<_> = value.calculations.iter().collect();
    calculations.sort_by(|a, b| a.id.cmp(&b.id));
    count(&mut out, calculations.len());
    for calculation in calculations {
        text(&mut out, &calculation.id); text(&mut out, &calculation.target);
        let mut terms: Vec<_> = calculation.terms.iter().collect();
        terms.sort_by(|a, b| a.0.cmp(&b.0));
        count(&mut out, terms.len());
        for (entry, weight) in terms { text(&mut out, entry); rational(&mut out, *weight); }
    }
    for id in [&value.gas_fuel_entry, &value.station_fuel_entry, &value.station_hours_entry] { text(&mut out, id); }
    hash(&out)
}

impl Form2DraftEvidence {
    /// Appended only to Form 2 drafts, preserving the Page 700 v1 byte contract.
    pub(crate) fn encode(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(b"fpline.stamp.form2.evidence/1\0");
        text(out, &self.world.to_string());
        text(out, &self.anchor_id); digest(out, self.anchor_digest);
        digest(out, self.snapshot_digest); digest(out, self.rules_digest);
        option(out, self.shadow_books, digest); text(out, &self.rounding);
        text(out, &self.renderer_version);
        count(out, self.lines.len());
        for line in &self.lines {
            text(out, &line.line_key); text(out, &line.concept_id);
            option(out, line.station.as_ref(), station);
            option(out, line.exact_value, rational); text(out, &line.rendered_value);
            option(out, line.source.as_ref(), source);
        }
        option(out, self.station_hours_sum, rational); option(out, self.station_fuel_sum, rational);
    }
}
