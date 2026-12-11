//! Codec for a registered mixture and its common log-score measure.
use std::collections::BTreeMap;

use fpline_core::CanonicalF64;
use fpline_envelope::JsonValue;
use fpline_forecast::{
    DominatingMeasure, Gaussian, GaussianMixture, MixtureComponent, PositiveWeight, QuantitySpace,
    RegisteredLaw, TargetScale, TargetValue, ledger::RegisteredMixture,
};

use super::forecast_record::PointEncoding;

pub(super) fn read(
    space: QuantitySpace, rows: Option<&JsonValue>, measure_atoms: Option<&JsonValue>,
    encoding: PointEncoding,
) -> Result<RegisteredLaw, String> {
    let Some(JsonValue::Array(rows)) = rows else {
        return Err("a mixture requires law_points with tagged component rows".into());
    };
    if rows.is_empty() || rows.len() > GaussianMixture::MAX_COMPONENTS {
        return Err(format!("a mixture requires 1 to {} components", GaussianMixture::MAX_COMPONENTS));
    }
    let Some(JsonValue::Array(atoms)) = measure_atoms else {
        return Err("a mixture requires an explicit measure_atoms array, possibly empty".into());
    };
    if atoms.len() > 4096 {
        return Err("the common mixture measure accepts at most 4096 atoms".into());
    }
    let target = |entry: &JsonValue| -> Result<TargetValue, String> {
        Ok(TargetValue::new(space.clone(), encoding.parse(entry)?))
    };
    let mut components = Vec::with_capacity(rows.len());
    let mut weights = Vec::with_capacity(rows.len());
    for row in rows {
        let JsonValue::Array(fields) = row else { return Err("mixture component must be an array".into()); };
        let (component, weight) = match fields.as_slice() {
            [kind, coordinate, weight] if kind.as_str() == Some("atom") => {
                (MixtureComponent::Atom(target(coordinate)?), weight)
            }
            [kind, mean, deviation, weight] if kind.as_str() == Some("gaussian") => {
                let scale = TargetScale::new(target(deviation)?).map_err(|e| e.to_string())?;
                let gaussian = Gaussian::new(target(mean)?, scale).map_err(|e| e.to_string())?;
                (MixtureComponent::Gaussian(gaussian), weight)
            }
            _ => return Err("expected [atom, coordinate, weight] or [gaussian, mean, std_dev, weight]".into()),
        };
        components.push(component);
        weights.push(PositiveWeight::new(encoding.parse(weight)?).map_err(|e| e.to_string())?);
    }
    let support = atoms.iter().map(target).collect::<Result<Vec<_>, _>>()?;
    let measure = DominatingMeasure::lebesgue_with_atoms(space, support).map_err(|e| e.to_string())?;
    let law = GaussianMixture::new(components, weights).map_err(|e| e.to_string())?;
    RegisteredMixture::new(law, measure).map(RegisteredLaw::GaussianMixture).map_err(|e| e.to_string())
}

pub(super) fn data(mixture: &RegisteredMixture) -> BTreeMap<String, JsonValue> {
    let law = mixture.law();
    let rows = |encode: fn(CanonicalF64) -> JsonValue| {
        let values = law.components().iter().zip(law.weights()).map(|(component, weight)| {
            let row = match component {
                MixtureComponent::Atom(coordinate) => vec![
                    JsonValue::string("atom"), encode(coordinate.value()), encode(weight.value()),
                ],
                MixtureComponent::Gaussian(gaussian) => vec![
                    JsonValue::string("gaussian"), encode(gaussian.mean().value()),
                    encode(gaussian.standard_deviation().target().value()), encode(weight.value()),
                ],
            };
            JsonValue::Array(row)
        }).collect();
        JsonValue::Array(values)
    };
    let atoms = |encode: fn(CanonicalF64) -> JsonValue| {
        JsonValue::Array(mixture.measure().atom_support().unwrap_or(&[]).iter()
            .map(|x| encode(x.value())).collect())
    };
    let decimal = |x: CanonicalF64| JsonValue::string(x.get().to_string());
    let bits = |x: CanonicalF64| JsonValue::string(x.to_bits().to_string());
    BTreeMap::from([
        ("kind".into(), JsonValue::string("mixture")),
        ("quantity".into(), JsonValue::string(law.quantity_space().quantity())),
        ("unit".into(), JsonValue::string(law.quantity_space().unit())),
        ("law_points".into(), rows(decimal)),
        ("point_bits".into(), rows(bits)),
        ("measure_atoms".into(), atoms(decimal)),
        ("measure_atom_bits".into(), atoms(bits)),
    ])
}
