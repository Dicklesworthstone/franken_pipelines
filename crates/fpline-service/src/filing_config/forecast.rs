//! Strict source-only declarations for calendar filing forecast verification.
use super::*;
use fpline_claim::{FilingDimensionValue, FilingExtraction, FilingQName, SourceSha256};
use fpline_core::BasisId;
use fpline_filing::mapping::MemberRole;
use fpline_units::Registry;
use crate::forecast_filing::{FilingForecastMeasure, FilingForecastObservation, FilingForecastSource,
    FilingForecastLaw, FilingForecastTarget, FilingSupport, score_name};

pub(super) fn load(value: &JsonValue, readers: &BTreeMap<ScopeId, FilingReader>,
    registry: &Registry, version: u8)
    -> Result<Vec<FilingForecastSource>> {
    let typed_observations = version >= 14;
    let mut sources = Vec::new();
    for row in array(value, MAX_READERS)? {
        let mut fields = vec!["reader", "question_id", "source_locator", "respondent_id",
            "target_start_unix_secs", "target_end_unix_secs", "parser", "mapping_sha256",
            "column", "member_role"];
        if typed_observations { fields.push("observation"); }
        if version >= 15 { fields.push("target"); }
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
            target: if version >= 15 {
                match get(row, "target")? {
                    JsonValue::Null => None,
                    value => Some(target(value)?),
                }
            } else { None },
        };
        source.validate().map_err(bad)?;
        sources.push(source);
    }
    crate::forecast_filing::validate_sources(&sources, readers).map_err(bad)?;
    Ok(sources)
}

fn target(value: &JsonValue) -> Result<FilingForecastTarget> {
    keys(value, &["concept", "page", "line", "support", "q1_equivalence_sha256", "schedule_digest",
        "law", "score_rule", "input_anchor", "information_cutoff_unix_secs", "time_policy"])?;
    let law = match text(get(value, "law")?)? {
        "gaussian" => FilingForecastLaw::Gaussian,
        "mixture" => FilingForecastLaw::Mixture,
        "discrete" => FilingForecastLaw::Discrete,
        "interval" => FilingForecastLaw::Interval,
        _ => return Err(bad("unsupported filing forecast law")),
    };
    if text(get(value, "score_rule")?)? != score_name(law.score_rule()) {
        return Err(bad("the filing forecast scoring rule must match the report law"));
    }
    let proof = get(value, "q1_equivalence_sha256")?;
    let support = match (text(get(value, "support")?)?, proof) {
        ("annual", JsonValue::Null) => FilingSupport::Annual,
        ("direct_quarter", JsonValue::Null) => FilingSupport::DirectQuarter,
        ("q1_ytd", _) => FilingSupport::Q1Ytd(SourceSha256::parse_hex(text(proof)?)
            .map_err(|_| bad("Q1 equivalence requires a canonical SHA-256 reference"))?),
        _ => return Err(bad("only Q1 YTD support takes an equivalence reference")),
    };
    Ok(FilingForecastTarget {
        concept: name(get(value, "concept")?)?,
        page: text(get(value, "page")?)?.into(),
        line: text(get(value, "line")?)?.into(),
        support,
        schedule_digest: digest(get(value, "schedule_digest")?)?,
        input_anchor: text(get(value, "input_anchor")?)?.into(),
        information_cutoff_unix_secs: integer(get(value, "information_cutoff_unix_secs")?)?,
        time_policy: digest(get(value, "time_policy")?)?,
        law,
    })
}

impl FilingForecastSource {
    /// Private target for calendar enrollment and independent opening replay.
    /// An annual legacy selector has no frozen schedule to export.
    pub fn calendar_card(&self) -> Option<JsonValue> {
        self.validate().ok()?;
        target_view(self, self.target.as_ref()?, self.observation.as_ref()?)
    }
}

fn target_view(source: &FilingForecastSource, target: &FilingForecastTarget,
    observation: &FilingForecastObservation) -> Option<JsonValue> {
    use fpline_claim::FilingForm;
    let form = match target.form(source.measure()) {
        FilingForm::Form2 => "2", FilingForm::Form6 => "6",
        FilingForm::Form3Q => "3-Q", FilingForm::Form6Q => "6-Q",
        _ => return None,
    };
    let proof = match target.support {
        FilingSupport::Q1Ytd(pin) => JsonValue::string(pin.to_hex()),
        _ => JsonValue::Null,
    };
    // A private calendar target card. No dates are inferred from the
    // registration attempt, the disclosure calendar or the service clock.
    Some(JsonValue::Object(BTreeMap::from([
        ("question_id".into(), JsonValue::string(&source.question_id)),
        ("respondent_id".into(), JsonValue::string(source.respondent_id.as_str())),
        ("route".into(), JsonValue::string(format!("{form}/{}", source.measure().quantity()))),
        ("quantity".into(), JsonValue::string(source.measure().quantity())),
        ("unit".into(), JsonValue::string(source.measure().unit())),
        ("start".into(), JsonValue::Number(source.target_start_unix_secs.to_string())),
        ("end".into(), JsonValue::Number(source.target_end_unix_secs.to_string())),
        ("vintage".into(), JsonValue::string("first_published")),
        ("cutoff".into(), JsonValue::Number(target.information_cutoff_unix_secs.to_string())),
        ("time_policy".into(), JsonValue::string(target.time_policy.to_hex())),
        ("source_policy".into(), JsonValue::string(source.source_policy_digest().to_hex())),
        ("source_locator".into(), JsonValue::string(&source.source_locator)),
        ("form".into(), JsonValue::string(form)),
        ("page".into(), JsonValue::string(&target.page)),
        ("line".into(), JsonValue::string(&target.line)),
        ("column".into(), JsonValue::string(&source.column)),
        ("mapping_sha256".into(), JsonValue::string(source.mapping_sha256.to_hex())),
        ("concept".into(), JsonValue::string(format!("{{{}}}{}", target.concept.namespace, target.concept.local_name))),
        ("context".into(), JsonValue::string(format!("blake3:{}", observation.context_digest().to_hex()))),
        ("support".into(), JsonValue::string(target.support.name())),
        ("q1_equivalence_proof".into(), proof),
        ("schedule_digest".into(), JsonValue::string(target.schedule_digest.to_hex())),
        ("input_anchor".into(), JsonValue::string(&target.input_anchor)),
        ("law".into(), JsonValue::string(target.law.name())),
        ("representation".into(), JsonValue::string(target.law.representation().schema_name())),
        ("elicited_object".into(), JsonValue::string(if target.law == FilingForecastLaw::Interval {
            "central_interval"
        } else { "full_distribution" })),
        ("score_rule".into(), JsonValue::string(score_name(target.law.score_rule()))),
    ])))
}

fn observation(value: &JsonValue, registry: &Registry) -> Result<FilingForecastObservation> {
    keys(value, &["measure", "basis", "dimensions"])?;
    let measure = match text(get(value, "measure")?)? {
        "page700_cos" => FilingForecastMeasure::Page700Cos,
        "operating_revenue" => FilingForecastMeasure::OperatingRevenue,
        "page700_revenue" => FilingForecastMeasure::Page700Revenue,
        "page700_barrel_miles" => FilingForecastMeasure::Page700BarrelMiles,
        "page520_fuel" => FilingForecastMeasure::Page520Fuel,
        "page520_filed_lauf" => FilingForecastMeasure::Page520FiledLauf,
        _ => return Err(bad("unsupported filing forecast measure")),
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
