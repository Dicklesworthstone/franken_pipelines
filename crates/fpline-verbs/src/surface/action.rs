//! Registry-bound continuations shared by `next_actions` and refusal fixes.
//!
//! The envelope owns the wire format. This adapter joins that format to the
//! installed catalog, the actual input contract, the owning key-family rules and
//! a mandatory current-policy check. It never dispatches, writes or caches a
//! principal's permission. The service still admits the canonical request and
//! checks current policy and lifecycle witnesses when it executes a command.

use super::{Command, ParsedCommand, SurfaceCatalog, SurfaceError};
use crate::{Key, KeyFamilies, Refusal, Surface, VerbError, VerbRow, WorldId};
use fpline_envelope::{
    Action, ActionBindings, ActionContext, ActionKey, ActionSpec, Disposition,
    EnvelopeError, JsonValue, Mode, json,
};
use fpline_registry::VerbClass;
use std::{collections::BTreeMap, fmt};

/// Trusted session and schema-owner inputs, not fields copied from an action.
/// `input_schema` must be the exact registered schema identity; its version is
/// supplied by the schema owner rather than guessed from an arbitrary URI.
/// The key-family register is the same admitted register used at write admission.
pub struct ContinuationContext<'a> {
    pub world: &'a WorldId,
    pub mode: Mode,
    pub principal: &'a str,
    pub surface: Surface,
    pub input_schema: &'a str,
    pub schema_version: u32,
    pub key_families: &'a KeyFamilies,
}

/// Arguments and typed bindings supplied by the owning domain. Routing, class,
/// schema version and explanatory text have no caller-supplied home here: the
/// adapter gets them from the trusted catalog and schema context.
#[derive(Default)]
pub struct ContinuationSpec {
    pub args: BTreeMap<String, JsonValue>,
    pub anchor: Option<String>,
    pub key: ActionKey,
    pub bindings: ActionBindings,
}
impl fmt::Debug for ContinuationSpec {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ContinuationSpec").finish_non_exhaustive()
    }
}

/// A current-policy-checked handoff to the consuming surface, not a dispatch or
/// durable authorization token. Anchor and origin metadata are deliberately
/// separate from domain arguments and must travel with the invocation.
///
/// `SurfaceCatalog::render_argv(invocation())` renders domain/shared options
/// only. It is not a complete anchored CLI call: BD-045 must also carry the
/// anchor (`--as-of`) and the applicable transport bindings. Cached or decoded
/// actions must pass `resolve_action` again before use under a new caller or cut.
pub struct ContinuationInvocation {
    invocation: ParsedCommand,
    anchor: Option<String>,
    bindings: ActionBindings,
    key: Option<Key>,
}
impl ContinuationInvocation {
    pub fn invocation(&self) -> &ParsedCommand { &self.invocation }
    pub fn anchor(&self) -> Option<&str> { self.anchor.as_deref() }
    pub fn bindings(&self) -> &ActionBindings { &self.bindings }
    pub fn key(&self) -> Option<&Key> { self.key.as_ref() }
}
impl fmt::Debug for ContinuationInvocation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ContinuationInvocation")
            .field("verb", &self.invocation.verb_id()).finish_non_exhaustive()
    }
}

/// Payload-free local diagnostics, or the owning policy's unchanged refusal.
/// Unauthorized outcomes retain their typed refusal for the refusal renderer;
/// Debug/Display never print its evidence, fixes, arguments or explanatory text.
pub enum ContinuationError {
    Surface(SurfaceError),
    Refused(VerbError),
    Unauthorized(Refusal),
    BindingMismatch,
    NotCallable,
}
impl ContinuationError {
    pub fn refusal_code(&self) -> Option<u16> {
        match self {
            Self::Refused(error) => error.refusal_code(),
            Self::Unauthorized(refusal) => Some(refusal.code()),
            _ => None,
        }
    }
}
impl From<SurfaceError> for ContinuationError {
    fn from(error: SurfaceError) -> Self { Self::Surface(error) }
}
impl From<VerbError> for ContinuationError {
    fn from(error: VerbError) -> Self { Self::Refused(error) }
}
impl fmt::Debug for ContinuationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Surface(error) => f.debug_tuple("Surface").field(error).finish(),
            Self::Refused(error) => f.debug_tuple("Refused").field(error).finish(),
            Self::Unauthorized(refusal) => f.debug_struct("Unauthorized")
                .field("code", &refusal.code()).finish_non_exhaustive(),
            Self::BindingMismatch => f.write_str("BindingMismatch"),
            Self::NotCallable => f.write_str("NotCallable"),
        }
    }
}
impl fmt::Display for ContinuationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Surface(error) => error.fmt(f),
            Self::Refused(error) => error.fmt(f),
            Self::Unauthorized(refusal) => write!(f, "FPLINE-REF-{:03}", refusal.code()),
            Self::BindingMismatch => f.write_str("continuation disagrees with its registered contract or bindings"),
            Self::NotCallable => f.write_str("wait or terminal disposition is not a callable continuation"),
        }
    }
}
impl std::error::Error for ContinuationError {}

