use super::*;
use fpline_claim::filing_calculation::hash;
use fpline_money::{BasisDefinition, LiqBasis};

fn text(out: &mut Vec<u8>, value: &str) {
    out.extend_from_slice(&(value.len() as u64).to_le_bytes());
    out.extend_from_slice(value.as_bytes());
}
fn implementation() -> Digest {
    let mut out = b"fpline.rollover-implementation/1\0".to_vec();
    out.extend_from_slice(hash(include_bytes!("../rollover.rs")).as_bytes());
    out.extend_from_slice(hash(include_bytes!("identity.rs")).as_bytes());
    hash(&out)
}
pub(super) fn basis(basis: &SelectedMovementBasis) -> Digest {
    let mut out = b"fpline.rollover-basis/1\0".to_vec();
    out.extend_from_slice(basis.handoff.fingerprint().as_bytes());
    let mut selections: Vec<_> = basis.sources.iter().map(LegalIntervalSelection::fingerprint).collect();
    selections.sort();
    out.extend_from_slice(&(selections.len() as u64).to_le_bytes());
    for digest in selections { out.extend_from_slice(digest.as_bytes()); }
    hash(&out)
}
pub(super) fn price(price: &SelectedTariffPrice) -> Digest {
    // Called only after the movement owner's read_price has validated USD and a
    // liquid barrel denominator. Keep the entire admitted denominator identity.
    let mut out = b"fpline.rollover-price/1\0".to_vec();
    out.extend_from_slice(price.selection.fingerprint().as_bytes());
    text(&mut out, price.schedule.as_str()); text(&mut out, price.component.as_str());
    text(&mut out, price.denominator.id().as_str());
    text(&mut out, price.denominator.unit().symbol());
    out.push(match price.denominator.definition() {
        BasisDefinition::Liquid(LiqBasis::Gsv60F) => 0,
        BasisDefinition::Liquid(LiqBasis::Nsv60F) => 1,
        BasisDefinition::Liquid(LiqBasis::Gsv15C) => 2,
        BasisDefinition::Liquid(LiqBasis::Nsv15C) => 3,
        BasisDefinition::Liquid(LiqBasis::Observed) => 4,
        _ => 255, // Unreachable for validated price inputs.
    });
    text(&mut out, price.denominator.source().reference());
    out.extend_from_slice(price.denominator.source().digest().as_bytes());
    hash(&out)
}
pub(super) fn anchor(anchor: &RolloverAnchor) -> Digest {
    let mut out = b"fpline.rollover-anchor/1\0".to_vec();
    out.extend_from_slice(basis(&anchor.basis).as_bytes());
    out.extend_from_slice(price(&anchor.prior_ceiling).as_bytes());
    out.extend_from_slice(price(&anchor.filed_rate).as_bytes());
    hash(&out)
}
pub(super) fn inventory(spec: &RolloverInventorySpec, admission: Digest) -> Digest {
    let mut out = b"fpline.rollover-inventory/1\0".to_vec();
    out.extend_from_slice(implementation().as_bytes());
    text(&mut out, spec.population.as_str()); text(&mut out, &spec.world.to_string());
    text(&mut out, spec.carrier.as_str());
    out.extend_from_slice(&spec.index_year.to_le_bytes());
    out.extend_from_slice(&spec.reporting_utc_offset_seconds.to_le_bytes());
    text(&mut out, spec.cut.anchor().as_str());
    out.extend_from_slice(&spec.cut.sequence().to_le_bytes());
    out.extend_from_slice(&spec.cut.at().unix_seconds().to_le_bytes());
    out.extend_from_slice(admission.as_bytes());
    out.extend_from_slice(spec.sender.digest().as_bytes());
    let mut rows: Vec<_> = spec.anchors.iter().map(anchor).collect();
    rows.sort();
    out.extend_from_slice(&(rows.len() as u64).to_le_bytes());
    for row in rows { out.extend_from_slice(row.as_bytes()); }
    out.extend_from_slice(b"declared-inventory-only\0internal\0screen-only\0");
    hash(&out)
}
pub(super) fn reconciliation(inventory: Digest, assessments: &[MovementCeiling]) -> Digest {
    let mut out = b"fpline.rollover-reconciliation/1\0".to_vec();
    out.extend_from_slice(implementation().as_bytes());
    out.extend_from_slice(inventory.as_bytes());
    let mut movements: Vec<_> = assessments.iter()
        .map(|assessment| assessment.validated_view().fingerprint).collect();
    movements.sort();
    out.extend_from_slice(&(movements.len() as u64).to_le_bytes());
    for movement in movements { out.extend_from_slice(movement.as_bytes()); }
    out.extend_from_slice(b"declared-inventory-only\0internal\0screen-only\0");
    hash(&out)
}

