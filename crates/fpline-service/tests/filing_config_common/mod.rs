//! Explicit synthetic owner configuration. These rows exercise parsing and
//! disclosure composition; they are not official source rights or admissions.
#![allow(dead_code)]

use std::collections::BTreeMap;
use fpline_claim::*;
use fpline_core::WorldId;
use fpline_envelope::JsonValue;

pub fn object<const N: usize>(fields: [(&str, JsonValue); N]) -> JsonValue {
    JsonValue::Object(fields.into_iter().map(|(key, value)| (key.into(), value)).collect())
}
pub fn text(value: impl ToString) -> JsonValue { JsonValue::string(value.to_string()) }
fn list<T>(values: impl IntoIterator<Item = T>, encode: impl Fn(T) -> JsonValue) -> JsonValue {
    JsonValue::Array(values.into_iter().map(encode).collect())
}
pub fn label(value: &Label) -> JsonValue {
    list(value.restrictions(), |value| {
        let (kind, scope) = match value {
            Restriction::Internal => ("internal", None),
            Restriction::ShipperConfidential(scope) => ("shipper", Some(scope)),
            Restriction::NonPublicTf => ("non_public_tf", None),
            Restriction::OperatorConfidential(scope) => ("operator", Some(scope)),
            Restriction::Ceii(scope) => ("ceii", Some(scope)),
            Restriction::Ssi => ("ssi", None),
            Restriction::Restricted(scope) => ("restricted", Some(scope)),
        };
        object([("kind", text(kind)), ("scope", scope.map_or(JsonValue::Null, text))])
    })
}
fn validity(value: fpline_time::TimeInterval) -> JsonValue {
    object([
        ("start_unix_seconds", JsonValue::Number(value.start().unix_seconds().to_string())),
        ("end_unix_seconds", JsonValue::Number(value.end().unix_seconds().to_string())),
    ])
}
pub fn source(value: SourceRights) -> JsonValue {
    object([("source", text(value.source)), ("terms", text(value.terms))])
}
pub fn venue(value: &DisclosureVenue) -> JsonValue {
    let (kind, scope) = match value {
        DisclosureVenue::Internal(scope) => ("internal", scope),
        DisclosureVenue::External(scope) => ("external", scope),
        DisclosureVenue::Public(scope) => ("public", scope),
    };
    object([("kind", text(kind)), ("scope", text(scope))])
}
pub fn form(value: &DisclosureForm) -> JsonValue {
    text(match value {
        DisclosureForm::TypedValue => "typed_value", DisclosureForm::FreeText => "free_text",
        DisclosureForm::Artifact => "artifact", DisclosureForm::Identifier => "identifier",
        DisclosureForm::JobMetadata => "job_metadata", DisclosureForm::Receipt => "receipt",
        DisclosureForm::Log => "log", DisclosureForm::WorldChallenge => "world_challenge",
        DisclosureForm::PublicLeaderboard => "public_leaderboard", DisclosureForm::PublicReplay => "public_replay",
        DisclosureForm::RobotDocs => "robot_docs", DisclosureForm::UnnamedPublication => "unnamed_publication",
    })
}
fn entitlement(value: &EntitlementGrant) -> JsonValue {
    object([
        ("id", text(&value.id)), ("principal", text(&value.principal)), ("world", text(&value.world)),
        ("compartments", label(&value.compartments)), ("purposes", list(&value.purposes, text)),
        ("access", text(match value.access { EntitlementAccess::Content => "content", EntitlementAccess::Existence => "existence" })),
        ("validity", validity(value.validity)),
    ])
}
fn grant(value: &RightsGrant) -> JsonValue {
    object([
        ("id", text(&value.id)), ("source", source(value.source)), ("world", text(&value.world)),
        ("recipients", list(&value.recipients, |recipient| {
            match recipient {
                Recipient::Public => object([("kind", text("public")), ("principal", JsonValue::Null)]),
                Recipient::Principal(id) => object([("kind", text("principal")), ("principal", text(id))]),
            }
        })),
        ("purposes", list(&value.purposes, text)), ("venues", list(&value.venues, venue)),
        ("forms", list(&value.forms, form)), ("fields", list(&value.fields, text)),
        ("byte_objects", list(&value.byte_objects, text)),
        ("reconstruction_inputs", list(&value.reconstruction_inputs, text)),
        ("required_conditions", list(&value.required_conditions, text)),
        ("validity", validity(value.validity)),
    ])
}
pub fn usage(value: &DisclosureUse) -> JsonValue {
    object([
        ("venue", venue(&value.venue)), ("form", form(&value.form)),
        ("sources", list(&value.sources, |(rights, usage)| object([
            ("source", source(*rights)), ("fields", list(&usage.fields, text)),
            ("byte_objects", list(&usage.byte_objects, text)),
            ("reconstruction_inputs", list(&usage.reconstruction_inputs, text)),
            ("conditions", JsonValue::Object(usage.conditions.iter().map(|(name, value)| (name.to_string(), text(value))).collect())),
        ]))),
    ])
}
pub fn scope(value: &FilingDecisionScope) -> JsonValue {
    object([
        ("world", text(&value.world)), ("context", text(&value.context)),
        ("principal", text(&value.principal)), ("observation_policy", text(value.observation_policy)),
    ])
}
pub fn bundle(world: &WorldId, epoch: u64, world_label: &Label, entitlements: &[EntitlementGrant],
    rights: &[RightsGrant], reader_scope: &FilingDecisionScope, reader_use: &DisclosureUse) -> JsonValue
{
    let mut reader_use = reader_use.clone();
    reader_use.form = DisclosureForm::TypedValue;
    object([
        ("schema", text("fpline.filing-deployment/1")), ("world", text(world)),
        ("registry", object([
            ("bases_toml", text(include_str!("../../../../fixtures/golden/registry/bases/input.toml"))),
            ("bindings", JsonValue::Array(vec![object([("basis", text("BTU-IT")), ("unit", text("Dth"))])])),
        ])),
        ("policy", object([
            ("epoch", JsonValue::unsigned(epoch)),
            ("worlds", JsonValue::Array(vec![object([("world", text(world)), ("label", label(world_label))])])),
            ("entitlements", list(entitlements, entitlement)), ("rights", list(rights, grant)),
        ])),
        ("readers", JsonValue::Array(vec![object([
            ("principal", text("reader")), ("scope", scope(reader_scope)),
            ("purpose", text("analysis")), ("usage", usage(&reader_use)),
        ])])),
        ("page700_mappings", JsonValue::Array(vec![])),
    ])
}

pub fn path<'a>(value: &'a mut JsonValue, path: &[&str]) -> &'a mut JsonValue {
    let mut current = value;
    for part in path {
        current = match current {
            JsonValue::Object(values) => values.get_mut(*part).unwrap(),
            JsonValue::Array(values) => &mut values[part.parse::<usize>().unwrap()],
            _ => panic!("invalid test fixture path"),
        };
    }
    current
}
pub fn map(value: &mut JsonValue) -> &mut BTreeMap<String, JsonValue> {
    match value { JsonValue::Object(values) => values, _ => panic!("fixture object required") }
}
