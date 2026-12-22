//! Registry-derived discovery and argument parsing (BD-044).
//!
//! A catalog contains installed handler handles, never synthetic handler names
//! advertised as shipped commands. Parsing and handle resolution grant no
//! authority and perform no dispatch. Authentication, normalization, key-family
//! admission and durable writes remain with the consuming service.
mod input;
pub use input::{Argument, ArgumentKind, InputContract};
mod action;
pub use action::{ContinuationContext, ContinuationError, ContinuationInvocation, ContinuationSpec};

use crate::{Digest, VerbClass, VerbRow};
use fpline_envelope::{IdempotencyKey, JsonValue, McpRoute, json};
use fpline_registry::{RefusalRow, Registry, Rows, VerbEffect, hash};
use std::{collections::{BTreeMap, BTreeSet}, fmt};

const WORDS: &[&str] = &[
    "show", "list", "get", "run", "check", "diff", "explain", "prepare", "register",
    "verify", "harvest", "status", "start", "step", "close", "withdraw", "reconcile",
    "resolve", "mint",
];
const NOUNS: &[&str] = &[
    "trench", "plumb", "hydrotest", "faceplate", "coupon",
    "alignment", "assay", "linepack", "prover", "hub", "firm", "gasday", "batch", "tariff",
    "cushion", "cryo", "pigtrap", "girth", "hoop", "console", "tailboard", "blowdown",
    "books", "manifold", "openseason", "dealroom", "stamp", "survey", "world", "principal",
    "wall", "effect", "auth", "claim", "legal", "filing", "forecast", "calibration", "monitor",
    "case", "refclass", "sufficiency", "anchor", "obligation", "replay", "repair", "stack",
    "sim", "cert", "lane", "units", "time", "gym", "ratebase", "gate", "oracle", "reg",
    "log", "packet", "company", "question", "org", "memo", "watch", "open", "workflow", "doctor",
];
const SHARED: &[&str] = &["key", "workflow_ref", "supersede", "review_answers"];
const RESERVED_RECORDS: &[&str] = &[
    "gate.register", "gate.decision.register", "open.resolve", "survey.source.harvest",
    "survey.raw.register", "survey.slot.register", "survey.roster.register",
    "survey.pack_state.register", "survey.pack-state.register", "manifold.trial.register", "gym.advisory.register",
];
const RESERVED_ADMIN: &[&str] = &[
    "auth.mint", "repair.run", "replay.restore.run", "effect.review.register", "stamp.act.register",
];

/// Diagnostics contain no submitted argument, key, protected body or locator.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SurfaceError {
    WrongRegistry, InvalidBinding, MissingBinding, MissingHandler, MissingSchema,
    MissingRefusal, DuplicateBinding, InvalidVocabulary, RouteConflict, ToolCollision,
    ClusterLimit, ReservedSurface, UnknownVerb, UnknownArgument, MissingArgument,
    DuplicateArgument, InvalidArgument, UndeclaredRefusal, CatalogMismatch, Limit,
}
impl SurfaceError {
    /// These pure parser/catalog diagnostics are usage errors, not new refusal codes.
    pub const fn exit_code(self) -> u8 { 2 }
}
impl fmt::Display for SurfaceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::WrongRegistry => "surface requires verb and refusal registries",
            Self::InvalidBinding => "invalid surface schema or binding",
            Self::MissingBinding => "registry verb lacks a surface binding",
            Self::MissingHandler => "surface binding has no installed handler",
            Self::MissingSchema => "surface binding lacks its registered schema",
            Self::MissingRefusal => "declared refusal is absent from the refusal registry",
            Self::DuplicateBinding => "duplicate surface or schema binding",
            Self::InvalidVocabulary => "command is outside the registered vocabulary",
            Self::RouteConflict => "overlapping command or prepare route",
            Self::ToolCollision => "multiple verbs produce the same MCP tool name",
            Self::ClusterLimit => "MCP cluster exceeds seven tools",
            Self::ReservedSurface => "reserved verb cannot be exposed on this surface",
            Self::UnknownVerb => "command is not registered in this catalog",
            Self::UnknownArgument => "argument is not registered for this command",
            Self::MissingArgument => "required argument is missing",
            Self::DuplicateArgument => "argument was supplied more than once",
            Self::InvalidArgument => "argument does not satisfy the input contract",
            Self::UndeclaredRefusal => "handler refusal is not declared by its verb",
            Self::CatalogMismatch => "parsed invocation belongs to another catalog",
            Self::Limit => "surface input or generated artifact exceeds its bound",
        })
    }
}
impl std::error::Error for SurfaceError {}