impl<H> SurfaceCatalog<H> {
    /// Generate an eligible wire action using only installed catalog metadata.
    /// The policy callback sees the exact normalized invocation and all anchor,
    /// key and origin bindings; it must check current entitlement to those inputs,
    /// including any filing-scope, lifecycle or disclosure restrictions. No
    /// callback or registry constructor authenticates a session on its own.
    pub fn suggest_action<A>(&self, verb: &str, spec: ContinuationSpec,
        context: &ContinuationContext<'_>, authorize: A) -> Result<Action, ContinuationError>
    where A: FnOnce(&VerbRow, &ContinuationInvocation) -> Result<(), Refusal>,
    {
        let command = self.command(verb)?;
        let envelope_context = checked_context(command, context)?;
        // Action::from_registry bounds in-process values before cloning them.
        let action = Action::from_registry(&command.row, ActionSpec {
            schema_version: context.schema_version, args: spec.args, anchor: spec.anchor,
            route: command.route.clone(), key: spec.key, bindings: spec.bindings,
            why: command.binding.description.clone(),
        }, &envelope_context).map_err(wire_error)?;
        let resolved = self.resolve_action(&action, context, authorize)?;
        // Emit the same arguments the policy checked, including the resolved key
        // and supported metadata fields. Retain KeySpec as KeySpec on the wire.
        Action::from_registry(&command.row, ActionSpec {
            schema_version: context.schema_version,
            args: resolved.invocation.into_arguments(), anchor: resolved.anchor,
            route: command.route.clone(), key: action.key().clone(), bindings: resolved.bindings,
            why: command.binding.description.clone(),
        }, &envelope_context).map_err(wire_error)
    }

    /// Re-admit a decoded or previously generated action against the current
    /// catalog, authenticated session, schema version and policy. The untrusted
    /// action cannot choose its route, class, handler, explanatory text or schema.
    /// The returned invocation resolves only against this catalog's digest.
    ///
    /// This performs local structural checks before calling policy, and makes no
    /// key lookup, object read or write. A policy refusal is returned unchanged;
    /// there is no successful result or handler invocation on the denied path.
    pub fn resolve_action<A>(&self, action: &Action, context: &ContinuationContext<'_>,
        authorize: A) -> Result<ContinuationInvocation, ContinuationError>
    where A: FnOnce(&VerbRow, &ContinuationInvocation) -> Result<(), Refusal>,
    {
        if matches!(action.disposition(), Disposition::AwaitOutcome | Disposition::Terminal) {
            return Err(ContinuationError::NotCallable);
        }
        let command = self.command(action.verb_id().ok_or(ContinuationError::BindingMismatch)?)?;
        let envelope_context = checked_context(command, context)?;
        if action.why() != command.binding.description {
            return Err(ContinuationError::BindingMismatch);
        }
        action.authorize(&command.row, command.route.as_ref(), &envelope_context)
            .map_err(wire_error)?;
        // A public Action is immutable, but the bounded encoder also protects
        // this clone if a future constructor accepts new in-process values.
        json::encode_object(action.args()).map_err(wire_error)?;
        let mut args = action.args().clone();
        let (key, predecessor) = resolve_key(action.key(), context)?;
        if let Some(key) = &key {
            if let Some(JsonValue::String(supplied)) = args.get("key")
                && context.key_families.parse(supplied)?.world() != context.world
            { return Err(VerbError::WorldMismatch.into()); }
            merge_argument(&mut args, "key", &key.to_string())?;
        }
        if let Some(previous) = predecessor {
            merge_argument(&mut args, "supersede", &previous.to_string())?;
        }
        if let Some(previous) = args.get("supersede") {
            let previous = previous.as_str().ok_or(ContinuationError::BindingMismatch)?;
            let previous = context.key_families.parse(previous)?;
            if previous.world() != context.world { return Err(VerbError::WorldMismatch.into()); }
            if key.as_ref().is_none_or(|key| !key.succeeds(&previous)) {
                return Err(VerbError::StaleAnchor.into());
            }
        }
        if let Some(origin) = &action.bindings().workflow_ref {
            if !command.binding.workflow_ref { return Err(ContinuationError::BindingMismatch); }
            merge_argument(&mut args, "workflow_ref", origin)?;
        }
        // Out-of-band metadata stays out-of-band when the domain schema has no
        // matching property. When it does, there is precisely one equal value.
        for (name, value) in [
            ("anchor", action.anchor()),
            ("workflow_run", action.bindings().workflow_run.as_deref()),
            ("episode", action.bindings().episode.as_deref()),
            ("decision_point", action.bindings().decision_point.as_deref()),
            ("cursor", action.bindings().cursor.as_deref()),
        ] {
            if let Some(value) = value
                && command.binding.input.arguments.iter().any(|argument| argument.name == name)
            { merge_argument(&mut args, name, value)?; }
        }
        let invocation = self.validate_input(&command.row.id, args)?;
        let result = ContinuationInvocation { invocation,
            anchor: action.anchor().map(str::to_owned), bindings: action.bindings().clone(), key };
        authorize(&command.row, &result).map_err(ContinuationError::Unauthorized)?;
        Ok(result)
    }
}

fn checked_context<'a>(command: &Command, context: &ContinuationContext<'a>)
    -> Result<ActionContext<'a>, ContinuationError>
{
    if context.schema_version == 0 || context.input_schema != command.row.input_schema {
        return Err(ContinuationError::BindingMismatch);
    }
    let mode = match context.mode {
        Mode::Gym => fpline_registry::Mode::Gym,
        Mode::Shadow => fpline_registry::Mode::Shadow,
        Mode::LiveAdvisory => fpline_registry::Mode::Live,
    };
    if !command.row.modes.contains(&mode) { return Err(VerbError::WorldMismatch.into()); }
    let reserved = command.row.class == VerbClass::Record && command.row.required_principal.is_some();
    if command.row.class == VerbClass::Admin && context.surface != Surface::InteractiveHuman
        || reserved && !matches!(context.surface, Surface::InteractiveHuman | Surface::Service)
        || context.surface == Surface::Mcp && command.route.is_none()
        || command.row.required_principal.as_ref().is_some_and(|principal| principal != context.principal)
    { return Err(VerbError::MintSurface.into()); }
    Ok(ActionContext { world: context.world, mode: context.mode, principal: context.principal,
        interactive: context.surface == Surface::InteractiveHuman,
        expected_schema_version: context.schema_version })
}

