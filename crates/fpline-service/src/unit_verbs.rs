//! Exact unit inspection. The optional basis IDs select installed rows, never
//! caller-supplied definitions. These reads do not mint a rounded quantity.
use std::collections::BTreeMap;

use fpline_envelope::{ExitCode, JsonValue as J, json};
use fpline_units::{
    BasisDefinition, BasisRow, ConversionInspection, EvidenceCap, InspectionFactor, InspectionSource,
    Refusal, Registry, Source, UnitError, inspect_conversion, inspect_registered_conversion, rational,
};

use crate::daemon::{ServiceNode, ServiceReply, check_success_wire_reply, optional_bool_arg};
use crate::session::{ServiceRoleCap, VerifiedSession};

type Args = BTreeMap<String, J>;
const RUN: &str = "units.conversion.run";
const LIST: &str = "units.basis.list";

fn citation(source: &Source) -> J {
    // The deployment loader preserves the digest algorithm, origin, locator
    // and reference together. Native registries can also use plain citations.
    let mut fields = match json::parse(source.reference().as_bytes()) {
        Ok(J::Object(m))
            if ["reference", "locator", "algorithm", "origin"]
                .iter()
                .all(|k| m.get(*k).and_then(J::as_str).is_some())
                && m.len() == 4 =>
        {
            m
        }
        _ => BTreeMap::from([("reference".into(), J::string(source.reference()))]),
    };
    fields.insert("digest".into(), J::string(source.digest().to_hex()));
    J::Object(fields)
}

fn describe(row: &BasisRow, source: J) -> J {
    let mut fields = BTreeMap::from([
        ("basis".into(), J::string(row.id().as_str())),
        ("unit".into(), J::string(row.unit().symbol())),
        ("kind".into(), J::string(row.unit().kind().name())),
        (
            "target_scale".into(),
            J::unsigned(row.unit().target_scale().into()),
        ),
        ("source".into(), source),
    ]);
    let ratio = |r| J::string(rational::format_rational(r));
    match row.definition() {
        BasisDefinition::Gas(gas) => {
            fields.insert("pressure_pa".into(), ratio(gas.pressure.pascals()));
            fields.insert("temperature_k".into(), ratio(gas.temperature.as_kelvin()));
            fields.insert(
                "water".into(),
                J::string(match gas.water {
                    fpline_units::WaterBasis::Dry => "dry",
                    fpline_units::WaterBasis::Saturated => "saturated",
                    fpline_units::WaterBasis::AsDelivered => "as_delivered",
                }),
            );
        }
        BasisDefinition::Energy {
            joules_per_btu,
            btu,
        } => {
            use fpline_units::BtuDef;
            fields.insert(
                "btu".into(),
                J::string(match btu {
                    BtuDef::It => "IT",
                    BtuDef::F59 => "59F",
                    BtuDef::F60 => "60F",
                    BtuDef::Thermochemical => "thermochemical",
                }),
            );
            fields.insert("joules_per_btu".into(), ratio(*joules_per_btu));
        }
        BasisDefinition::Liquid(basis)
        | BasisDefinition::VolumeDistance(basis)
        | BasisDefinition::Density(basis) => {
            fields.insert(
                "liquid_basis".into(),
                J::string(match basis {
                    fpline_units::LiqBasis::Gsv60F => "gsv_60f",
                    fpline_units::LiqBasis::Nsv60F => "nsv_60f",
                    fpline_units::LiqBasis::Gsv15C => "gsv_15c",
                    fpline_units::LiqBasis::Nsv15C => "nsv_15c",
                    fpline_units::LiqBasis::Observed => "observed",
                }),
            );
        }
        _ => {}
    }
    J::Object(fields)
}

fn factor(InspectionFactor { name, value, source }: InspectionFactor) -> J {
    let source = match source {
        InspectionSource::Definition(reference) => J::string(reference),
        InspectionSource::Constant { id, reference } => J::Object(BTreeMap::from([
            ("id".into(), J::string(id)),
            ("reference".into(), J::string(reference)),
        ])),
        InspectionSource::Registered(row) => citation(&row),
    };
    J::Object(BTreeMap::from([
        ("name".into(), J::string(name)),
        ("numerator".into(), J::string(value.numerator().to_string())),
        (
            "denominator".into(),
            J::string(value.denominator().to_string()),
        ),
        ("source".into(), source),
    ]))
}