/// The owner supplies trusted descriptions and schemas alongside real handler
/// handles. No field here comes from response text or submitted domain arguments.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CommandBinding {
    pub verb_id: String,
    pub handler_id: String,
    pub description: String,
    pub input: InputContract,
    /// Enable the common workflow option only where the owner can resolve it.
    pub workflow_ref: bool,
    /// Every prepare names its family stage; other classes must leave this None.
    pub prepare_stage: Option<String>,
}

/// An offline output contract with its own ID and local, acyclic definitions.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OutputSchema {
    pub id: String,
    pub document: JsonValue,
}

// Admission checks for the catalog's Draft 2020-12 subset. Walk even unused
// definitions. Never resolve a reference through the filesystem or network.
fn validate_output(root: &JsonValue) -> Result<(), SurfaceError> {
    fn target(reference: &JsonValue) -> Result<&str, SurfaceError> {
        reference.as_str().and_then(|s| s.strip_prefix("#/$defs/"))
            .filter(|s| !s.is_empty() && !s.contains(['/', '~', '%']))
            .ok_or(SurfaceError::InvalidBinding)
    }
    fn visit<'a>(node: &'a JsonValue, root: &'a JsonValue, depth: usize,
        active: &mut BTreeSet<&'a str>, done: &mut BTreeSet<&'a str>) -> Result<(), SurfaceError>
    {
        if depth > json::MAX_DEPTH { return Err(SurfaceError::Limit); }
        match node {
            JsonValue::Object(fields) => {
                if fields.contains_key("$dynamicRef")
                    || (depth != 0 && (fields.contains_key("$id") || fields.contains_key("$defs")))
                { return Err(SurfaceError::InvalidBinding); }
                if let Some(reference) = fields.get("$ref") {
                    let name = target(reference)?;
                    if !done.contains(name) {
                        let def = root.get("$defs").and_then(|defs| defs.get(name))
                            .ok_or(SurfaceError::MissingSchema)?;
                        if !active.insert(name) { return Err(SurfaceError::InvalidBinding); }
                        visit(def, root, depth + 1, active, done)?;
                        active.remove(name);
                        done.insert(name);
                    }
                }
                for child in fields.values() { visit(child, root, depth + 1, active, done)?; }
            }
            JsonValue::Array(items) => {
                for item in items { visit(item, root, depth + 1, active, done)?; }
            }
            _ => {}
        }
        Ok(())
    }
    // Every success alternative must demand actual data. Required properties
    // must constrain values even through a local reference or nullable union.
    fn substantive(node: &JsonValue, root: &JsonValue, payload: bool, budget: &mut usize) -> bool {
        if *budget == 0 { return false; }
        *budget -= 1;
        if let Some(name) = node.get("$ref").and_then(|r| target(r).ok()) {
            return root.get("$defs").and_then(|defs| defs.get(name))
                .is_some_and(|def| substantive(def, root, payload, budget));
        }
        if !payload && (node.get("type").is_some() || node.get("const").is_some()
            || matches!(node.get("enum"), Some(JsonValue::Array(values)) if !values.is_empty()))
        { return true; }
        if payload && let Some(JsonValue::Array(names)) = node.get("required")
            && let Some(JsonValue::Object(properties)) = node.get("properties")
        {
            return !names.is_empty() && names.iter().all(|name| name.as_str()
                .and_then(|key| properties.get(key))
                .is_some_and(|schema| substantive(schema, root, false, budget)));
        }
        ["oneOf", "anyOf"].iter().any(|key| matches!(node.get(key),
            Some(JsonValue::Array(arms)) if !arms.is_empty()
                && arms.iter().all(|arm| substantive(arm, root, payload, budget))))
    }
    if let Some(defs) = root.get("$defs")
        && !matches!(defs, JsonValue::Object(entries) if entries.values()
            .all(|def| matches!(def, JsonValue::Object(obj) if !obj.is_empty())))
    { return Err(SurfaceError::InvalidBinding); }
    visit(root, root, 0, &mut BTreeSet::new(), &mut BTreeSet::new())?;
    let mut budget = 4096;
    if !substantive(root, root, true, &mut budget) { return Err(SurfaceError::InvalidBinding); }
    Ok(())
}

