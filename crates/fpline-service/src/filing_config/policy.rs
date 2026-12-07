//! Complete current-policy decoding. There are no default grants or wildcard
//! rights; empty sets remain empty and are evaluated by the existing guard.

use super::*;
use fpline_claim::{
    DisclosureForm, DisclosurePolicy, DisclosureUse, DisclosureVenue,
    EntitlementAccess, EntitlementGrant, Label, Recipient, Restriction,
    RightsGrant, SourceRights, SourceUse,
};
use fpline_time::{Instant, TimeInterval};

pub(super) fn load(value: &JsonValue, world: &WorldId) -> Result<DisclosurePolicy> {
    keys(value, &["epoch", "worlds", "entitlements", "rights"])?;
    let mut worlds = Vec::new();
    for value in array(get(value, "worlds")?, 1)? {
        keys(value, &["world", "label"])?;
        worlds.push((matching_world(get(value, "world")?, world)?, label(get(value, "label")?)?));
    }
    if worlds.is_empty() { return Err(bad("disclosure policy must explicitly register the deployment world")); }
    let entitlements = array(get(value, "entitlements")?, MAX_ROWS)?.iter()
        .map(|value| entitlement(value, world)).collect::<Result<Vec<_>>>()?;
    let rights = array(get(value, "rights")?, MAX_ROWS)?.iter()
        .map(|value| grant(value, world)).collect::<Result<Vec<_>>>()?;
    DisclosurePolicy::new(unsigned(get(value, "epoch")?)?, worlds, entitlements, rights)
        .map_err(|_| bad("invalid current disclosure policy"))
}

fn entitlement(value: &JsonValue, world: &WorldId) -> Result<EntitlementGrant> {
    keys(value, &["id", "principal", "world", "compartments", "purposes", "access", "validity"])?;
    Ok(EntitlementGrant {
        id: id(get(value, "id")?)?, principal: id(get(value, "principal")?)?,
        world: matching_world(get(value, "world")?, world)?,
        compartments: label(get(value, "compartments")?)?,
        purposes: set(get(value, "purposes")?, MAX_READERS, id)?,
        access: match text(get(value, "access")?)? {
            "content" => EntitlementAccess::Content,
            "existence" => EntitlementAccess::Existence,
            _ => return Err(bad("unknown entitlement access")),
        },
        validity: validity(get(value, "validity")?)?,
    })
}

fn grant(value: &JsonValue, world: &WorldId) -> Result<RightsGrant> {
    keys(value, &["id", "source", "world", "recipients", "purposes", "venues", "forms",
        "fields", "byte_objects", "reconstruction_inputs", "required_conditions", "validity"])?;
    Ok(RightsGrant {
        id: id(get(value, "id")?)?, source: source(get(value, "source")?)?,
        world: matching_world(get(value, "world")?, world)?,
        recipients: set(get(value, "recipients")?, MAX_ROWS, recipient)?,
        purposes: set(get(value, "purposes")?, MAX_ROWS, id)?,
        venues: set(get(value, "venues")?, MAX_ROWS, venue)?,
        forms: set(get(value, "forms")?, MAX_ROWS, form)?,
        fields: set(get(value, "fields")?, MAX_ROWS, id)?,
        byte_objects: set(get(value, "byte_objects")?, MAX_ROWS, digest)?,
        reconstruction_inputs: set(get(value, "reconstruction_inputs")?, MAX_ROWS, digest)?,
        required_conditions: set(get(value, "required_conditions")?, MAX_ROWS, id)?,
        validity: validity(get(value, "validity")?)?,
    })
}

fn validity(value: &JsonValue) -> Result<TimeInterval> {
    keys(value, &["start_unix_seconds", "end_unix_seconds"])?;
    TimeInterval::new(
        Instant::from_unix_seconds(integer(get(value, "start_unix_seconds")?)?),
        Instant::from_unix_seconds(integer(get(value, "end_unix_seconds")?)?),
    ).map_err(|_| bad("invalid half-open grant validity interval"))
}