impl ServiceNode {
    pub(crate) fn handle_registered_bases(
        &self,
        session: &VerifiedSession,
        args: &Args,
    ) -> ServiceReply {
        let invalid =
            |why: &str| self.reply_refusal(LIST, 201, "InvalidArg", why, ExitCode::Usage, vec![]);
        for (k, v) in args {
            match (k.as_str(), v) {
                ("registered", J::Bool(true)) => {}
                ("kind" | "basis" | "tariff", J::String(s)) if !s.trim().is_empty() => {}
                _ => {
                    return invalid(
                        "Use --registered, --kind, --basis or --tariff to select installed bases.",
                    );
                }
            }
        }
        let filter = |k: &str| args.get(k).and_then(J::as_str).map(str::trim);
        let (kind, basis, tariff) = (filter("kind"), filter("basis"), filter("tariff"));
        if tariff.is_some_and(|t| fpline_core::TariffId::parse(t).is_err()) {
            return invalid("Supply an exact TRF- citation reference.");
        }
        self.unit_registry(session, LIST, |registry| {
            let mut rows = Vec::new();
            let mut summary = String::new();
            let mut size = 0;
            for row in registry.bases() {
                if kind.is_some_and(|s| s != row.unit().kind().name())
                    || basis.is_some_and(|b| b != row.id().as_str()) { continue; }
                let source = citation(row.source());
                if tariff.is_some_and(|t| source.get("reference").and_then(J::as_str) != Some(t)) { continue; }
                let item = describe(row, source);
                size += json::encode(&item).map_or(json::MAX_BYTES, |b| b.len() + 1);
                if size > json::MAX_BYTES {
                    return invalid("Narrow the selection by kind, basis or tariff to fit the service response.");
                }
                summary.push_str(&format!("\n{}  {}  {}", row.id().as_str(), row.unit().symbol(), row.unit().kind().name()));
                rows.push(item);
            }
            if rows.is_empty() && (basis.is_some() || tariff.is_some()) {
                return self.reply_refusal(LIST, 184, "UndeclaredUnit", "No installed basis matches this selection.", ExitCode::DomainLaw, vec![]);
            }
            let count = rows.len();
            let data = BTreeMap::from([("bases".into(), J::Array(rows)), ("registered".into(), J::Bool(true))]);
            let reply = self.reply_ok_latest(LIST, data, format!("{count} installed unit bases{summary}"));
            if reply.exit == ExitCode::Ok && check_success_wire_reply(&reply).is_err() {
                return invalid("Narrow the selection by kind, basis or tariff to fit the service response.");
            }
            reply
        })
    }

    fn unit_registry(
        &self,
        session: &VerifiedSession,
        verb: &str,
        use_rows: impl FnOnce(&Registry) -> ServiceReply,
    ) -> ServiceReply {
        #[cfg(feature = "m0")]
        {
            use fpline_claim::{
                Existence, GuardedOutput, Label, Projected, Restriction, RightsManifest, guard,
            };
            self.with_filing_read_context(session, verb, |registry, reader, context, _, _| {
                let denied = || {
                    self.reply_refusal(
                        verb,
                        306,
                        "RoleNotHeld",
                        "Basis citations require current internal content access.",
                        ExitCode::Authorization,
                        vec![],
                    )
                };
                // Guard access to the installed policy's internal metadata.
                // Resolve neither requested IDs nor tariff references before
                // checking the reader's complete owner-configured use.
                let Ok(label) = Label::new([Restriction::Internal]) else {
                    return denied();
                };
                let Ok(rights) = RightsManifest::new(context.usage.sources.keys().copied()) else {
                    return denied();
                };
                let access = GuardedOutput {
                    world: &reader.scope.world,
                    label: &label,
                    existence: &Existence::ContentOnly,
                    digest: context.policy.digest(),
                    rights: &rights,
                };
                match guard(Some(access), context, || use_rows(registry)) {
                    Ok(Projected::Visible(reply)) => reply,
                    _ => denied(),
                }
            })
            .unwrap_or_else(|reply| *reply)
        }
        #[cfg(not(feature = "m0"))]
        {
            let _ = (session, use_rows);
            self.reply_refusal(
                verb,
                184,
                "UndeclaredUnit",
                "This service has no installed basis registry.",
                ExitCode::DomainLaw,
                vec![],
            )
        }
    }