#[derive(Clone, Debug)]
struct Command {
    row: VerbRow,
    binding: CommandBinding,
    words: Vec<String>,
    route: Option<McpRoute>,
}

/// An input that passed the shared shape/key syntax checks. This is neither an
/// authorized action nor CanonicalRequest: the domain owner must still resolve
/// typed origins and remove transport fields before computing request identity.
#[derive(Clone, Eq, PartialEq)]
pub struct ParsedCommand {
    catalog: Digest,
    verb: String,
    handler: String,
    arguments: BTreeMap<String, JsonValue>,
}
impl ParsedCommand {
    pub fn verb_id(&self) -> &str { &self.verb }
    pub fn handler_id(&self) -> &str { &self.handler }
    pub fn arguments(&self) -> &BTreeMap<String, JsonValue> { &self.arguments }
    pub fn into_arguments(self) -> BTreeMap<String, JsonValue> { self.arguments }
}
impl fmt::Debug for ParsedCommand {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ParsedCommand").field("verb", &self.verb).finish_non_exhaustive()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DocsFilter<'a> { All, Verb(&'a str), Noun(&'a str), Cluster(&'a str) }

/// H is the consuming service's actual dispatch handle (for example a function
/// pointer or a typed handler enum). The library stores and resolves it, but does
/// not invoke it. A name without a corresponding handle fails construction.
pub struct SurfaceCatalog<H> {
    commands: BTreeMap<String, Command>,
    handlers: BTreeMap<String, H>,
    outputs: BTreeMap<String, JsonValue>,
    refusals: BTreeMap<u16, RefusalRow>,
    registry_digest: Digest,
    refusal_digest: Digest,
    digest: Digest,
}

impl<H> SurfaceCatalog<H> {
    pub fn new(verbs: &Registry, refusals: &Registry, bindings: Vec<CommandBinding>,
        handlers: BTreeMap<String, H>, outputs: Vec<OutputSchema>) -> Result<Self, SurfaceError>
    {
        let (Rows::Verbs(rows), Rows::Refusals(refusal_rows)) = (verbs.rows(), refusals.rows()) else {
            return Err(SurfaceError::WrongRegistry);
        };
        if rows.is_empty() || rows.len() > 512 || bindings.len() > 512 || outputs.len() > 512 {
            return Err(SurfaceError::Limit);
        }
        let mut by_binding = BTreeMap::new();
        for binding in bindings {
            if by_binding.insert(binding.verb_id.clone(), binding).is_some() {
                return Err(SurfaceError::DuplicateBinding);
            }
        }
        let mut output_docs = BTreeMap::new();
        let mut output_bytes = 0usize;
        for output in outputs {
            add_size(&mut output_bytes, &output.document)?;
            if !checked_text(&output.id)
                || output.document.get("$id").and_then(JsonValue::as_str) != Some(output.id.as_str())
                || output.document.get("type").and_then(JsonValue::as_str) != Some("object")
            { return Err(SurfaceError::InvalidBinding); }
            validate_output(&output.document)?;
            if output_docs.insert(output.id, output.document).is_some() {
                return Err(SurfaceError::DuplicateBinding);
            }
        }
        let refusal_map: BTreeMap<_, _> = refusal_rows.iter().map(|r| (r.code, r.clone())).collect();
        let mut commands = BTreeMap::new();
        let mut clusters = BTreeMap::<String, usize>::new();
        let mut tool_names = BTreeSet::new();
        let mut prepares = BTreeSet::new();
        let mut input_schemas = BTreeMap::new();
        for row in rows {
            let words: Vec<_> = fpline_registry::cli_command_words(&row.id).map(str::to_owned).collect();
            if row.id != "explain.id" && (words.len() < 2 || !NOUNS.contains(&words[0].as_str())
                || (!WORDS.contains(&words[words.len() - 1].as_str())
                    && !matches!(row.id.as_str(), "filing.query" | "forecast.receipt.record")))
            {
                return Err(SurfaceError::InvalidVocabulary);
            }
            let mut binding = by_binding.remove(&row.id).ok_or(SurfaceError::MissingBinding)?;
            if !checked_text(&binding.description) || !identifier(&binding.handler_id)
                || binding.input.id != row.input_schema
                || binding.workflow_ref && !matches!(row.class, VerbClass::Prepare | VerbClass::Record)
            { return Err(SurfaceError::InvalidBinding); }
            if !handlers.contains_key(&binding.handler_id) { return Err(SurfaceError::MissingHandler); }
            if !output_docs.contains_key(&row.output_schema) { return Err(SurfaceError::MissingSchema); }
            if row.refusals.iter().any(|code| !refusal_map.contains_key(code)) {
                return Err(SurfaceError::MissingRefusal);
            }
            match (row.class, binding.prepare_stage.as_deref()) {
                (VerbClass::Prepare, Some(stage)) if identifier(stage) => {
                    let family = row.key_family.as_ref().ok_or(SurfaceError::InvalidBinding)?;
                    if !prepares.insert((family.clone(), stage.to_owned())) {
                        return Err(SurfaceError::RouteConflict);
                    }
                },
                (VerbClass::Prepare, _) => return Err(SurfaceError::InvalidBinding),
                (_, None) => {},
                _ => return Err(SurfaceError::InvalidBinding),
            }
            if binding.input.arguments.iter().any(|a| SHARED.contains(&a.name.as_str())) {
                return Err(SurfaceError::InvalidBinding);
            }
            if matches!(row.class, VerbClass::Prepare | VerbClass::Record | VerbClass::Admin) {
                binding.input.arguments.push(Argument::shared("key", ArgumentKind::String, true,
                    "Explicit world-first idempotency key; no key is generated by the parser."));
            }
            if binding.workflow_ref {
                binding.input.arguments.push(Argument::shared("workflow_ref", ArgumentKind::String, false,
                    "Origin resolved by the owning workflow handler before key admission."));
            }
            if row.class == VerbClass::Prepare && row.effect == VerbEffect::Effect {
                binding.input.arguments.push(Argument::shared("supersede", ArgumentKind::String, false,
                    "Exact predecessor key; lifecycle eligibility is checked by the effect owner."));
                binding.input.arguments.push(Argument::shared("review_answers", ArgumentKind::Object, false,
                    "Structured answers for the owning effect's review schema."));
            } else if row.id == "effect.reconcile" && row.class == VerbClass::Prepare
                && row.effect == VerbEffect::Record {
                binding.input.arguments.push(Argument::shared("supersede", ArgumentKind::String, false,
                    "Exact prior nonterminal reconcile key for the next probe generation."));
            }
            binding.input.normalize()?;
            let input = json::encode(&binding.input.schema()).map_err(|_| SurfaceError::Limit)?;
            if input_schemas.insert(binding.input.id.clone(), input.clone()).is_some_and(|prior| prior != input) {
                return Err(SurfaceError::InvalidBinding);
            }
            if let Some(output) = output_docs.get(&binding.input.id)
                && json::encode(output).map_err(|_| SurfaceError::Limit)? != input
            { return Err(SurfaceError::InvalidBinding); }
            let reserved = row.class == VerbClass::Admin
                || row.class == VerbClass::Record && (row.required_principal.is_some()
                    || RESERVED_RECORDS.contains(&row.id.as_str()));
            if RESERVED_RECORDS.contains(&row.id.as_str())
                && (row.class != VerbClass::Record || row.required_principal.is_none())
            { return Err(SurfaceError::ReservedSurface); }
            if RESERVED_ADMIN.contains(&row.id.as_str()) && row.class != VerbClass::Admin {
                return Err(SurfaceError::ReservedSurface);
            }
            let route = if row.mcp_cluster == "none" {
                if !reserved { return Err(SurfaceError::ReservedSurface); }
                None
            } else {
                if reserved { return Err(SurfaceError::ReservedSurface); }
                let tool = row.id.replace('.', "_");
                if !mcp_name(&row.mcp_cluster) || !mcp_name(&tool) {
                    return Err(SurfaceError::InvalidBinding);
                }
                if !tool_names.insert(tool.clone()) {
                    return Err(SurfaceError::ToolCollision);
                }
                let count = clusters.entry(row.mcp_cluster.clone()).or_default();
                *count += 1;
                if *count > 7 { return Err(SurfaceError::ClusterLimit); }
                Some(McpRoute { cluster: row.mcp_cluster.clone(), tool })
            };
            commands.insert(row.id.clone(), Command { row: row.clone(), binding, words, route });
        }
        if !by_binding.is_empty() { return Err(SurfaceError::UnknownVerb); }
        if output_docs.keys().any(|id| !rows.iter().any(|row| row.output_schema == *id)) {
            return Err(SurfaceError::InvalidBinding);
        }
        let mut paths: Vec<_> = commands.values().map(|c| &c.words).collect();
        paths.sort();
        if paths.windows(2).any(|pair| pair[1].starts_with(pair[0])) {
            return Err(SurfaceError::RouteConflict);
        }
        // Bind every generated input/output byte and registry pin, not function
        // addresses. The candidate binary/handler implementation needs its own
        // service qualification and is not inferred from this content digest.
        let mut result = Self { commands, handlers, outputs: output_docs, refusals: refusal_map,
            registry_digest: verbs.digest(), refusal_digest: refusals.digest(), digest: hash(b"") };
        let body = result.document(DocsFilter::All, false)?;
        let bytes = json::encode(&body).map_err(|_| SurfaceError::Limit)?;
        let mut preimage = b"franken_pipelines.surfaces.v1\0".to_vec();
        preimage.extend_from_slice(&bytes);
        result.digest = hash(&preimage);
        Ok(result)
    }

