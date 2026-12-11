//! Strict source-only declarations for annual filing forecast verification.
use super::*;
use fpline_claim::{FilingDimensionValue, FilingExtraction, FilingQName, SourceSha256};
use fpline_core::BasisId;
use fpline_filing::mapping::MemberRole;
use fpline_units::Registry;
use crate::forecast_filing::{FilingForecastMeasure, FilingForecastObservation, FilingForecastSource};

pub(super) fn load(value: &JsonValue, readers: &BTreeMap<ScopeId, FilingReader>,
    registry: &Registry, typed_observations: bool)
    -> Result<Vec<FilingForecastSource>> {
    let mut sources = Vec::new();
    for row in array(value, MAX_READERS)? {
        let mut fields = vec!["reader", "question_id", "source_locator", "respondent_id",
            "target_start_unix_secs", "target_end_unix_secs", "parser", "mapping_sha256",
            "column", "member_role"];
        if typed_observations { fields.push("observation"); }
        keys(row, &fields)?;
        let reader = readers.get(&id(get(row, "reader")?)?)
            .ok_or_else(|| bad("forecast filing source references an unconfigured reader"))?;
        let parser = get(row, "parser")?;
        keys(parser, &["parser", "parser_version"])?;
        let source = FilingForecastSource {
            scope: reader.scope.clone(), question_id: text(get(row, "question_id")?)?.into(),
            source_locator: text(get(row, "source_locator")?)?.into(),
            respondent_id: id(get(row, "respondent_id")?)?,
            target_start_unix_secs: integer(get(row, "target_start_unix_secs")?)?,
            target_end_unix_secs: integer(get(row, "target_end_unix_secs")?)?,
            parser: FilingExtraction { parser: id(get(parser, "parser")?)?,
                parser_version: id(get(parser, "parser_version")?)? },
            mapping_sha256: SourceSha256::parse_hex(text(get(row, "mapping_sha256")?)?)
                .map_err(|_| bad("forecast filing mapping requires a canonical SHA-256 digest"))?,
            column: text(get(row, "column")?)?.into(),
            member_role: match text(get(row, "member_role")?)? {
                "reported" => MemberRole::Reported, "total" => MemberRole::Total,
                "member" if typed_observations => MemberRole::Member,
                _ => return Err(bad("forecast filing member role must match its schema and explicit dimensions")),
            },
            observation: if typed_observations {
                match get(row, "observation")? {
                    JsonValue::Null => None,
                    value => Some(observation(value, registry)?),
                }
            } else { None },
        };
        source.validate().map_err(bad)?;
        sources.push(source);
    }
    crate::forecast_filing::validate_sources(&sources, readers).map_err(bad)?;
    Ok(sources)
}

fn observation(value: &JsonValue, registry: &Registry) -> Result<FilingForecastObservation> {
    keys(value, &["measure", "basis", "dimensions"])?;
    let measure = match text(get(value, "measure")?)? {
        "page700_cos" => FilingForecastMeasure::Page700Cos,
        "page700_revenue" => FilingForecastMeasure::Page700Revenue,
        "page700_barrel_miles" => FilingForecastMeasure::Page700BarrelMiles,
        "page520_fuel" => FilingForecastMeasure::Page520Fuel,
        "page520_filed_lauf" => FilingForecastMeasure::Page520FiledLauf,
        _ => return Err(bad("unsupported annual filing forecast measure")),
    };
    let declared_basis = get(value, "basis")?;
    let basis = match measure.quantity_kind() {
        None if *declared_basis == JsonValue::Null => None,
        None => return Err(bad("a USD filing forecast measure cannot declare a physical basis")),
        Some(kind) => {
            let id = BasisId::parse(text(declared_basis)?)
                .map_err(|_| bad("forecast physical quantity requires a declared basis identity"))?;
            Some(registry.basis_for(kind, &id)
                .map_err(|_| bad("forecast physical basis is absent from its declared quantity registry"))?.clone())
        }
    };
    let mut dimensions = BTreeMap::new();
    for row in array(get(value, "dimensions")?, 256)? {
        keys(row, &["axis", "member"])?;
        let axis = name(get(row, "axis")?)?;
        let value = get(row, "member")?;
        let member = if let Some(explicit) = value.get("explicit") {
            keys(value, &["explicit"])?;
            FilingDimensionValue::Explicit(name(explicit)?)
        } else {
            keys(value, &["typed"])?;
            // Retain the admitted serialization byte for byte, including any
            // significant XML whitespace. It is not parsed or normalized here.
            let typed = get(value, "typed")?.as_str()
                .filter(|value| !value.trim().is_empty() && value.len() <= 4096)
                .ok_or_else(|| bad("forecast typed member requires its exact bounded serialization"))?;
            FilingDimensionValue::Typed(typed.into())
        };
        if dimensions.insert(axis, member).is_some() {
            return Err(bad("forecast filing observation repeats a dimension axis"));
        }
    }
    let observation = FilingForecastObservation { measure, basis, dimensions };
    observation.validate().map_err(bad)?;
    Ok(observation)
}

fn name(value: &JsonValue) -> Result<FilingQName> {
    keys(value, &["namespace", "local_name"])?;
    Ok(FilingQName {
        namespace: text(get(value, "namespace")?)?.into(),
        local_name: text(get(value, "local_name")?)?.into(),
    })
}