    pub(crate) fn handle_units_conversion_run(
        &self,
        session: &VerifiedSession,
        args: &Args,
    ) -> ServiceReply {
        if let Err(e) = self
            .sessions
            .require_role(session, ServiceRoleCap::PublicRead)
        {
            return self.reply_auth_err(RUN, &e);
        }
        let invalid =
            |why: &str| self.reply_refusal(RUN, 201, "InvalidArg", why, ExitCode::Usage, vec![]);
        if args.keys().any(|k| {
            !matches!(
                k.as_str(),
                "from" | "to" | "value" | "same_base" | "from_basis" | "to_basis" | "ideal"
            )
        }) {
            return self.reply_refusal(
                RUN,
                184,
                "UndeclaredUnit",
                "Select registered bases. User-supplied factors and definitions are not accepted.",
                ExitCode::DomainLaw,
                vec![],
            );
        }
        let Some(J::String(raw) | J::Number(raw)) = args.get("value") else {
            return invalid("Supply a signed decimal value.");
        };
        let Ok(value) = rational::parse_exact_decimal_rational(raw) else {
            return self.reply_refusal(
                RUN,
                201,
                "InvalidValue",
                "Supply a plain, non-scientific decimal within exact i128 limits.",
                ExitCode::Usage,
                vec![],
            );
        };
        let (Some(J::String(from)), Some(J::String(to))) = (args.get("from"), args.get("to"))
        else {
            return invalid("Supply both unit symbols.");
        };
        let (from, to) = (from.trim(), to.trim());
        let (Ok(same), Ok(ideal)) = (
            optional_bool_arg(args, "same_base", false),
            optional_bool_arg(args, "ideal", false),
        ) else {
            return invalid("same_base and ideal must be booleans.");
        };
        let render = |calc: Result<ConversionInspection, UnitError>| {
            let calc = match calc {
                Ok(result) => result,
                Err(e) => {
                    let (code, title) = match &e {
                        UnitError::Refused(Refusal::BasisMismatch) => (180, "BasisMismatch"),
                        UnitError::Refused(Refusal::HeatingValueOrEosMismatch) => {
                            (181, "HeatingValueOrEosMismatch")
                        }
                        UnitError::Refused(Refusal::GaugeAbsoluteAmbiguity) => {
                            (183, "GaugeAbsoluteAmbiguity")
                        }
                        UnitError::Refused(_) => (184, "UndeclaredUnit"),
                        UnitError::Overflow => (201, "NumericOverflow"),
                        _ => (201, "InvalidValue"),
                    };
                    let exit = if code == 201 {
                        ExitCode::Usage
                    } else {
                        ExitCode::DomainLaw
                    };
                    return self.reply_refusal(RUN, code, title, e.fix(), exit, vec![]);
                }
            };
            let cap = match calc.cap {
                EvidenceCap::ExactDefinition => "exact_definition",
                EvidenceCap::ModelledUncalibrated => "modelled_uncalibrated",
                EvidenceCap::RequiresClaimAdmission => "requires_claim_admission",
            };
            let decimal = rational::format_terminating_decimal(calc.result, 18);
            let mut data = BTreeMap::from([
                ("from".into(), J::string(from)),
                ("to".into(), J::string(to)),
                ("kind".into(), J::string(calc.kind.name())),
                ("value".into(), J::string(raw.trim())),
                (
                    "source_scale".into(),
                    J::unsigned(
                        raw.trim()
                            .split_once('.')
                            .map_or(0, |(_, f)| f.len() as u64),
                    ),
                ),
                (
                    "factor_numerator".into(),
                    J::string(calc.multiplier.numerator().to_string()),
                ),
                (
                    "factor_denominator".into(),
                    J::string(calc.multiplier.denominator().to_string()),
                ),
                (
                    "result_numerator".into(),
                    J::string(calc.result.numerator().to_string()),
                ),
                (
                    "result_denominator".into(),
                    J::string(calc.result.denominator().to_string()),
                ),
                ("exact_decimal".into(), decimal.map_or(J::Null, J::string)),
                ("same_base_assumed".into(), J::Bool(calc.assumed)),
                ("ideal".into(), J::Bool(ideal)),
                ("evidence_cap".into(), J::string(cap)),
                ("factors".into(), J::Array(calc.factors.into_iter().map(factor).collect())),
                ("determinism".into(), J::string("Exact")),
                ("rounding_rule".into(), J::Null),
            ]);
            for key in ["from_basis", "to_basis"] {
                if let Some(v) = args.get(key) {
                    data.insert(key.into(), v.clone());
                }
            }
            let summary = format!(
                "{} {from} = {}/{} {to} ({cap})",
                raw.trim(),
                calc.result.numerator(),
                calc.result.denominator()
            );
            let reply = self.reply_ok_latest(RUN, data, summary);
            if reply.exit == ExitCode::Ok && check_success_wire_reply(&reply).is_err() {
                return invalid("The conversion exceeds the service response limit.");
            }
            reply
        };
        match (args.get("from_basis"), args.get("to_basis")) {
            (None, None) if !ideal => render(inspect_conversion(value, from, to, same)),
            (Some(J::String(a)), Some(J::String(b))) if !same => {
                self.unit_registry(session, RUN, |registry| {
                    render(inspect_registered_conversion(registry, value, from, to, a, b, ideal))
                })
            }
            _ => invalid(
                "Supply both basis IDs for a registered conversion. Use --same-base only without basis IDs.",
            ),
        }
    }
}