    pub fn digest(&self) -> Digest { self.digest }

    pub fn input_schema(&self, verb: &str) -> Result<JsonValue, SurfaceError> {
        Ok(self.command(verb)?.binding.input.schema())
    }

    /// Resolve a complete installed CLI path without parsing invocation arguments.
    pub fn verb_for_path(&self, words: &[&str]) -> Option<&str> {
        self.commands.values()
            .find(|command| command.words.iter().map(String::as_str).eq(words.iter().copied()))
            .map(|command| command.row.id.as_str())
    }

    /// Registered output contract for discovery and the CLI's --schema path.
    pub fn output_schema(&self, verb: &str) -> Result<&JsonValue, SurfaceError> {
        let command = self.command(verb)?;
        self.outputs.get(&command.row.output_schema).ok_or(SurfaceError::MissingSchema)
    }

    /// The route passed to envelope Action::authorize comes from this lookup,
    /// never from decoded response JSON. This lookup authenticates no caller.
    pub fn mcp_route(&self, verb: &str) -> Result<Option<&McpRoute>, SurfaceError> {
        Ok(self.command(verb)?.route.as_ref())
    }

    pub fn validate_refusal(&self, verb: &str, code: u16) -> Result<&RefusalRow, SurfaceError> {
        if !self.command(verb)?.row.refusals.contains(&code) {
            return Err(SurfaceError::UndeclaredRefusal);
        }
        self.refusals.get(&code).ok_or(SurfaceError::MissingRefusal)
    }