pub(super) fn label(value: &JsonValue) -> Result<Label> {
    let restrictions = set(value, MAX_READERS, |value| {
        keys(value, &["kind", "scope"])?;
        let scope = get(value, "scope")?;
        let scope = if scope == &JsonValue::Null { None } else { Some(id(scope)?) };
        match (text(get(value, "kind")?)?, scope) {
            ("internal", None) => Ok(Restriction::Internal),
            ("shipper", Some(id)) => Ok(Restriction::ShipperConfidential(id)),
            ("non_public_tf", None) => Ok(Restriction::NonPublicTf),
            ("operator", Some(id)) => Ok(Restriction::OperatorConfidential(id)),
            ("ceii", Some(id)) => Ok(Restriction::Ceii(id)),
            ("ssi", None) => Ok(Restriction::Ssi),
            ("restricted", Some(id)) => Ok(Restriction::Restricted(id)),
            _ => Err(bad("unknown or incorrectly scoped confidentiality restriction")),
        }
    })?;
    Label::new(restrictions).map_err(|_| bad("invalid confidentiality label"))
}

fn source(value: &JsonValue) -> Result<SourceRights> {
    keys(value, &["source", "terms"])?;
    Ok(SourceRights { source: digest(get(value, "source")?)?, terms: digest(get(value, "terms")?)? })
}

fn recipient(value: &JsonValue) -> Result<Recipient> {
    keys(value, &["kind", "principal"])?;
    match (text(get(value, "kind")?)?, get(value, "principal")?) {
        ("public", JsonValue::Null) => Ok(Recipient::Public),
        ("principal", value) => Ok(Recipient::Principal(id(value)?)),
        _ => Err(bad("unknown or incorrectly scoped disclosure recipient")),
    }
}

fn venue(value: &JsonValue) -> Result<DisclosureVenue> {
    keys(value, &["kind", "scope"])?;
    let scope = id(get(value, "scope")?)?;
    match text(get(value, "kind")?)? {
        "internal" => Ok(DisclosureVenue::Internal(scope)),
        "external" => Ok(DisclosureVenue::External(scope)),
        "public" => Ok(DisclosureVenue::Public(scope)),
        _ => Err(bad("unknown disclosure venue")),
    }
}

fn form(value: &JsonValue) -> Result<DisclosureForm> {
    match text(value)? {
        "typed_value" => Ok(DisclosureForm::TypedValue),
        "free_text" => Ok(DisclosureForm::FreeText),
        "artifact" => Ok(DisclosureForm::Artifact),
        "identifier" => Ok(DisclosureForm::Identifier),
        "job_metadata" => Ok(DisclosureForm::JobMetadata),
        "receipt" => Ok(DisclosureForm::Receipt),
        "log" => Ok(DisclosureForm::Log),
        "world_challenge" => Ok(DisclosureForm::WorldChallenge),
        "public_leaderboard" => Ok(DisclosureForm::PublicLeaderboard),
        "public_replay" => Ok(DisclosureForm::PublicReplay),
        "robot_docs" => Ok(DisclosureForm::RobotDocs),
        "unnamed_publication" => Ok(DisclosureForm::UnnamedPublication),
        _ => Err(bad("unknown disclosure form")),
    }
}

pub(super) fn usage(value: &JsonValue) -> Result<DisclosureUse> {
    keys(value, &["venue", "form", "sources"])?;
    let mut sources = BTreeMap::new();
    for value in array(get(value, "sources")?, MAX_ROWS)? {
        keys(value, &["source", "fields", "byte_objects", "reconstruction_inputs", "conditions"])?;
        let JsonValue::Object(conditions) = get(value, "conditions")?
            else { return Err(bad("source conditions must be a bounded object")); };
        if conditions.len() > MAX_ROWS { return Err(bad("source conditions exceed their bound")); }
        let mut evidence = BTreeMap::new();
        for (key, value) in conditions {
            let key = ScopeId::parse(key).map_err(|_| bad("invalid source condition identity"))?;
            evidence.insert(key, digest(value)?);
        }
        let usage = SourceUse {
            fields: set(get(value, "fields")?, MAX_ROWS, id)?,
            byte_objects: set(get(value, "byte_objects")?, MAX_ROWS, digest)?,
            reconstruction_inputs: set(get(value, "reconstruction_inputs")?, MAX_ROWS, digest)?,
            conditions: evidence,
        };
        if sources.insert(source(get(value, "source")?)?, usage).is_some() {
            return Err(bad("duplicate disclosure source use"));
        }
    }
    Ok(DisclosureUse { venue: venue(get(value, "venue")?)?, form: form(get(value, "form")?)?, sources })
}