fn resolve_key(key: &ActionKey, context: &ContinuationContext<'_>)
    -> Result<(Option<Key>, Option<Key>), ContinuationError>
{
    let (wire, previous) = match key {
        ActionKey::None => return Ok((None, None)),
        ActionKey::Bound(key) => (key.clone(), None),
        ActionKey::Spec(spec) => (spec.bind(context.world).map_err(wire_error)?, spec.supersede_key()),
    };
    let key = context.key_families.parse(&wire.to_string())?;
    let previous = previous.map(|key| context.key_families.parse(&key.to_string())).transpose()?;
    if previous.as_ref().is_some_and(|previous| !key.succeeds(previous)) {
        return Err(VerbError::StaleAnchor.into());
    }
    Ok((Some(key), previous))
}

fn merge_argument(args: &mut BTreeMap<String, JsonValue>, name: &str, value: &str)
    -> Result<(), ContinuationError>
{
    let value = JsonValue::string(value);
    if args.get(name).is_some_and(|existing| existing != &value) {
        return Err(ContinuationError::BindingMismatch);
    }
    args.insert(name.into(), value);
    Ok(())
}

fn wire_error(error: EnvelopeError) -> ContinuationError {
    match error {
        EnvelopeError::WorldMismatch => VerbError::WorldMismatch.into(),
        EnvelopeError::Limit => SurfaceError::Limit.into(),
        _ => ContinuationError::BindingMismatch,
    }
}