    pub fn parse_cli(&self, argv: &[String]) -> Result<ParsedCommand, SurfaceError> {
        if argv.len() > 256 || argv.iter().try_fold(0usize, |n, s| n.checked_add(s.len()))
            .is_none_or(|n| n > json::MAX_BYTES)
        { return Err(SurfaceError::Limit); }
        if argv.iter().any(|word| word.contains('\0')) { return Err(SurfaceError::InvalidArgument); }
        if argv.first().map(String::as_str) != Some("fpline") { return Err(SurfaceError::UnknownVerb); }
        let command = self.commands.values().find(|c| argv[1..].starts_with(&c.words))
            .ok_or(SurfaceError::UnknownVerb)?;
        let args = command.binding.input.parse(&argv[command.words.len() + 1..])?;
        self.validate_input(&command.row.id, args)
    }

    /// JSON/MCP callers use the same schema and checks as CLI callers.
    pub fn validate_input(&self, verb: &str, args: BTreeMap<String, JsonValue>)
        -> Result<ParsedCommand, SurfaceError>
    {
        let command = self.command(verb)?;
        command.binding.input.validate(&args)?;
        validate_keys(command, &args)?;
        Ok(ParsedCommand { catalog: self.digest, verb: verb.into(),
            handler: command.binding.handler_id.clone(), arguments: args })
    }

