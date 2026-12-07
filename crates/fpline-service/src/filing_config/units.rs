//! Adapt the canonical BD-017 bases schema to the validated quantity registry.
//! Bindings select only explicitly declared bases; nothing infers a tariff's
//! pressure, temperature or water basis from a country or unit string.

use super::*;
use fpline_core::{BasisId, hash::hash};
use fpline_registry::{BasisDefinition as Declared, ExactRatio, Rows};
use fpline_units::{
    BasisDefinition, BasisRow, BtuDef, GasBase, LiqBasis, PressureAbs,
    PressureUnit, Rational, Registry, Source, TempAbs, Unit, WaterBasis,
};

pub(super) struct Loaded {
    pub registry: Registry,
    pub epoch: u64,
    pub bases_digest: Digest,
    pub digest: Digest,
}

pub(super) fn load(value: &JsonValue) -> Result<Loaded> {
    keys(value, &["bases_toml", "bindings"])?;
    // The outer bounded JSON parser limits the complete embedded artifact. The
    // canonical registry parser validates its schema, citations, rows and epoch.
    let toml = get(value, "bases_toml")?.as_str()
        .ok_or_else(|| bad("bases_toml must contain a registry document"))?;
    let declared = fpline_registry::Registry::load("filing-deployment.bases", toml)
        .map_err(|_| bad("invalid canonical bases registry"))?;
    let Rows::Bases(declarations) = declared.rows()
        else { return Err(bad("filing quantity registry must use the bases schema")); };
    if declarations.len() > MAX_ROWS { return Err(bad("bases registry exceeds its row bound")); }
    let mut rows = Vec::new();
    let mut bindings = BTreeSet::new();
    for value in array(get(value, "bindings")?, MAX_ROWS)? {
        keys(value, &["basis", "unit"])?;
        let basis = text(get(value, "basis")?)?;
        let unit = Unit::parse(text(get(value, "unit")?)?)
            .map_err(|_| bad("undeclared quantity unit"))?;
        if !bindings.insert((basis.to_owned(), unit.symbol().to_owned())) {
            return Err(bad("duplicate quantity basis binding"));
        }
        let declaration = declarations.iter().find(|row| row.id == basis)
            .ok_or_else(|| bad("quantity binding references an absent basis"))?;
        let citation = &declaration.source;
        let source_digest = Digest::parse_hex(&citation.digest.hex)
            .map_err(|_| bad("invalid basis citation digest"))?;
        if source_digest == Digest::from_bytes([0; 32]) { return Err(bad("basis citation digest must be nonzero")); }
        // Preserve every citation coordinate; its digest is not silently
        // reinterpreted as a BLAKE3 hash or as evidence of qualification.
        let reference = json::encode(&JsonValue::Object(BTreeMap::from([
            ("reference".into(), JsonValue::string(&citation.reference)),
            ("locator".into(), JsonValue::string(&citation.locator)),
            ("algorithm".into(), JsonValue::string(citation.digest.algorithm.as_str())),
            ("origin".into(), JsonValue::string(citation.origin.as_str())),
        ]))).map_err(|_| bad("basis citation exceeds its encoding bound"))?;
        let reference = String::from_utf8(reference).map_err(|_| bad("invalid basis citation text"))?;
        let source = Source::new(reference, source_digest).map_err(|_| bad("invalid basis citation"))?;
        let definition = definition(&declaration.definition, &source)?;
        rows.push(BasisRow::new(
            BasisId::parse(basis).map_err(|_| bad("invalid quantity basis identity"))?,
            unit, definition, source,
        ).map_err(|_| bad("quantity unit and declared basis are incompatible"))?);
    }
    // These routes decode source quantities and compute signed money. They do
    // not perform an implicit unit conversion or choose a rounding rule.
    let registry = Registry::new(rows, []).map_err(|_| bad("conflicting quantity basis bindings"))?;
    let canonical_bindings: Vec<_> = bindings.into_iter().map(|(basis, unit)| {
        JsonValue::Array(vec![JsonValue::string(basis), JsonValue::string(unit)])
    }).collect();
    let canonical = JsonValue::Object(BTreeMap::from([
        ("schema".into(), JsonValue::string("fpline.filing-unit-bindings/1")),
        ("bases".into(), JsonValue::string(declared.digest().to_hex())),
        ("bindings".into(), JsonValue::Array(canonical_bindings)),
    ]));
    let digest = hash(&json::encode(&canonical).map_err(|_| bad("quantity bindings exceed their encoding bound"))?);
    Ok(Loaded { registry, epoch: declared.epoch(), bases_digest: declared.digest(), digest })
}

fn rational(value: ExactRatio) -> Result<Rational> {
    Rational::new(value.numerator(), value.denominator())
        .map_err(|_| bad("unrepresentable physical basis ratio"))
}

fn definition(value: &Declared, source: &Source) -> Result<BasisDefinition> {
    Ok(match value {
        Declared::Gas { pressure_pa, temperature_k, water } => BasisDefinition::Gas(GasBase {
            pressure: PressureAbs::new(rational(*pressure_pa)?, PressureUnit::Pascal)
                .map_err(|_| bad("invalid absolute gas base pressure"))?,
            temperature: TempAbs::kelvin(rational(*temperature_k)?)
                .map_err(|_| bad("invalid absolute gas base temperature"))?,
            water: match water {
                fpline_registry::WaterBasis::Dry => WaterBasis::Dry,
                fpline_registry::WaterBasis::Saturated => WaterBasis::Saturated,
                fpline_registry::WaterBasis::AsDelivered => WaterBasis::AsDelivered,
            },
            source: source.clone(),
        }),
        Declared::Energy { definition, joules_per_btu } => BasisDefinition::Energy {
            btu: match definition {
                fpline_registry::BtuDefinition::It => BtuDef::It,
                fpline_registry::BtuDefinition::F59 => BtuDef::F59,
                fpline_registry::BtuDefinition::F60 => BtuDef::F60,
                fpline_registry::BtuDefinition::Thermochemical => BtuDef::Thermochemical,
            },
            joules_per_btu: rational(*joules_per_btu)?,
        },
        Declared::SiEnergy => BasisDefinition::SiEnergy,
        Declared::Liquid { basis } => BasisDefinition::Liquid(liquid(*basis)),
        Declared::VolumeDistance { basis } => BasisDefinition::VolumeDistance(liquid(*basis)),
        Declared::Dimensionless => BasisDefinition::Dimensionless,
        Declared::AbsolutePressure => BasisDefinition::AbsolutePressure,
        Declared::AbsoluteTemperature => BasisDefinition::AbsoluteTemperature,
        Declared::TemperatureDelta => BasisDefinition::TemperatureDelta,
        Declared::Duration => BasisDefinition::Duration,
        Declared::Power => BasisDefinition::Power,
        Declared::Length => BasisDefinition::Length,
    })
}

fn liquid(value: fpline_registry::LiquidBasis) -> LiqBasis {
    match value {
        fpline_registry::LiquidBasis::Gsv60F => LiqBasis::Gsv60F,
        fpline_registry::LiquidBasis::Nsv60F => LiqBasis::Nsv60F,
        fpline_registry::LiquidBasis::Gsv15C => LiqBasis::Gsv15C,
        fpline_registry::LiquidBasis::Nsv15C => LiqBasis::Nsv15C,
        fpline_registry::LiquidBasis::Observed => LiqBasis::Observed,
    }
}
