//! Explicit CELL-MEAS reader bindings for offline synthetic period observations.
use super::*;
use fpline_claim::DisclosurePolicy;
use crate::ProverReadConfig;

pub(super) fn load(
    value: &JsonValue, world: &WorldId, policy: &DisclosurePolicy,
) -> Result<Option<ProverReadConfig>> {
    let mut readers = BTreeMap::new();
    for value in array(value, MAX_READERS)? {
        keys(value, &["principal", "scope", "purpose", "usage"])?;
        let principal = id(get(value, "principal")?)?;
        let reader = FilingReader {
            scope: scope(get(value, "scope")?, world)?,
            purpose: id(get(value, "purpose")?)?,
            usage: policy::usage(get(value, "usage")?)?,
        };
        if readers.insert(principal, reader).is_some() {
            return Err(bad("duplicate Prover reader principal"));
        }
    }
    if readers.is_empty() { return Ok(None); }
    let registry = fpline_registry::Registry::load(
        "registries/tolerances.toml", include_str!("../../../../registries/tolerances.toml"),
    ).map_err(|_| bad("the installed Prover tolerance registry is unavailable"))?;
    ProverReadConfig::new(registry, policy.clone(), readers).map(Some).map_err(bad)
}