    /// Resolve an installed handle only for an invocation parsed by this catalog.
    /// The service must authorize the invocation before invoking the handle.
    pub fn handler_for(&self, invocation: &ParsedCommand) -> Result<&H, SurfaceError> {
        self.check_invocation(invocation)?;
        self.handlers.get(&invocation.handler).ok_or(SurfaceError::MissingHandler)
    }

    /// Lossless argv, not an executed command or an eligible next-action grant.
    pub fn render_argv(&self, invocation: &ParsedCommand) -> Result<Vec<String>, SurfaceError> {
        let command = self.check_invocation(invocation)?;
        let mut argv = vec!["fpline".into()];
        argv.extend(command.words.iter().cloned());
        argv.extend(command.binding.input.render(&invocation.arguments)?);
        Ok(argv)
    }

    pub fn robot_docs(&self, filter: DocsFilter<'_>) -> Result<Vec<u8>, SurfaceError> {
        json::encode(&self.document(filter, true)?).map_err(|_| SurfaceError::Limit)
    }

    /// Standard tool definitions grouped by the registry's stable cluster name.
    /// Every tool carries the identical input schema exposed to CLI discovery.
    pub fn mcp_tools(&self) -> Result<Vec<u8>, SurfaceError> {
        let mut clusters = BTreeMap::<String, Vec<JsonValue>>::new();
        let mut bytes = 0usize;
        for command in self.commands.values() {
            let Some(route) = &command.route else { continue; };
            let tool = object([
                ("name", JsonValue::string(&route.tool)),
                ("description", JsonValue::string(&command.binding.description)),
                ("inputSchema", command.binding.input.schema()),
                ("outputSchema", self.outputs[&command.row.output_schema].clone()),
                ("_meta", object([
                    ("verb_id", JsonValue::string(&command.row.id)),
                    ("class", JsonValue::string(command.row.class.as_str())),
                    ("catalog_digest", JsonValue::string(self.digest.to_string())),
                ])),
            ]);
            add_size(&mut bytes, &tool)?;
            clusters.entry(route.cluster.clone()).or_default().push(tool);
        }
        json::encode(&JsonValue::Object(clusters.into_iter()
            .map(|(name, tools)| (name, JsonValue::Array(tools))).collect()))
            .map_err(|_| SurfaceError::Limit)
    }

