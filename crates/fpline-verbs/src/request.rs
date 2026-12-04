//! Stable submitted-request identity, independent of the key slot and of
//! server-selected anchors. The caller supplies schema-normalized arguments.
use crate::{Key, Respondent, VerbError, key::component};
use fpline_envelope::{JsonValue, json};
use fpline_registry::{Digest, Idempotency, RuntimeId, VerbClass, VerbRow, WorldId, hash};
use std::{collections::BTreeMap, fmt};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RequestDigest(Digest);
impl RequestDigest {
    pub fn digest(self) -> Digest { self.0 }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WorkflowOrigin {
    run: RuntimeId, reference: String, episode: Option<RuntimeId>,
    decision_point: Option<String>,
}
impl WorkflowOrigin {
    /// A resolved handoff from the workflow owner; this constructor checks the
    /// value contract and does not resolve names or confer workflow authority.
    pub fn new(run: RuntimeId, reference: impl Into<String>,
        episode: Option<RuntimeId>, decision_point: Option<String>) -> Result<Self, VerbError>
    {
        let reference = reference.into();
        if !run.as_str().starts_with("wfr_") || !bounded_text(&reference)
            || episode.as_ref().is_some_and(|id| !id.as_str().starts_with("ep_"))
            || decision_point.as_ref().is_some_and(|id| !component(id))
        { return Err(VerbError::InvalidRequest); }
        Ok(Self { run, reference, episode, decision_point })
    }
    fn value(&self) -> JsonValue {
        JsonValue::Object(BTreeMap::from([
            ("run".into(), JsonValue::string(self.run.as_str())),
            ("reference".into(), JsonValue::string(&self.reference)),
        ]))
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FilingOrigin { respondent: Respondent, vintage: String }
impl FilingOrigin {
    pub fn new(respondent: Respondent, vintage: impl Into<String>) -> Result<Self, VerbError> {
        let vintage = vintage.into();
        if !component(&vintage) { return Err(VerbError::InvalidRequest); }
        Ok(Self { respondent, vintage })
    }
    pub fn respondent(&self) -> &Respondent { &self.respondent }
    pub fn vintage(&self) -> &str { &self.vintage }
    fn value(&self) -> JsonValue {
        JsonValue::Object(BTreeMap::from([
            ("namespace".into(), JsonValue::string(self.respondent.namespace())),
            ("respondent".into(), JsonValue::string(self.respondent.id())),
            ("vintage".into(), JsonValue::string(&self.vintage)),
        ]))
    }
}
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct RequestBindings {
    pub explicit_anchor: Option<RuntimeId>,
    pub recipient: Option<String>,
    pub episode: Option<RuntimeId>,
    pub decision_point: Option<String>,
    pub cursor: Option<String>,
    pub workflow: Option<WorkflowOrigin>,
    pub filing: Option<FilingOrigin>,
    pub supersede: Option<Key>,
}
fn bounded_text(text: &str) -> bool {
    !text.is_empty() && text.len() <= 512 && !text.chars().any(char::is_control)
}
fn optional(value: Option<&str>) -> JsonValue {
    value.map_or(JsonValue::Null, JsonValue::string)
}
fn verb_name(text: &str) -> bool {
    text.len() <= 256 && text.contains('.') && text.split('.').all(|part| {
        !part.is_empty() && part.as_bytes()[0].is_ascii_lowercase()
            && part.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
    })
}
/// No Debug, equality or raw-byte getter exposes submitted argument payloads.
/// The digest uses exact JSON tokens; argument normalization belongs to the
/// registered input schema (e.g. decimal "1.0" is not silently changed to "1").
pub struct CanonicalRequest {
    world: WorldId, verb: String, class: VerbClass, key_family: String,
    interactive_only: bool, reserved_record: bool, bindings: RequestBindings, digest: RequestDigest,
}
impl fmt::Debug for CanonicalRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CanonicalRequest").field("verb", &self.verb)
            .field("class", &self.class).finish_non_exhaustive()
    }
}
impl CanonicalRequest {
    pub fn new(row: &VerbRow, world: WorldId, normalized_args: BTreeMap<String, JsonValue>,
        mut bindings: RequestBindings) -> Result<Self, VerbError>
    {
        use fpline_registry::Mode;
        let mode = match &world {
            WorldId::Sim { .. } => Mode::Gym,
            WorldId::ShadowPublic { .. } | WorldId::ShadowOperator { .. } => Mode::Shadow,
            WorldId::Live { .. } => Mode::Live,
        };
        if !row.modes.contains(&mode) { return Err(VerbError::WorldMismatch); }
        if !verb_name(&row.id) || !bounded_text(&row.input_schema)
            || !matches!(row.class, VerbClass::Prepare | VerbClass::Record | VerbClass::Admin)
            || row.idempotency != Idempotency::Required
        { return Err(VerbError::InvalidRequest); }
        let family = row.key_family.as_deref().filter(|s| component(s))
            .ok_or(VerbError::InvalidRequest)?;
        if let Some(origin) = &bindings.workflow {
            if origin.episode.as_ref().zip(bindings.episode.as_ref()).is_some_and(|(a, b)| a != b)
                || origin.decision_point.as_ref().zip(bindings.decision_point.as_ref()).is_some_and(|(a, b)| a != b)
            { return Err(VerbError::InvalidRequest); }
            if bindings.episode.is_none() { bindings.episode.clone_from(&origin.episode); }
            if bindings.decision_point.is_none() { bindings.decision_point.clone_from(&origin.decision_point); }
        }
        // These values have a single typed home. Transport must remove its key;
        // the owning schema supplies the remaining normalized domain arguments.
        const RESERVED: &[&str] = &["key", "idempotency_key", "key_spec", "anchor",
            "explicit_anchor", "recipient", "workflow_run", "workflow_ref", "episode",
            "decision_point", "cursor", "supersede", "supersede_key"];
        if normalized_args.keys().any(|k| RESERVED.contains(&k.as_str()))
            || bindings.explicit_anchor.as_ref().is_some_and(|id| !id.as_str().starts_with("anc_"))
            || bindings.recipient.as_ref().is_some_and(|v| !bounded_text(v))
            || bindings.episode.as_ref().is_some_and(|id| !id.as_str().starts_with("ep_"))
            || bindings.decision_point.as_ref().is_some_and(|v| !component(v))
            || bindings.cursor.as_ref().is_some_and(|v| !bounded_text(v))
            || bindings.supersede.as_ref().is_some_and(|key| key.world() != &world || key.family() != family)
            || matches!(family, "fc" | "pkt") && bindings.filing.is_none()
        { return Err(VerbError::InvalidRequest); }
        // Bound a borrowed input before moving it into the canonical object.
        json::encode_object(&normalized_args).map_err(|_| VerbError::InvalidRequest)?;
        let value = JsonValue::Object(BTreeMap::from([
            // /2 binds the registered effect: Prepare+Record and Prepare+Effect are
            // both valid rows, so a same-id revision of the effect must not
            // replay an outcome recorded under the other semantics.
            ("schema".into(), JsonValue::string("fpline.request/2")),
            ("world".into(), JsonValue::string(world.to_string())),
            ("verb".into(), JsonValue::string(&row.id)),
            ("class".into(), JsonValue::string(row.class.as_str())),
            ("effect".into(), JsonValue::string(row.effect.as_str())),
            ("input_schema".into(), JsonValue::string(&row.input_schema)),
            ("args".into(), JsonValue::Object(normalized_args)),
            ("explicit_anchor".into(), optional(bindings.explicit_anchor.as_ref().map(RuntimeId::as_str))),
            ("recipient".into(), optional(bindings.recipient.as_deref())),
            ("episode".into(), optional(bindings.episode.as_ref().map(RuntimeId::as_str))),
            ("decision_point".into(), optional(bindings.decision_point.as_deref())),
            ("cursor".into(), optional(bindings.cursor.as_deref())),
            ("workflow".into(), bindings.workflow.as_ref().map_or(JsonValue::Null, WorkflowOrigin::value)),
            ("filing".into(), bindings.filing.as_ref().map_or(JsonValue::Null, FilingOrigin::value)),
            ("supersede".into(), bindings.supersede.as_ref().map_or(JsonValue::Null, |k| JsonValue::string(k.to_string()))),
        ]));
        let canonical = json::encode(&value).map_err(|_| VerbError::InvalidRequest)?;
        let mut preimage = b"franken_pipelines.request.v1\0".to_vec();
        preimage.extend_from_slice(&canonical);
        let digest = RequestDigest(hash(&preimage));
        let interactive_only = row.class == VerbClass::Admin;
        let reserved_record = row.class == VerbClass::Record
            && (row.required_principal.is_some() || row.mcp_cluster == "none");
        Ok(Self { world, verb: row.id.clone(), class: row.class, key_family: family.into(),
            interactive_only, reserved_record, bindings, digest })
    }
    pub fn digest(&self) -> RequestDigest { self.digest }
    pub fn world(&self) -> &WorldId { &self.world }
    pub fn verb(&self) -> &str { &self.verb }
    pub fn class(&self) -> VerbClass { self.class }
    pub fn filing(&self) -> Option<&FilingOrigin> { self.bindings.filing.as_ref() }
    pub(crate) fn family(&self) -> &str { &self.key_family }
    pub(crate) fn interactive_only(&self) -> bool { self.interactive_only }
    pub(crate) fn reserved_record(&self) -> bool { self.reserved_record }
    pub(crate) fn predecessor(&self) -> Option<&Key> { self.bindings.supersede.as_ref() }
}