    /// Discovery data; the TUI still filters through authenticated current policy.
    pub fn tui_palette(&self) -> Result<Vec<u8>, SurfaceError> {
        let values = limited_values(self.commands.values().filter(|c| c.row.tui_view != "none")
            .map(|c| object([
                ("verb_id", JsonValue::string(&c.row.id)),
                ("view", JsonValue::string(&c.row.tui_view)),
                ("description", JsonValue::string(&c.binding.description)),
                ("class", JsonValue::string(c.row.class.as_str())),
                ("modes", JsonValue::Array(c.row.modes.iter().map(|m| JsonValue::string(m.as_str())).collect())),
                ("required_principal", optional(c.row.required_principal.as_deref())),
                ("input_schema", c.binding.input.schema()),
            ])))?;
        json::encode(&JsonValue::Array(values)).map_err(|_| SurfaceError::Limit)
    }

    /// Examples precede argument metadata and refusal definitions. Fix templates
    /// are not rendered as callable commands without a current eligibility check.
    pub fn help(&self, verb: &str) -> Result<String, SurfaceError> {
        let command = self.command(verb)?;
        let mut text = String::new();
        text.push_str("Examples:\n");
        for example in &command.row.examples {
            text.push_str("  ");
            text.push_str(&example.argv.iter().map(|s| shell_word(s)).collect::<Vec<_>>().join(" "));
            text.push('\n');
        }
        text.push_str("\nArguments:\n");
        for arg in &command.binding.input.arguments {
            let name = if arg.position.is_some() { arg.name.clone() } else { arg.option() };
            text.push_str(&format!("  {name}{}: {}", if arg.required { " (required)" } else { "" }, arg.description));
            if let Some(unit) = &arg.unit { text.push_str(&format!("; unit={unit}")); }
            if let Some(basis) = &arg.basis { text.push_str(&format!("; basis={basis}")); }
            text.push('\n');
        }
        text.push_str("\nRefusals:\n");
        for code in &command.row.refusals {
            let refusal = &self.refusals[code];
            text.push_str(&format!("  FPLINE-REF-{:03} {} (exit {}): {}\n",
                code, refusal.title, refusal.exit, refusal.why));
        }
        if text.len() > json::MAX_BYTES { return Err(SurfaceError::Limit); }
        Ok(text)
    }

    fn command(&self, verb: &str) -> Result<&Command, SurfaceError> {
        self.commands.get(verb).ok_or(SurfaceError::UnknownVerb)
    }

    fn check_invocation(&self, invocation: &ParsedCommand) -> Result<&Command, SurfaceError> {
        if invocation.catalog != self.digest { return Err(SurfaceError::CatalogMismatch); }
        let command = self.command(&invocation.verb)?;
        if command.binding.handler_id != invocation.handler { return Err(SurfaceError::CatalogMismatch); }
        Ok(command)
    }

    fn document(&self, filter: DocsFilter<'_>, include_digest: bool) -> Result<JsonValue, SurfaceError> {
        let commands = limited_values(self.commands.values().filter(|command| match filter {
            DocsFilter::All => true,
            DocsFilter::Verb(verb) => command.row.id == verb,
            DocsFilter::Noun(noun) => command.words[0] == noun,
            DocsFilter::Cluster(cluster) => command.route.as_ref().is_some_and(|r| r.cluster == cluster),
        }).map(|c| object([
            ("id", JsonValue::string(&c.row.id)),
            ("description", JsonValue::string(&c.binding.description)),
            ("handler", JsonValue::string(&c.binding.handler_id)),
            ("class", JsonValue::string(c.row.class.as_str())),
            ("effect", JsonValue::string(c.row.effect.as_str())),
            ("key_family", optional(c.row.key_family.as_deref())),
            ("prepare_stage", optional(c.binding.prepare_stage.as_deref())),
            ("modes", JsonValue::Array(c.row.modes.iter().map(|m| JsonValue::string(m.as_str())).collect())),
            ("input_schema", c.binding.input.schema()),
            ("output_schema", self.outputs[&c.row.output_schema].clone()),
            ("mcp_cluster", c.route.as_ref().map_or(JsonValue::Null, |r| JsonValue::string(&r.cluster))),
            ("mcp_tool", c.route.as_ref().map_or(JsonValue::Null, |r| JsonValue::string(&r.tool))),
            ("tui_view", JsonValue::string(&c.row.tui_view)),
            ("required_principal", optional(c.row.required_principal.as_deref())),
            ("examples", JsonValue::Array(c.row.examples.iter().map(|e| object([
                ("description", JsonValue::string(&e.description)),
                ("argv", JsonValue::Array(e.argv.iter().map(JsonValue::string).collect())),
            ])).collect())),
            ("refusals", JsonValue::Array(c.row.refusals.iter().map(|code| {
                let row = &self.refusals[code];
                object([
                    ("code", JsonValue::unsigned(u64::from(*code))),
                    ("title", JsonValue::string(&row.title)),
                    ("why", JsonValue::string(&row.why)),
                    ("exit", JsonValue::unsigned(u64::from(row.exit))),
                    ("docs", JsonValue::string(&row.docs)),
                ])
            }).collect())),
        ])))?;
        if commands.is_empty() { return Err(SurfaceError::UnknownVerb); }
        let mut value = BTreeMap::from([
            ("schema".into(), JsonValue::string("fpline.surfaces/1")),
            ("verbs_digest".into(), JsonValue::string(self.registry_digest.to_string())),
            ("refusals_digest".into(), JsonValue::string(self.refusal_digest.to_string())),
            ("verbs".into(), JsonValue::Array(commands)),
        ]);
        if include_digest { value.insert("catalog_digest".into(), JsonValue::string(self.digest.to_string())); }
        Ok(JsonValue::Object(value))
    }
}

fn validate_keys(command: &Command, args: &BTreeMap<String, JsonValue>) -> Result<(), SurfaceError> {
    let key = args.get("key").and_then(JsonValue::as_str)
        .map(IdempotencyKey::parse).transpose().map_err(|_| SurfaceError::InvalidArgument)?;
    if key.as_ref().is_some_and(|key| Some(key.family()) != command.row.key_family.as_deref()) {
        return Err(SurfaceError::InvalidArgument);
    }
    if let Some(previous) = args.get("supersede").and_then(JsonValue::as_str) {
        let previous = IdempotencyKey::parse(previous).map_err(|_| SurfaceError::InvalidArgument)?;
        if key.as_ref().is_none_or(|key| key.world() != previous.world() || key.family() != previous.family()) {
            return Err(SurfaceError::InvalidArgument);
        }
    }
    Ok(())
}

fn identifier(text: &str) -> bool {
    !text.is_empty() && text.len() <= 128 && text.as_bytes()[0].is_ascii_lowercase()
        && text.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}
fn mcp_name(text: &str) -> bool {
    !text.is_empty() && text.len() <= 128
        && text.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-'))
}
fn checked_text(text: &str) -> bool {
    !text.is_empty() && text.len() <= 512 && !text.chars().any(char::is_control)
}
fn optional(value: Option<&str>) -> JsonValue { value.map_or(JsonValue::Null, JsonValue::string) }
fn object<const N: usize>(fields: [(&str, JsonValue); N]) -> JsonValue {
    JsonValue::Object(fields.into_iter().map(|(k, v)| (k.to_owned(), v)).collect())
}
fn shell_word(word: &str) -> String {
    if !word.is_empty() && word.bytes().all(|b| b.is_ascii_alphanumeric() || b"_./:-=,@".contains(&b)) {
        word.into()
    } else {
        format!("'{}'", word.replace('\'', "'\\''"))
    }
}

fn add_size(bytes: &mut usize, value: &JsonValue) -> Result<(), SurfaceError> {
    let size = json::encode(value).map_err(|_| SurfaceError::Limit)?.len();
    *bytes = bytes.checked_add(size).filter(|n| *n <= json::MAX_BYTES)
        .ok_or(SurfaceError::Limit)?;
    Ok(())
}

fn limited_values(values: impl Iterator<Item = JsonValue>) -> Result<Vec<JsonValue>, SurfaceError> {
    let mut bytes = 0usize;
    let mut result = Vec::new();
    for value in values {
        add_size(&mut bytes, &value)?;
        result.push(value);
    }
    Ok(result)
}
