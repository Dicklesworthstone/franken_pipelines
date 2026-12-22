//! Canonical `schema = 1` singular-table registry loaders (`BD-018`, `BD-951`, `BD-048`, `BD-096`).
//!
//! Parses `registries/{refusals,verbs,ids,flags,gates,questions}.toml` via `crate::toml::parse`
//! without weakening `Registry::load` (`BD-017`) and bridges directly into `gate_eval::GateCatalogue`,
//! `open_queue::is_registered_gate_id`, `fpline-cli`, and `fpline-service`.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

use fpline_core::Digest;
use fpline_core::hash::hash;

use crate::gate_eval::{AcceptanceClass, ClaimKind, GateCatalogue, GateStageSpec, OutcomeKind};
use crate::toml::{self, Table, Value};
use crate::{ErrorKind, RegistryError};

const EMBED_REFUSALS: &str = include_str!("../../../registries/refusals.toml");
const EMBED_VERBS: &str = include_str!("../../../registries/verbs.toml");
const EMBED_IDS: &str = include_str!("../../../registries/ids.toml");
const EMBED_FLAGS: &str = include_str!("../../../registries/flags.toml");
const EMBED_GATES: &str = include_str!("../../../registries/gates.toml");
const EMBED_QUESTIONS: &str = include_str!("../../../registries/questions.toml");
const EMBED_REPLAY_CLASSES: &str = include_str!("../../../registries/replay_classes.toml");

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CanonicalRefusalRow {
    pub code: u16,
    pub id: String,
    pub family: String,
    pub exit: u8,
    pub exit_display: String,
    pub name: String,
    pub meaning: String,
    pub owner: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CanonicalTombstoneRow {
    pub code: u16,
    pub id: String,
    pub retired_meanings: String,
    pub use_instead: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CanonicalRefusals {
    digest: Digest,
    rows: Vec<CanonicalRefusalRow>,
    by_code: BTreeMap<u16, usize>,
    tombstones: Vec<CanonicalTombstoneRow>,
    tombstone_by_code: BTreeMap<u16, usize>,
}

impl CanonicalRefusals {
    pub fn load(text: &str) -> Result<Self, RegistryError> {
        let doc = parse_canonical_header("refusals", text)?;
        let mut rows = Vec::new();
        let mut by_code = BTreeMap::new();
        for t in table_rows("refusals", &doc, "refusal", true)? {
            let code = req_u16("refusals", "<refusal>", t, "code")?;
            let id = req_str("refusals", &format!("{code}"), t, "id")?;
            let family = req_str("refusals", &id, t, "family")?;
            let (exit, exit_display) = match t.get("exit") {
                Some(Value::Int(n)) if (1..=255).contains(n) => (*n as u8, n.to_string()),
                Some(Value::Str(s)) if s == "0/8" => (8, s.clone()),
                _ => return Err(cerr("refusals", &id, "exit", ErrorKind::InvalidValue, "invalid refusal exit")),
            };
            let row = CanonicalRefusalRow {
                code,
                id: id.clone(),
                family,
                exit,
                exit_display,
                name: req_str("refusals", &id, t, "name")?,
                meaning: req_str("refusals", &id, t, "meaning")?,
                owner: req_str("refusals", &id, t, "owner")?,
            };
            if by_code.insert(code, rows.len()).is_some() {
                return Err(cerr("refusals", &id, "code", ErrorKind::DuplicateIdentity, "duplicate refusal code"));
            }
            rows.push(row);
        }
        let mut tombstones = Vec::new();
        let mut tombstone_by_code = BTreeMap::new();
        for t in table_rows("refusals", &doc, "tombstone", false)? {
            let code = req_u16("refusals", "<tombstone>", t, "code")?;
            let id = req_str("refusals", &format!("{code}"), t, "id")?;
            if by_code.contains_key(&code) {
                return Err(cerr("refusals", &id, "code", ErrorKind::DuplicateIdentity, "tombstone collides with live refusal"));
            }
            let row = CanonicalTombstoneRow {
                code,
                id: id.clone(),
                retired_meanings: req_str("refusals", &id, t, "retired_meanings")?,
                use_instead: req_str("refusals", &id, t, "use_instead")?,
            };
            if tombstone_by_code.insert(code, tombstones.len()).is_some() {
                return Err(cerr("refusals", &id, "code", ErrorKind::DuplicateIdentity, "duplicate tombstone code"));
            }
            tombstones.push(row);
        }
        Ok(Self { digest: hash(toml::canonical(&doc).as_bytes()), rows, by_code, tombstones, tombstone_by_code })
    }

    pub fn embedded() -> &'static Self {
        static CELL: OnceLock<CanonicalRefusals> = OnceLock::new();
        CELL.get_or_init(|| Self::load(EMBED_REFUSALS).expect("embedded registries/refusals.toml must validate"))
    }

    #[must_use] pub const fn digest(&self) -> Digest { self.digest }
    #[must_use] pub fn rows(&self) -> &[CanonicalRefusalRow] { &self.rows }
    #[must_use] pub fn tombstones(&self) -> &[CanonicalTombstoneRow] { &self.tombstones }
    #[must_use] pub fn by_code(&self, code: u16) -> Option<&CanonicalRefusalRow> {
        self.by_code.get(&code).and_then(|&i| self.rows.get(i))
    }
    #[must_use] pub fn tombstone(&self, code: u16) -> Option<&CanonicalTombstoneRow> {
        self.tombstone_by_code.get(&code).and_then(|&i| self.tombstones.get(i))
    }

    /// Render a `Registry::load("refusals", ...)`-compatible TOML document covering every canonical refusal.
    #[must_use]
    pub fn to_runtime_refusal_toml(&self) -> String {
        let mut out = String::from("registry = \"refusals\"\nschema_version = 1\nepoch = 1\n\n");
        for r in &self.rows {
            let retryable = matches!(r.code, 506 | 540..=543 | 561);
            let why = escape_toml_str(&r.meaning);
            let title = escape_toml_str(&r.name);
            out.push_str(&format!(
                "[[refusals]]\ncode = {}\nfamily = \"{}\"\nexit = {}\ntitle = \"{}\"\nwhy = \"{}\"\ndisposition = \"read_or_compute\"\nfix = [{{ verb = \"explain.id\", arguments = [{{ name = \"id\", kind = \"literal\", value = \"{}\" }}] }}]\nretryable = {}\ndocs = \"spec:7.6\"\n\n",
                r.code, r.family, r.exit, title, why, r.id, retryable
            ));
        }
        out
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CanonicalVerbRow {
    pub canonical: String,
    pub class: String,
    pub effect: String,
    pub modes: String,
    pub owner: String,
    pub milestone: String,
    pub draft_remap: String,
    /// An explicit "none" keeps a registrar verb off MCP. Earlier registry
    /// snapshots have no routing metadata and cannot supply a gym tool set.
    pub mcp_cluster: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RetiredVerbRow {
    pub retired: String,
    pub canonical: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CanonicalVerbs {
    digest: Digest,
    rows: Vec<CanonicalVerbRow>,
    by_canonical: BTreeMap<String, usize>,
    retired: Vec<RetiredVerbRow>,
}

impl CanonicalVerbs {
    pub fn load(text: &str) -> Result<Self, RegistryError> {
        let doc = parse_canonical_header("verbs", text)?;
        let mut rows = Vec::new();
        let mut by_canonical = BTreeMap::new();
        for t in table_rows("verbs", &doc, "verb", true)? {
            let canonical = req_str("verbs", "<verb>", t, "canonical")?;
            if by_canonical.insert(canonical.clone(), rows.len()).is_some() {
                return Err(cerr("verbs", &canonical, "canonical", ErrorKind::DuplicateIdentity, "duplicate canonical verb"));
            }
            let class = req_str("verbs", &canonical, t, "class")?;
            let valid_class = !class.trim().is_empty()
                && class.split([';', '/']).all(|p| matches!(p.trim(), "read" | "compute" | "prepare" | "record" | "admin" | "release"));
            if !valid_class {
                return Err(cerr("verbs", &canonical, "class", ErrorKind::InvalidValue, format!("invalid verb class `{class}`")));
            }
            let modes = req_str("verbs", &canonical, t, "modes")?;
            if !modes.split(|c: char| !c.is_alphanumeric() && !matches!(c, '-' | '_' | '.' | '\'' | '\u{2010}'..='\u{2015}' | '\u{2018}' | '\u{2019}' | '\u{2212}')).map(|w| w.strip_suffix('.').unwrap_or(w)).any(|w| matches!(w, "G" | "S" | "L" | "GS" | "GL" | "SL" | "GSL")) {
                return Err(cerr("verbs", &canonical, "modes", ErrorKind::InvalidValue, format!("modes `{modes}` must name standalone mode token G, S, L, GS, GL, SL, or GSL")));
            }
            let owner = req_str("verbs", &canonical, t, "owner")?;
            let mut ow = owner.split(|c: char| c.is_whitespace() || matches!(c, ',' | '/' | ';' | '|' | '-' | '\u{2010}'..='\u{2015}' | '\u{2212}')).map(|w| w.trim_matches(|c: char| matches!(c, '.' | ':' | '(' | ')' | '[' | ']' | '{' | '}' | '<' | '>' | '"' | '\'' | '`' | '\u{00ab}' | '\u{00bb}' | '\u{2018}' | '\u{2019}' | '\u{201a}' | '\u{201c}' | '\u{201d}' | '\u{201e}' | '\u{2039}' | '\u{203a}'))).filter(|p| !p.is_empty());
            if ow.next().is_some_and(|w| matches!(w, "G" | "S" | "L" | "GS" | "GL" | "SL" | "GSL")) && ow.all(|w| matches!(w, "G" | "S" | "L" | "GS" | "GL" | "SL" | "GSL")) {
                return Err(cerr("verbs", &canonical, "owner", ErrorKind::InvalidValue, "owner contains mode token (possible column shift)"));
            }
            rows.push(CanonicalVerbRow {
                class,
                effect: opt_str(t, "effect").unwrap_or_default(),
                modes,
                owner,
                milestone: opt_str(t, "milestone").unwrap_or_default(),
                draft_remap: opt_str(t, "draft_remap").unwrap_or_default(),
                mcp_cluster: t.get("mcp_cluster")
                    .map(|_| req_str("verbs", &canonical, t, "mcp_cluster")).transpose()?,
                canonical,
            });
        }
        let gym: Vec<_> = rows.iter().filter(|r| r.canonical.starts_with("fpline gym ")).collect();
        if gym.iter().any(|r| r.mcp_cluster.is_some()) {
            let mut sizes = BTreeMap::new();
            for row in gym {
                match row.mcp_cluster.as_deref() {
                    Some("none") => (),
                    Some(cluster @ ("gym_enrolment" | "gym_play" | "gym_audit")) => {
                        let n = sizes.entry(cluster).or_insert(0);
                        *n += 1;
                        if *n > 7 {
                            return Err(cerr("verbs", &row.canonical, "mcp_cluster", ErrorKind::InvalidValue,
                                "gym MCP cluster exceeds seven tools"));
                        }
                    }
                    _ => return Err(cerr("verbs", &row.canonical, "mcp_cluster", ErrorKind::InvalidValue,
                        "expected one gym MCP cluster or explicit none")),
                }
            }
        }
        let mut retired = Vec::new();
        for t in table_rows("verbs", &doc, "retired_verb", false)? {
            retired.push(RetiredVerbRow {
                retired: req_str("verbs", "<retired_verb>", t, "form")?,
                canonical: req_str("verbs", "<retired_verb>", t, "replacement")?,
            });
        }
        Ok(Self { digest: hash(toml::canonical(&doc).as_bytes()), rows, by_canonical, retired })
    }

    pub fn embedded() -> &'static Self {
        static CELL: OnceLock<CanonicalVerbs> = OnceLock::new();
        CELL.get_or_init(|| Self::load(EMBED_VERBS).expect("embedded registries/verbs.toml must validate"))
    }

    #[must_use] pub const fn digest(&self) -> Digest { self.digest }
    #[must_use] pub fn rows(&self) -> &[CanonicalVerbRow] { &self.rows }
    #[must_use] pub fn retired(&self) -> &[RetiredVerbRow] { &self.retired }
    #[must_use] pub fn lookup(&self, canonical: &str) -> Option<&CanonicalVerbRow> {
        self.by_canonical.get(canonical).and_then(|&i| self.rows.get(i))
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CanonicalCrateRow {
    pub name: String,
    pub layer: String,
    pub subsystem: String,
    pub milestone: String,
    pub status: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RetiredSynonymRow {
    pub retired: String,
    pub canonical: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PrefixRow {
    pub prefix: String,
    pub owner: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CanonicalIds {
    digest: Digest,
    crates: Vec<CanonicalCrateRow>,
    retired_synonyms: Vec<RetiredSynonymRow>,
    prefixes: Vec<PrefixRow>,
}

impl CanonicalIds {
    pub fn load(text: &str) -> Result<Self, RegistryError> {
        let doc = parse_canonical_header("ids", text)?;
        let mut crates = Vec::new();
        let mut seen = BTreeSet::new();
        for t in table_rows("ids", &doc, "crate", true)? {
            let name = req_str("ids", "<crate>", t, "name")?;
            if !seen.insert(name.clone()) {
                return Err(cerr("ids", &name, "name", ErrorKind::DuplicateIdentity, "duplicate crate"));
            }
            crates.push(CanonicalCrateRow {
                layer: req_str("ids", &name, t, "layer")?,
                subsystem: req_str("ids", &name, t, "subsystem")?,
                milestone: req_str("ids", &name, t, "milestone")?,
                status: req_str("ids", &name, t, "status")?,
                name,
            });
        }
        let mut retired_synonyms = Vec::new();
        for t in table_rows("ids", &doc, "retired_crate", false)? {
            retired_synonyms.push(RetiredSynonymRow {
                retired: req_str("ids", "<retired_crate>", t, "name")?,
                canonical: req_str("ids", "<retired_crate>", t, "replacement")?,
            });
        }
        let mut prefixes = Vec::new();
        for t in table_rows("ids", &doc, "prefix", false)? {
            prefixes.push(PrefixRow {
                prefix: req_str("ids", "<prefix>", t, "prefix")?,
                owner: req_str("ids", "<prefix>", t, "owner")?,
            });
        }
        Ok(Self { digest: hash(toml::canonical(&doc).as_bytes()), crates, retired_synonyms, prefixes })
    }

    pub fn embedded() -> &'static Self {
        static CELL: OnceLock<CanonicalIds> = OnceLock::new();
        CELL.get_or_init(|| Self::load(EMBED_IDS).expect("embedded registries/ids.toml must validate"))
    }

    #[must_use] pub const fn digest(&self) -> Digest { self.digest }
    #[must_use] pub fn crates(&self) -> &[CanonicalCrateRow] { &self.crates }
    #[must_use] pub fn retired_synonyms(&self) -> &[RetiredSynonymRow] { &self.retired_synonyms }
    #[must_use] pub fn prefixes(&self) -> &[PrefixRow] { &self.prefixes }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CanonicalFlagRow {
    pub ordinal: u16,
    pub name: String,
    pub refuses_to_claim: String,
    pub anchor: String,
    pub accountable_human: String,
    pub retired_aliases: Vec<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CanonicalFlags {
    digest: Digest,
    flags: Vec<CanonicalFlagRow>,
    retired_flags: Vec<(String, String)>,
}

impl CanonicalFlags {
    pub fn load(text: &str) -> Result<Self, RegistryError> {
        let doc = parse_canonical_header("flags", text)?;
        let mut flags = Vec::new();
        let mut seen = BTreeSet::new();
        for t in table_rows("flags", &doc, "flag", true)? {
            let ordinal = req_u16("flags", "<flag>", t, "ordinal")?;
            let flag = req_str("flags", "<flag>", t, "flag")?;
            let name = req_str("flags", &flag, t, "name")?;
            if flag != name {
                return Err(cerr("flags", &flag, "name", ErrorKind::InvalidValue, "flag and name keys must match"));
            }
            if !seen.insert(name.clone()) {
                return Err(cerr("flags", &name, "flag", ErrorKind::DuplicateIdentity, "duplicate hard-false flag"));
            }
            flags.push(CanonicalFlagRow {
                ordinal,
                refuses_to_claim: req_str("flags", &name, t, "refuses_to_claim")?,
                anchor: req_str("flags", &name, t, "anchor")?,
                accountable_human: req_str("flags", &name, t, "accountable_human")?,
                retired_aliases: opt_str_vec(t, "retired_aliases")?,
                name,
            });
        }
        if flags.len() != 10 {
            return Err(cerr("flags", "<document>", "flag", ErrorKind::InvalidValue, "D-02 requires exactly 10 hard-false flags"));
        }
        let mut retired_flags = Vec::new();
        for t in table_rows("flags", &doc, "retired_flag", false)? {
            retired_flags.push((
                req_str("flags", "<retired_flag>", t, "alias")?,
                req_str("flags", "<retired_flag>", t, "canonical")?,
            ));
        }
        Ok(Self { digest: hash(toml::canonical(&doc).as_bytes()), flags, retired_flags })
    }

    pub fn embedded() -> &'static Self {
        static CELL: OnceLock<CanonicalFlags> = OnceLock::new();
        CELL.get_or_init(|| Self::load(EMBED_FLAGS).expect("embedded registries/flags.toml must validate"))
    }

    #[must_use] pub const fn digest(&self) -> Digest { self.digest }
    #[must_use] pub fn flags(&self) -> &[CanonicalFlagRow] { &self.flags }
    #[must_use] pub fn retired_flags(&self) -> &[(String, String)] { &self.retired_flags }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CanonicalGateRow {
    pub ordinal: u16,
    pub id: String,
    pub aliases: Vec<String>,
    pub owner: String,
    pub kind: String,
    pub certifies: String,
    pub oracle: String,
    pub pass_rule: String,
    pub milestone: String,
    pub stages: Vec<String>,
    pub fallback: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CanonicalAdmissionRow {
    pub id: String,
    pub foundation: String,
    pub milestone: String,
    pub pass_rule: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CanonicalStageRow {
    pub stage: String,
    pub gate_id: String,
    pub producer: String,
    pub acceptance_class: String,
    pub membership: String,
    pub subject_evidence: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CanonicalCompositeChild {
    pub slot: String,
    pub gate_id: String,
    pub stage: String,
    pub producer: String,
    pub acceptance_class: String,
    pub threshold_row: String,
    pub permitted_outcomes: Vec<String>,
    pub threshold_row_digest: Digest,
}

// Resolve after indexing the gates. Some children are defined after their parent.
// Keep these references out of the milestone catalogue and alias namespace.
fn ratebase_children(
    parent: &Table,
    gates: &[CanonicalGateRow],
    index: &BTreeMap<String, usize>,
) -> Result<Vec<CanonicalCompositeChild>, RegistryError> {
    const ID: &str = "GATE-RB-01";
    let invalid = |why| cerr("gates", ID, "child_stages", ErrorKind::InvalidValue, why);
    let mut slots = BTreeSet::new();
    let mut witnesses = BTreeSet::new();
    let mut children = Vec::new();
    let mut blockers = 0;
    for row in inline_tables("gates", ID, parent, "child_stages", true)? {
        let field = |key| req_str("gates", ID, row, key);
        let slot = field("slot")?;
        let gate_id = field("gate_id")?;
        let stage = field("stage")?;
        let producer = field("producer")?;
        let acceptance_class = field("acceptance_class")?;
        let threshold_row = field("threshold_row")?;
        let permitted_outcomes = opt_str_vec(row, "permitted_outcomes")?;
        if !slots.insert(slot.clone()) || !witnesses.insert((gate_id.clone(), stage.clone())) {
            return Err(invalid("duplicate Ratebase slot or child witness"));
        }
        let Some(child) = index.get(&gate_id).map(|i| &gates[*i]) else {
            return Err(invalid("unknown Ratebase child gate"));
        };
        if matches!(gate_id.as_str(), ID | "GATE-RB-05" | "GATE-DLV-00")
            || child.pass_rule.trim().is_empty() || threshold_row != format!("gate_row:{gate_id}")
        {
            return Err(invalid("cyclic or unresolved child threshold"));
        }
        match acceptance_class.as_str() {
            "pass" if permitted_outcomes == ["PASS"] => blockers += 1,
            "record" if permitted_outcomes == ["PASS", "FAIL"] => {}
            _ => return Err(invalid("invalid Ratebase class or permitted outcomes")),
        }
        // Commit to the slot as well as the child oracle. The two KA-RB-02
        // witnesses reference one gate row but measure distinct thresholds.
        let mut binding = row.clone();
        binding.insert("oracle".into(), Value::Str(child.oracle.clone()));
        binding.insert("pass_rule".into(), Value::Str(child.pass_rule.clone()));
        children.push(CanonicalCompositeChild {
            slot, gate_id, stage, producer, acceptance_class, threshold_row, permitted_outcomes,
            threshold_row_digest: hash(toml::canonical(&binding).as_bytes()),
        });
    }
    if blockers != 9 || children.len() != 11 {
        return Err(invalid("Ratebase requires nine blockers and two reports"));
    }
    Ok(children)
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CanonicalGates {
    digest: Digest,
    ratebase_children: Vec<CanonicalCompositeChild>,
    gates: Vec<CanonicalGateRow>,
    admissions: Vec<CanonicalAdmissionRow>,
    stages: Vec<CanonicalStageRow>,
    gate_index: BTreeMap<String, usize>,
    alias_to_gate: BTreeMap<String, String>,
    registered_ids: BTreeSet<String>,
}

impl CanonicalGates {
    pub fn load(text: &str) -> Result<Self, RegistryError> {
        let doc = parse_canonical_header("gates", text)?;
        let mut gates = Vec::new();
        let mut gate_index = BTreeMap::new();
        let mut alias_to_gate = BTreeMap::new();
        let mut registered_ids = BTreeSet::new();
        let mut ratebase = None;
        for t in table_rows("gates", &doc, "gate", true)? {
            let id = req_str("gates", "<gate>", t, "id")?;
            if id == "GATE-RB-01" {
                ratebase = Some(t);
            }
            let aliases = opt_str_vec(t, "aliases")?;
            let stages = opt_str_vec(t, "stages")?;
            if gate_index.insert(id.clone(), gates.len()).is_some() {
                return Err(cerr("gates", &id, "id", ErrorKind::DuplicateIdentity, "duplicate gate id"));
            }
            registered_ids.insert(id.clone());
            for a in &aliases {
                alias_to_gate.insert(a.clone(), id.clone());
                registered_ids.insert(a.clone());
            }
            for s in &stages {
                if !s.contains('<') && !s.contains('>') { registered_ids.insert(s.clone()); }
            }
            gates.push(CanonicalGateRow {
                ordinal: req_u16("gates", &id, t, "ordinal")?,
                owner: opt_str(t, "owner").unwrap_or_default(),
                kind: opt_str(t, "kind").unwrap_or_else(|| "K".into()),
                certifies: opt_str(t, "certifies").unwrap_or_default(),
                oracle: opt_str(t, "oracle").unwrap_or_default(),
                pass_rule: opt_str(t, "pass_rule").unwrap_or_default(),
                milestone: opt_str(t, "milestone").unwrap_or_default(),
                fallback: opt_str(t, "fallback").unwrap_or_default(),
                id,
                aliases,
                stages,
            });
        }
        let mut admissions = Vec::new();
        for g in &gates {
            if g.id.starts_with("INT-") {
                admissions.push(CanonicalAdmissionRow {
                    id: g.id.clone(),
                    foundation: g.owner.clone(),
                    milestone: g.milestone.clone(),
                    pass_rule: g.pass_rule.clone(),
                });
            }
        }
        for t in table_rows("gates", &doc, "admission", false)? {
            let id = req_str("gates", "<admission>", t, "id")?;
            registered_ids.insert(id.clone());
            admissions.push(CanonicalAdmissionRow {
                foundation: opt_str(t, "foundation").unwrap_or_default(),
                milestone: opt_str(t, "milestone").unwrap_or_default(),
                pass_rule: opt_str(t, "pass_rule").unwrap_or_default(),
                id,
            });
        }
        let mut stages = Vec::new();
        for t in table_rows("gates", &doc, "stage", false)? {
            let stage = req_str("gates", "<stage>", t, "stage")?;
            let gate_id = req_str("gates", &stage, t, "gate_id")?;
            if !stage.contains('<') && !stage.contains('>') { registered_ids.insert(stage.clone()); }
            stages.push(CanonicalStageRow {
                stage,
                gate_id,
                producer: opt_str(t, "producer").unwrap_or_default(),
                acceptance_class: opt_str(t, "acceptance_class").unwrap_or_else(|| "pass".into()),
                membership: opt_str(t, "membership").unwrap_or_default(),
                subject_evidence: opt_str(t, "subject_evidence").unwrap_or_default(),
            });
        }
        Ok(Self {
            digest: hash(toml::canonical(&doc).as_bytes()),
            ratebase_children: match ratebase {
                Some(parent) => ratebase_children(parent, &gates, &gate_index)?,
                None => Vec::new(),
            },
            gates,
            admissions,
            stages,
            gate_index,
            alias_to_gate,
            registered_ids,
        })
    }

    pub fn embedded() -> &'static Self {
        static CELL: OnceLock<CanonicalGates> = OnceLock::new();
        CELL.get_or_init(|| Self::load(EMBED_GATES).expect("embedded registries/gates.toml must validate"))
    }

    #[must_use] pub const fn digest(&self) -> Digest { self.digest }
    #[must_use] pub fn gates(&self) -> &[CanonicalGateRow] { &self.gates }
    #[must_use] pub fn ratebase_children(&self) -> &[CanonicalCompositeChild] { &self.ratebase_children }
    #[must_use] pub fn admissions(&self) -> &[CanonicalAdmissionRow] { &self.admissions }
    #[must_use] pub fn stages(&self) -> &[CanonicalStageRow] { &self.stages }

    #[must_use]
    pub fn canonical_gate_id<'a>(&'a self, id_or_alias: &'a str) -> Option<&'a str> {
        let key = id_or_alias.trim();
        if self.gate_index.contains_key(key) { return Some(key); }
        self.alias_to_gate.get(key).map(String::as_str)
    }

    #[must_use]
    pub fn is_registered_gate_or_stage(&self, id: &str) -> bool {
        let trimmed = id.trim();
        !trimmed.starts_with('-') && !trimmed.contains('<') && !trimmed.contains('>')
            && self.registered_ids.contains(trimmed)
    }

    #[must_use]
    pub fn show(&self, id_or_alias: &str) -> Option<&CanonicalGateRow> {
        let canon = self.canonical_gate_id(id_or_alias)?;
        self.gate_index.get(canon).and_then(|&i| self.gates.get(i))
    }

    #[must_use]
    pub fn list_for_milestone(&self, milestone: Option<&str>) -> Vec<&CanonicalGateRow> {
        self.gates
            .iter()
            .filter(|g| {
                milestone.is_none_or(|m| {
                    matches_milestone(&g.milestone, m)
                        || self.stages.iter().any(|s| {
                            s.gate_id == g.id
                                && !s.stage.contains('<')
                                && (matches_milestone(&s.membership, m)
                                    || matches_milestone(&s.stage, m))
                        })
                })
            })
            .collect()
    }

    #[must_use]
    pub fn stages_for_gate(&self, gate_id: &str) -> Vec<&CanonicalStageRow> {
        let canon = self.canonical_gate_id(gate_id).unwrap_or(gate_id);
        self.stages.iter().filter(|s| s.gate_id == canon).collect()
    }

    /// Build a production `GateCatalogue` (`BD-397`) for a target milestone (or all gates when `None`).
    pub fn build_stage_catalogue(&self, milestone: Option<&str>) -> Result<GateCatalogue, RegistryError> {
        let mut specs = Vec::new();
        let mut seen = BTreeSet::new();
        for g in self.list_for_milestone(milestone) {
            let ck = parse_primary_claim_kind(&g.kind);
            let matched_stages: Vec<&CanonicalStageRow> = self
                .stages
                .iter()
                .filter(|s| s.gate_id == g.id && !s.stage.contains('<') && milestone.is_none_or(|m| matches_milestone(&s.membership, m) || matches_milestone(&s.stage, m)))
                .collect();
            if matched_stages.is_empty() {
                let stage_name = milestone.map_or_else(|| "default".to_owned(), |m| m.to_ascii_uppercase());
                if seen.insert((g.id.clone(), stage_name.clone())) {
                    specs.push(default_stage_spec(&g.id, &stage_name, &g.aliases, milestone.unwrap_or(&g.milestone), ck, "pass"));
                }
            } else {
                for st in matched_stages {
                    let suffix = st.stage.strip_prefix(&format!("{}/", g.id)).unwrap_or(&st.stage);
                    if seen.insert((g.id.clone(), suffix.to_owned())) {
                        specs.push(default_stage_spec(&g.id, suffix, &g.aliases, milestone.unwrap_or(&g.milestone), ck, &st.acceptance_class));
                    }
                }
            }
        }
        for a in &self.admissions {
            if !self.gate_index.contains_key(&a.id)
                && milestone.is_none_or(|m| matches_milestone(&a.milestone, m))
            {
                let st = milestone.map_or_else(|| "default".to_owned(), |m| m.to_ascii_uppercase());
                if seen.insert((a.id.clone(), st.clone())) {
                    specs.push(default_stage_spec(&a.id, &st, &[], milestone.unwrap_or(&a.milestone), ClaimKind::K, "pass"));
                }
            }
        }
        GateCatalogue::new("gates.toml@v1", self.digest, specs)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct QuestionSlot {
    pub name: String,
    pub kind: String,
    pub required: bool,
    pub default: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct QuestionStep {
    pub verb: String,
    pub class: String,
    pub args: BTreeMap<String, String>,
    pub page_limit: u32,
}

impl QuestionStep {
    pub fn reads_verified_fact(&self) -> bool {
        self.verb == "survey.vintage.get" && self.page_limit == 1 && self.args.len() == 2
            && self.args.get("fact_id").is_some_and(|s| s == "$previous.fact_id")
            && self.args.get("cut_unix_secs").is_some_and(|s| s == "{cut_unix_secs}")
    }

    /// Only a source identity from the preceding typed catalogue result
    /// can become a terms lookup.
    pub fn reads_listed_terms(&self) -> bool {
        self.verb == "survey.terms.show" && self.args.len() == 1
            && self.args.get("source_key").is_some_and(|s| s == "$previous.sources[].source_key")
    }

    /// The comparison is a named read. Never take an arbitrary candidate or
    /// an identifier supplied by the caller as the link to explain.
    pub fn comparison_side(&self) -> Option<&'static str> {
        if self.verb != "alignment.xwalk.explain" { return None; }
        match self.args.get("link_id")?.as_str() {
            "$comparison.left.decision_join.link_ids[]" => Some("left"),
            "$comparison.right.decision_join.link_ids[]" => Some("right"),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct QuestionCard {
    pub id: String,
    pub reader: String,
    pub audience: String,
    pub sources: Vec<String>,
    pub access: Option<String>,
    pub question: String,
    pub slots: Vec<QuestionSlot>,
    pub modes: Vec<String>,
    pub recipe: Vec<QuestionStep>,
    pub answer_fields: Vec<String>,
    pub expected_refusals: Vec<u16>,
    pub owner: String,
    pub milestone: String,
    pub fixture: String,
    pub status: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CanonicalQuestions {
    digest: Digest,
    cards: Vec<QuestionCard>,
    by_id: BTreeMap<String, usize>,
}

const VALID_READERS: &[&str] = &[
    "AGENT", "CTRL", "SCHR", "INTEG", "RATES", "MEASR", "FIN", "EXEC", "ACQ", "REGR", "OWNER",
];

/// Select filing admissions by verified source key or FERC respondent.
pub const FILING_DIFF_KIND: &str = "CELL-SRC,CELL-FIL";

pub fn valid_filing_subject(value: &str) -> bool {
    if let Some(digits) = value.strip_prefix('C') {
        return digits.len() == 6 && digits.bytes().all(|b| b.is_ascii_digit());
    }
    value.len() <= 256 && value.contains('.') && value.split('.').all(|part| {
        part.as_bytes().first().is_some_and(u8::is_ascii_alphanumeric)
            && part.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'-' | b'_'))
    })
}

fn valid_filing_diff(card: &QuestionCard) -> bool {
    let [step] = card.recipe.as_slice() else { return false };
    let slots = [("subject", "filing_subject", true), ("from", "anchor_id", true), ("to", "anchor_id", false)];
    card.expected_refusals == [241, 242] && card.slots.len() == slots.len()
        && slots.iter().all(|&(name, kind, required)| card.slots.iter().any(|s|
            s.name == name && s.kind == kind && s.required == required && s.default.is_none()))
        && step.verb == "anchor.diff" && step.class == "read" && step.page_limit == 32
        && step.args.len() == 4
        && [("kind", FILING_DIFF_KIND), ("from", "{from}"), ("to", "{to}"), ("subject", "{subject}")]
            .iter().all(|&(key, value)| step.args.get(key).is_some_and(|v| v == value))
}

fn valid_boundary_coverage(card: &QuestionCard) -> bool {
    let [step] = card.recipe.as_slice() else { return false };
    let selectors = [("system", "coverage_system", true), ("company_id", "company_id", false),
        ("year", "year", false)];
    step.verb == "survey.coverage.show" && step.class == "read" && step.page_limit == 1
        && card.expected_refusals == [254]
        && card.answer_fields == ["coverage", "qualified", "source_slots", "provenance", "system_slot_promoted", "assured"]
        && card.slots.len() == selectors.len() && step.args.len() == selectors.len()
        && selectors.iter().all(|&(name, kind, required)| {
            card.slots.iter().any(|s| s.name == name && s.kind == kind
                && s.required == required && s.default.is_none())
                && step.args.get(name).is_some_and(|v| v == &format!("{{{name}}}"))
        })
}

fn valid_pct_question(card: &QuestionCard) -> bool {
    let [screen, filing, trace] = card.recipe.as_slice() else { return false };
    let slots = [
        ("index_year", "year", true), ("company_id", "company_id", false),
        ("movement", "movement", false), ("fact_id", "fact_id", false),
        ("page_size", "pct_page_size", false), ("cursor", "pct_cursor", false),
    ];
    card.reader == "REGR" && card.fixture == "FIX-PUB-1"
        && card.expected_refusals == [221, 706]
        && card.answer_fields == ["discovery", "gap_pp_exact", "disposition", "filing_inputs",
            "fact_id", "source_sha256", "locator", "provenance_verified"]
        && card.slots.len() == slots.len()
        && slots.iter().all(|&(name, kind, required)| card.slots.iter().any(|s|
            s.name == name && s.kind == kind && s.required == required && s.default.is_none()))
        && screen.verb == "ratebase.screen" && screen.class == "compute"
        && screen.args.len() == 5
        && [("recipe","pct"), ("company_id","{company_id}"), ("movement","{movement}"),
            ("year","{index_year}"), ("vintage","latest-at-cut")].iter()
            .all(|&(key, value)| screen.args.get(key).is_some_and(|v| v == value))
        && filing.verb == "filing.get" && trace.verb == "survey.provenance.show"
        && [filing, trace].iter().all(|s| s.class == "read" && s.args.len() == 1
            && s.args.get("fact_id").is_some_and(|v| v == "{fact_id}"))
        && card.recipe.iter().all(|s| s.page_limit == 1)
}

fn valid_retention(card: &QuestionCard) -> bool {
    let [step] = card.recipe.as_slice() else { return false };
    let bindings = [
        ("source_key", "pipeline", "ebb_pipeline", None),
        ("dataset", "dataset", "ebb_dataset", None),
        ("retention_view", "retention_view", "retention_view", Some("summary")),
    ];
    card.expected_refusals == [340, 342]
        && card.answer_fields == ["source_key", "dataset", "retention"]
        && step.verb == "survey.source.show" && step.class == "read" && step.page_limit == 1
        && card.slots.len() == bindings.len() && step.args.len() == bindings.len()
        && bindings.iter().all(|&(key, name, kind, default)| {
            card.slots.iter().any(|s| s.name == name && s.kind == kind
                && s.required == default.is_none() && s.default.as_deref() == default)
                && step.args.get(key).is_some_and(|v| v == &format!("{{{name}}}"))
        })
}

fn valid_filing_trace(card: &QuestionCard) -> bool {
    let [proof, vintage] = card.recipe.as_slice() else { return false };
    card.expected_refusals == [246, 208, 221]
        && card.slots.len() == 2
        && card.slots.iter().any(|s| s.name == "fact_id" && s.kind == "fact_id" && s.required && s.default.is_none())
        && card.slots.iter().any(|s| s.name == "cut_unix_secs" && s.kind == "unix_seconds" && !s.required && s.default.is_none())
        && proof.verb == "survey.provenance.show" && proof.page_limit == 1 && proof.args.len() == 1
        && proof.args.get("fact_id").is_some_and(|s| s == "{fact_id}")
        && vintage.reads_verified_fact()
}

// Both follow-ups must use the same policy, time, rights and confidence
// threshold as the comparison. A name-only match is a different operation.
fn valid_company_comparison(card: &QuestionCard) -> bool {
    let [get, cid, opid] = card.recipe.as_slice() else { return false };
    let slots = [
        ("company_id", "company_id", true),
        ("opid", "phmsa_opid", true),
        ("history_id", "witness_subject", true),
        ("policy_id", "witness_subject", true),
        ("cut_unix_secs", "unix_seconds", true),
        ("valid_at_unix_secs", "unix_seconds", false),
        ("disclosure_use", "disclosure_use", true),
    ];
    let binding = |step: &QuestionStep, key: &str, value: &str| {
        step.args.get(key).is_some_and(|v| v == value)
    };
    card.slots.len() == slots.len()
        && card.expected_refusals == [248, 210]
        && slots.iter().all(|&(name, kind, required)| card.slots.iter().any(|s|
            s.name == name && s.kind == kind && s.required == required && s.default.is_none()))
        && get.verb == "alignment.xwalk.get" && get.page_limit == 1 && get.args.len() == 9
        && binding(get, "scheme", "ferc_cid") && binding(get, "identifier", "{company_id}")
        && binding(get, "compare_to", "phmsa_opid:{opid}")
        && cid.comparison_side() == Some("left") && opid.comparison_side() == Some("right")
        && [cid, opid].iter().all(|s| s.args.len() == 7 && s.page_limit <= 8)
        && card.recipe.iter().all(|s| {
            binding(s, "join_floor", "0.98")
                && ["history_id", "policy_id", "cut_unix_secs", "valid_at_unix_secs", "disclosure_use"]
                    .iter().all(|key| binding(s, key, &format!("{{{key}}}")))
        })
}

impl QuestionCard {
    pub fn is_books(&self) -> bool {
        matches!(self.id.as_str(), "Q-FA-01" | "Q-FA-03" | "Q-FA-04")
    }

    // Only these reviewed, single-workpaper recipes are available at M1.
    // Bind the wire names and arguments here, then check their catalog
    // classes and modes in the common recipe compiler.
    fn valid_books(&self) -> bool {
        let (reader, verbs): (&str, &[&str]) = match self.id.as_str() {
            "Q-FA-01" => ("AGENT", &["books.trial_balance.show", "books.trial_balance.explain"]),
            "Q-FA-03" => ("CTRL", &["books.close.status", "books.slot.show"]),
            "Q-FA-04" => ("FIN", &["books.metric.run", "books.metric.run", "books.metric.run",
                "books.metric.run", "books.metric_bridge.run"]),
            _ => return false,
        };
        let Ok(definitions) = toml::parse(include_str!("../../../registries/metrics/metrics_v1.toml"))
            else { return false };
        let required = |name: &str, kind: &str| QuestionSlot {
            name: name.into(), kind: kind.into(), required: true, default: None,
        };
        let mut slots = vec![required("book", "books_id"), required("period", "books_month")];
        if self.id == "Q-FA-01" {
            slots.push(required("account", "books_account"));
        } else if self.id == "Q-FA-04" {
            slots.push(QuestionSlot { name: "definition".into(), kind: "books_rules".into(),
                required: false, default: opt_str(&definitions, "version") });
        }
        self.reader == reader && self.milestone == "M1" && self.fixture == "FIX-SIM-1"
            && self.modes == ["G", "S"] && self.expected_refusals.is_empty()
            && self.slots == slots && self.recipe.len() == verbs.len()
            && self.recipe.iter().zip(verbs).enumerate().all(|(index, (step, &verb))| {
                let mut args = BTreeMap::from([
                    ("book".into(), "{book}".to_owned()), ("period".into(), "{period}".to_owned()),
                ]);
                if verb == "books.trial_balance.explain" {
                    args.insert("account".into(), "{account}".into());
                } else if verb == "books.metric.run" {
                    let metric = ["EBITDA", "DCF", "Coverage", "Leverage"][index];
                    let Some(name) = opt_str(&definitions, metric) else { return false };
                    args.insert("metric".into(), metric.into());
                    args.insert("definition".into(), name);
                }
                step.verb == verb && step.args == args && step.page_limit == 1
            })
    }
}

impl CanonicalQuestions {
    /// Question execution and its returned actions must use the same class,
    /// mode, route and key family as the installed command surface.
    pub fn registered_verb(id: &str) -> Result<&'static crate::VerbRow, RegistryError> {
        static CATALOG: OnceLock<Result<crate::Registry, RegistryError>> = OnceLock::new();
        let registry = CATALOG.get_or_init(|| crate::Registry::load(
            "question-verbs", include_str!("../../fpline-cli/catalog/verbs.toml"),
        )).as_ref().map_err(Clone::clone)?;
        let unavailable = || cerr("questions", id, "recipe", ErrorKind::InvalidValue,
            format!("unavailable question verb '{id}'"));
        let crate::Rows::Verbs(rows) = registry.rows() else { return Err(unavailable()); };
        // The service uses these short names for the corresponding CLI paths.
        let route = match id {
            "tariff.ceiling" => "tariff.ceiling.run",
            "ratebase.screen" => "ratebase.screen.run",
            "ratebase.known_answer" => "ratebase.known-answer.run",
            "books.trial_balance.show" => "books.trial-balance.show",
            "books.trial_balance.explain" => "books.trial-balance.explain",
            "books.metric_bridge.run" => "books.metric-bridge.run",
            _ => id,
        };
        rows.iter().find(|row| row.id == route).ok_or_else(unavailable)
    }

    /// Load and compile-validate `registries/questions.toml` (`BD-048`, `BD-096`, `GATE-QST-01`).
    /// Rejects any card containing an `admin` step, unbounded read (`page_limit == 0`), unknown reader,
    /// duplicate ID, or duplicate slot.
    pub fn load(text: &str) -> Result<Self, RegistryError> {
        let doc = parse_canonical_header("questions", text)?;
        let mut cards = Vec::new();
        let mut by_id = BTreeMap::new();
        for t in table_rows("questions", &doc, "question", true)? {
            let id = req_str("questions", "<question>", t, "id")?;
            if !id.starts_with("Q-") {
                return Err(cerr("questions", &id, "id", ErrorKind::InvalidValue, "question id must start with Q-"));
            }
            if by_id.contains_key(&id) {
                return Err(cerr("questions", &id, "id", ErrorKind::DuplicateIdentity, "duplicate question id"));
            }
            let reader = req_str("questions", &id, t, "reader")?;
            if !VALID_READERS.contains(&reader.as_str()) {
                return Err(cerr("questions", &id, "reader", ErrorKind::InvalidValue, format!("unregistered reader '{reader}'")));
            }
            let mut slots = Vec::new();
            let mut slot_names = BTreeSet::new();
            for st in inline_tables("questions", &id, t, "slots", false)? {
                let sname = req_str("questions", &id, st, "name")?;
                if !slot_names.insert(sname.clone()) {
                    return Err(cerr("questions", &id, "slots", ErrorKind::DuplicateIdentity, format!("duplicate slot '{sname}'")));
                }
                slots.push(QuestionSlot {
                    name: sname,
                    kind: req_str("questions", &id, st, "kind")?,
                    required: matches!(st.get("required"), Some(Value::Bool(true))),
                    default: opt_str(st, "default"),
                });
            }
            let mut recipe = Vec::new();
            for step in inline_tables("questions", &id, t, "recipe", true)? {
                let verb = req_str("questions", &id, step, "verb")?;
                let class = req_str("questions", &id, step, "class")?;
                if class == "admin" {
                    return Err(cerr("questions", &id, "recipe", ErrorKind::InvalidValue, format!("BD-048 compile rejection: recipe step '{verb}' has forbidden class 'admin'")));
                }
                if !matches!(class.as_str(), "read" | "compute" | "prepare" | "record") {
                    return Err(cerr("questions", &id, "recipe", ErrorKind::InvalidValue, format!("invalid recipe step class '{class}'")));
                }
                let page_limit = req_u16("questions", &id, step, "page_limit")? as u32;
                if page_limit == 0 || page_limit > 10_000 {
                    return Err(cerr("questions", &id, "recipe", ErrorKind::InvalidValue, "recipe step page_limit must be 1..=10000"));
                }
                let mut args = BTreeMap::new();
                if let Some(bindings) = step.get("args") {
                    let Value::Table(am) = bindings else {
                        return Err(cerr("questions", &id, "recipe.args", ErrorKind::WrongType, "recipe args must be a table"));
                    };
                    for (ak, av) in am {
                        let Value::Str(s) = av else {
                            return Err(cerr("questions", &id, "recipe.args", ErrorKind::WrongType, "recipe arg bindings must be strings"));
                        };
                        args.insert(ak.clone(), s.clone());
                    }
                }
                recipe.push(QuestionStep { verb, class, args, page_limit });
            }
            let expected_refusals = match t.get("expected_refusals") {
                Some(Value::Array(items)) => items.iter().map(|v| match v {
                    Value::Int(n) if (1..=999).contains(n) => Ok(*n as u16),
                    _ => Err(cerr("questions", &id, "expected_refusals", ErrorKind::InvalidValue, "expected refusal code 1..=999")),
                }).collect::<Result<Vec<_>, _>>()?,
                None => Vec::new(),
                _ => return Err(cerr("questions", &id, "expected_refusals", ErrorKind::WrongType, "expected array")),
            };
            let card = QuestionCard {
                id: id.clone(),
                audience: opt_str(t, "audience").unwrap_or_else(|| reader.clone()),
                sources: opt_str_vec(t, "sources")?,
                access: opt_str(t, "access"),
                reader,
                question: req_str("questions", &id, t, "question")?,
                slots,
                modes: opt_str_vec(t, "modes")?,
                recipe,
                answer_fields: opt_str_vec(t, "answer_fields")?,
                expected_refusals,
                owner: req_str("questions", &id, t, "owner")?,
                milestone: req_str("questions", &id, t, "milestone")?,
                fixture: req_str("questions", &id, t, "fixture")?,
                status: opt_str(t, "status").unwrap_or_else(|| "active".into()),
            };
            let books = card.is_books();
            if books && (card.status != "active" || !card.valid_books()) {
                return Err(cerr("questions", &id, "recipe", ErrorKind::InvalidValue,
                    "Books requires its reviewed M1 steps and selectors at one book and month"));
            }
            if card.status == "active" {
                let invalid = |message: &str| cerr("questions", &id, "recipe", ErrorKind::InvalidValue, message);
                if (!books && card.milestone != "M0") || card.recipe.is_empty() || card.modes.is_empty()
                    || card.modes.iter().any(|m| crate::Mode::parse(m).is_none())
                {
                    return Err(invalid("active recipe needs a shipped milestone, modes and steps"));
                }
                if card.id == "Q-DATA-02" && !valid_filing_trace(&card) {
                    return Err(invalid("a filing trace must verify one fact before reading its retained vintage"));
                }
                if card.id == "Q-DATA-03" {
                    if !valid_filing_diff(&card) {
                        return Err(invalid("filing changes require a bounded source or CID diff between retained cuts"));
                    }
                } else if card.slots.iter().any(|s| s.kind == "filing_subject")
                    || card.recipe.iter().any(|s| s.args.get("kind").is_some_and(|v| v == FILING_DIFF_KIND))
                {
                    return Err(invalid("the filing change selector belongs to Q-DATA-03"));
                }
                if card.id == "Q-DATA-04" {
                    if !valid_boundary_coverage(&card) {
                        return Err(invalid("boundary coverage requires one installed system read with no evidence overrides"));
                    }
                } else if card.slots.iter().any(|s| s.kind == "coverage_system")
                    || card.recipe.iter().any(|s| s.verb == "survey.coverage.show")
                {
                    return Err(invalid("only Q-DATA-04 may run the boundary coverage read"));
                }
                if card.id == "Q-REGR-01" {
                    if !valid_pct_question(&card) {
                        return Err(invalid("PCT discovery requires the bounded year selector and exact filing trace"));
                    }
                } else if card.slots.iter().any(|s| matches!(s.kind.as_str(), "pct_page_size" | "pct_cursor")) {
                    return Err(invalid("PCT pagination is restricted to Q-REGR-01"));
                }
                if card.id == "Q-DATA-05" {
                    if !valid_retention(&card) {
                        return Err(invalid("retention requires a single dataset read with a public default"));
                    }
                } else if card.recipe.iter().any(|s| s.verb == "survey.source.show")
                    || card.slots.iter().any(|s| matches!(s.kind.as_str(), "ebb_pipeline" | "ebb_dataset" | "retention_view"))
                {
                    return Err(invalid("only Q-DATA-05 may run a retention read"));
                }
                if card.id == "Q-DATA-06" && !valid_company_comparison(&card) {
                    return Err(invalid("company comparison requires one bounded, policy-bound explanation for each side"));
                }
                for (index, step) in card.recipe.iter().enumerate() {
                    let row = Self::registered_verb(&step.verb)?;
                    // Books steps were matched exactly above. All remaining handlers are M0.
                    // A catalog entry alone does not authorize a new dispatcher.
                    if (!books && !matches!(step.verb.as_str(), "anchor.show" | "anchor.diff" | "doctor.run"
                        | "gate.list" | "gate.show" | "gate.check" | "open.list" | "obligation.list"
                        | "log.show" | "filing.query" | "filing.get" | "tariff.ceiling"
                        | "ratebase.screen" | "ratebase.known_answer" | "ratebase.screen.register"
                        | "packet.prepare" | "forecast.show" | "explain.id" | "survey.provenance.show"
                        | "survey.source.list" | "survey.source.show" | "survey.terms.show" | "survey.vintage.get" | "survey.coverage.show"
                        | "alignment.xwalk.get" | "alignment.xwalk.explain"))
                        || (step.verb.starts_with("alignment.xwalk.") && card.id != "Q-DATA-06")
                        || step.class != row.class.as_str()
                    {
                        return Err(invalid("unavailable M0 recipe handler or incorrect verb class"));
                    }
                    if step.verb == "survey.vintage.get" {
                        if card.id != "Q-DATA-02" || !step.reads_verified_fact() {
                            return Err(invalid("vintage must follow the verified filing proof"));
                        }
                    } else if step.verb == "survey.source.list" {
                        if card.recipe[..index].iter().any(|s| s.verb == "survey.source.list") {
                            return Err(invalid("a question may return only one source catalogue answer"));
                        }
                        let feed = step.args.get("feeds").and_then(|v| v.strip_prefix('{'))
                            .and_then(|v| v.strip_suffix('}'));
                        if step.args.len() != 1 || !card.slots.iter().any(|s| {
                            Some(s.name.as_str()) == feed && s.kind == "source_feed" && s.required && s.default.is_none()
                        }) || step.page_limit > 64 || !card.recipe.get(index + 1).is_some_and(QuestionStep::reads_listed_terms) {
                            return Err(invalid("source list needs a required feed, at most 64 results and bound terms"));
                        }
                    } else if step.verb == "survey.terms.show" {
                        let previous = index.checked_sub(1).and_then(|i| card.recipe.get(i));
                        if !step.reads_listed_terms() || !previous.is_some_and(|p|
                            p.verb == "survey.source.list" && p.page_limit == step.page_limit)
                        {
                            return Err(invalid("terms must read source keys from the immediately preceding bounded list"));
                        }
                    } else if step.args.values().any(|v| v.contains("$previous")
                        || (v.contains("$comparison") && step.comparison_side().is_none())) {
                        return Err(invalid("unsupported result binding"));
                    }
                    // A GSL reader may encounter an SL write boundary. It must
                    // never receive an executable write action in Gym.
                    let supported = |mode: &String| row.modes.iter().any(|m| m.as_str() == mode);
                    if !card.modes.iter().any(supported)
                        || (matches!(step.class.as_str(), "read" | "compute") && !card.modes.iter().all(supported))
                    {
                        return Err(invalid("recipe verb unavailable in requested mode"));
                    }
                    for (argument, template) in &step.args {
                        let mut rest = template.as_str();
                        while let Some((before, after)) = rest.split_once('{') {
                            let Some((slot, tail)) = after.split_once('}') else {
                                return Err(invalid("unclosed recipe slot"));
                            };
                            if before.contains('}') || !slot_names.contains(slot) {
                                return Err(invalid("unknown or malformed recipe slot"));
                            }
                            let expected = match argument.as_str() {
                                "company_id" => Some("company_id"),
                                "index_year" | "year" | "report_year" | "report_year_min" | "report_year_max" => Some("year"),
                                "movement" => Some("movement"),
                                "screen_ref" => Some("screen_id"),
                                "fact_id" => Some("fact_id"),
                                "registration_id" => Some("forecast_id"),
                                "gate_id" => Some("gate_id"),
                                "from" | "to" => Some("anchor_id"),
                                _ => None,
                            };
                            if let Some(kind) = expected
                                && (!before.is_empty() || !tail.is_empty()
                                    || !card.slots.iter().any(|s| s.name == slot && s.kind == kind))
                            {
                                return Err(invalid("recipe argument requires one matching typed slot"));
                            }
                            rest = tail;
                        }
                        if rest.contains('}') {
                            return Err(invalid("unmatched recipe slot delimiter"));
                        }
                    }
                    if step.args.get("limit").is_some_and(|v| v.parse::<u32>()
                        .map_or(true, |n| !(1..=step.page_limit).contains(&n)))
                    {
                        return Err(invalid("recipe limit exceeds declared page bound"));
                    }
                }
            } else if card.status == "declared" {
                // These verbs have plan rows but are not installed M0 actions.
                // A declaration is discoverable only at its stated boundary.
                let invalid = |message: &str| cerr("questions", &id, "recipe", ErrorKind::InvalidValue, message);
                if card.recipe.is_empty() || card.modes.is_empty() || card.sources.is_empty()
                    || card.access.as_ref().is_none_or(|v| v.trim().is_empty())
                    || !matches!(card.milestone.as_str(), "M1" | "M2")
                {
                    return Err(invalid("incomplete question declaration"));
                }
                for step in &card.recipe {
                    let canonical = format!("fpline {}", step.verb.replace('.', " "));
                    let row = CanonicalVerbs::embedded().lookup(&canonical)
                        .ok_or_else(|| invalid("unknown declared verb"))?;
                    let modes = row.modes.split(';').next().unwrap_or_default();
                    // The older Manifold verb rows predate the milestone column.
                    let earliest = match step.verb.as_str() {
                        "manifold.record.run" | "manifold.record.show" | "manifold.flip.show"
                        | "manifold.wcm.show" | "manifold.null.diff" => "M2",
                        "manifold.retro.run" => "M1",
                        _ => row.milestone.as_str(),
                    };
                    if row.class != step.class || !matches!(step.class.as_str(), "read" | "compute")
                        || earliest > card.milestone.as_str()
                        || card.modes.iter().any(|m| crate::Mode::parse(m).is_none() || !modes.contains(m))
                    {
                        return Err(invalid("declared verb unavailable at this class, milestone or mode"));
                    }
                }
            } else {
                return Err(cerr("questions", &id, "status", ErrorKind::InvalidValue, "unknown question status"));
            }
            by_id.insert(id, cards.len());
            cards.push(card);
        }
        Ok(Self { digest: hash(toml::canonical(&doc).as_bytes()), cards, by_id })
    }

    pub fn embedded() -> &'static Self {
        static CELL: OnceLock<CanonicalQuestions> = OnceLock::new();
        CELL.get_or_init(|| Self::load(EMBED_QUESTIONS).expect("embedded registries/questions.toml must validate"))
    }

    #[must_use] pub const fn digest(&self) -> Digest { self.digest }
    #[must_use] pub fn cards(&self) -> &[QuestionCard] { &self.cards }
    #[must_use] pub fn get(&self, id: &str) -> Option<&QuestionCard> {
        self.by_id.get(id.trim()).and_then(|&i| self.cards.get(i))
    }
    #[must_use]
    pub fn list(&self, reader: Option<&str>, milestone: Option<&str>, match_text: Option<&str>) -> Vec<&QuestionCard> {
        let needle = match_text.map(str::to_ascii_lowercase);
        self.cards.iter().filter(|c| {
            reader.is_none_or(|r| c.reader.eq_ignore_ascii_case(r))
                && milestone.is_none_or(|m| c.milestone.eq_ignore_ascii_case(m))
                && needle.as_ref().is_none_or(|q| {
                    c.id.to_ascii_lowercase().contains(q) || c.question.to_ascii_lowercase().contains(q)
                })
        }).collect()
    }
}

/// One replay-class declaration in `registries/replay_classes.toml` (`§39.13`, `BD-308`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReplayClassRow {
    pub id: String,
    pub rank: u16,
    pub qualified_milestone: String,
    pub default_horizon: String,
    pub summary: String,
    pub requires_beyond_previous: String,
}

/// One claim-class replay promise in `registries/replay_classes.toml` (`INV-SUB-38`, `BD-308`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ClaimReplayCommitmentRow {
    pub claim_class: String,
    pub promised_class: String,
    pub horizon: String,
    pub horizon_months: Option<u16>,
    pub milestone: String,
    pub owner: String,
}

/// Embedded and validated loader for `registries/replay_classes.toml` (`BD-308`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CanonicalReplayClasses {
    digest: Digest,
    classes: Vec<ReplayClassRow>,
    class_by_id: BTreeMap<String, usize>,
    commitments: Vec<ClaimReplayCommitmentRow>,
    commitment_by_claim: BTreeMap<String, usize>,
}

impl CanonicalReplayClasses {
    pub fn load(text: &str) -> Result<Self, RegistryError> {
        let doc = parse_canonical_header("replay_classes", text)?;
        let mut classes = Vec::new();
        let mut class_by_id = BTreeMap::new();
        for t in table_rows("replay_classes", &doc, "replay_class", true)? {
            for key in t.keys() {
                if !matches!(
                    key.as_str(),
                    "id" | "rank" | "qualified_milestone" | "default_horizon" | "summary" | "requires_beyond_previous"
                ) {
                    return Err(cerr("replay_classes", "<replay_class>", key, ErrorKind::UnknownField, "unknown replay_class field"));
                }
            }
            let id = req_str("replay_classes", "<replay_class>", t, "id")?;
            let rank = req_u16("replay_classes", &id, t, "rank")?;
            let expected_rank = match id.as_str() {
                "integrity" => 1,
                "decode" => 2,
                "reproduce" => 3,
                "reexecute" => 4,
                _ => return Err(cerr("replay_classes", &id, "id", ErrorKind::InvalidValue, "unknown replay class")),
            };
            if rank != expected_rank {
                return Err(cerr("replay_classes", &id, "rank", ErrorKind::InvalidValue, "rank does not match §39.13 ladder"));
            }
            let qualified_milestone = req_str("replay_classes", &id, t, "qualified_milestone")?;
            if milestone_rank(&qualified_milestone).is_none() {
                return Err(cerr("replay_classes", &id, "qualified_milestone", ErrorKind::InvalidValue, "milestone must be M0..=M6"));
            }
            if matches!(id.as_str(), "reproduce" | "reexecute") && qualified_milestone == "M0" {
                return Err(cerr("replay_classes", &id, "qualified_milestone", ErrorKind::InvalidValue, "reproduce and reexecute are M1-qualified (BD-241), never M0"));
            }
            let default_horizon = req_str("replay_classes", &id, t, "default_horizon")?;
            let dh_low = default_horizon.to_ascii_lowercase();
            if id == "reexecute"
                && (dh_low.contains("indefinite")
                    || dh_low.contains("forever")
                    || dh_low.contains("unlimited")
                    || dh_low.contains("anchor-lifetime"))
            {
                return Err(cerr("replay_classes", &id, "default_horizon", ErrorKind::InvalidValue, "reexecute never promises unbounded executable reproducibility (§39.13)"));
            }
            let row = ReplayClassRow {
                id: id.clone(),
                rank,
                qualified_milestone,
                default_horizon,
                summary: req_str("replay_classes", &id, t, "summary")?,
                requires_beyond_previous: req_str("replay_classes", &id, t, "requires_beyond_previous")?,
            };
            if class_by_id.insert(id, classes.len()).is_some() {
                return Err(cerr("replay_classes", "<replay_class>", "id", ErrorKind::DuplicateIdentity, "duplicate replay class"));
            }
            classes.push(row);
        }
        for req in ["integrity", "decode", "reproduce", "reexecute"] {
            if !class_by_id.contains_key(req) {
                return Err(cerr("replay_classes", req, "id", ErrorKind::MissingField, "missing required §39.13 replay class"));
            }
        }
        let mut commitments = Vec::new();
        let mut commitment_by_claim = BTreeMap::new();
        for t in table_rows("replay_classes", &doc, "claim_commitment", true)? {
            for key in t.keys() {
                if !matches!(
                    key.as_str(),
                    "claim_class" | "promised_class" | "horizon" | "horizon_months" | "milestone" | "owner"
                ) {
                    return Err(cerr("replay_classes", "<claim_commitment>", key, ErrorKind::UnknownField, "unknown claim_commitment field"));
                }
            }
            let claim_class = req_str("replay_classes", "<claim_commitment>", t, "claim_class")?;
            let promised_class = req_str("replay_classes", &claim_class, t, "promised_class")?;
            let Some(&cls_idx) = class_by_id.get(&promised_class) else {
                return Err(cerr("replay_classes", &claim_class, "promised_class", ErrorKind::InvalidValue, "unknown promised replay class"));
            };
            let horizon = req_str("replay_classes", &claim_class, t, "horizon")?;
            let h_low = horizon.to_ascii_lowercase();
            let horizon_months = match t.get("horizon_months") {
                None => None,
                Some(Value::Int(n)) if *n > 0 && *n <= i64::from(u16::MAX) => Some(*n as u16),
                Some(_) => return Err(cerr("replay_classes", &claim_class, "horizon_months", ErrorKind::InvalidValue, "horizon_months must be a positive u16")),
            };
            if promised_class == "reexecute"
                && (horizon_months.is_none()
                    || h_low.contains("indefinite")
                    || h_low.contains("forever")
                    || h_low.contains("unlimited")
                    || h_low.contains("anchor-lifetime"))
            {
                return Err(cerr("replay_classes", &claim_class, "horizon", ErrorKind::InvalidValue, "reexecute commitment requires finite horizon_months (§39.13, §40.4)"));
            }
            let milestone = req_str("replay_classes", &claim_class, t, "milestone")?;
            let Some(m_rank) = milestone_rank(&milestone) else {
                return Err(cerr("replay_classes", &claim_class, "milestone", ErrorKind::InvalidValue, "milestone must be M0..=M6"));
            };
            let cls_rank = milestone_rank(&classes[cls_idx].qualified_milestone).unwrap_or(u8::MAX);
            if m_rank < cls_rank {
                return Err(cerr("replay_classes", &claim_class, "promised_class", ErrorKind::InvalidValue, "claim commitment cannot promise a replay class qualified at a later milestone"));
            }
            let row = ClaimReplayCommitmentRow {
                claim_class: claim_class.clone(),
                promised_class,
                horizon,
                horizon_months,
                milestone,
                owner: req_str("replay_classes", &claim_class, t, "owner")?,
            };
            if commitment_by_claim.insert(claim_class, commitments.len()).is_some() {
                return Err(cerr("replay_classes", "<claim_commitment>", "claim_class", ErrorKind::DuplicateIdentity, "duplicate claim_class commitment"));
            }
            commitments.push(row);
        }
        Ok(Self { digest: hash(toml::canonical(&doc).as_bytes()), classes, class_by_id, commitments, commitment_by_claim })
    }

    pub fn embedded() -> &'static Self {
        static CELL: OnceLock<CanonicalReplayClasses> = OnceLock::new();
        CELL.get_or_init(|| Self::load(EMBED_REPLAY_CLASSES).expect("embedded registries/replay_classes.toml must validate"))
    }

    #[must_use] pub const fn digest(&self) -> Digest { self.digest }
    #[must_use] pub fn classes(&self) -> &[ReplayClassRow] { &self.classes }
    #[must_use] pub fn commitments(&self) -> &[ClaimReplayCommitmentRow] { &self.commitments }
    #[must_use] pub fn class_by_id(&self, id: &str) -> Option<&ReplayClassRow> {
        self.class_by_id.get(id.trim()).and_then(|&i| self.classes.get(i))
    }
    #[must_use] pub fn commitment_for(&self, claim_class: &str) -> Option<&ClaimReplayCommitmentRow> {
        self.commitment_by_claim.get(claim_class.trim()).and_then(|&i| self.commitments.get(i))
    }
    #[must_use] pub fn m0_qualified_classes(&self) -> Vec<&ReplayClassRow> {
        self.classes.iter().filter(|c| c.qualified_milestone.eq_ignore_ascii_case("M0")).collect()
    }
}

fn milestone_rank(m: &str) -> Option<u8> {
    match m {
        "M0" => Some(0),
        "M1" => Some(1),
        "M2" => Some(2),
        "M3" => Some(3),
        "M4" => Some(4),
        "M5" => Some(5),
        "M6" => Some(6),
        _ => None,
    }
}

fn default_stage_spec(
    gate_id: &str,
    stage: &str,
    aliases: &[String],
    milestone: &str,
    claim_kind: ClaimKind,
    acc_str: &str,
) -> GateStageSpec {
    let acceptance = if acc_str.eq_ignore_ascii_case("record") {
        AcceptanceClass::Record
    } else if let Some(open_id) = acc_str.strip_prefix("cond:") {
        AcceptanceClass::Cond { open_id: open_id.trim().to_owned(), default_fallback_id: format!("default:{gate_id}") }
    } else if acc_str.eq_ignore_ascii_case("kill") || gate_id.starts_with("KILL-") {
        AcceptanceClass::Kill { trigger_id: gate_id.to_owned(), required_fallback_id: format!("fallback:{gate_id}") }
    } else {
        AcceptanceClass::Pass
    };
    let mut permitted_outcomes = BTreeSet::from([OutcomeKind::Pass]);
    let mut permitted_not_run_reasons = BTreeSet::new();
    match &acceptance {
        AcceptanceClass::Record => {
            permitted_outcomes.insert(OutcomeKind::Fail);
            permitted_outcomes.insert(OutcomeKind::NotRun);
            permitted_not_run_reasons.insert("scheduled-window-closed".into());
        }
        AcceptanceClass::Kill { .. } => { permitted_outcomes.insert(OutcomeKind::KillTriggered); }
        _ => {}
    }
    // BD-196 logs diagnostic skips under the gate that owns each step (V-22).
    // These reasons confer no admission, recorded outcome or kill disposition.
    if matches!(gate_id, "INT-FA-PL-001" | "GATE-FA-01" | "KILL-FA-FIT" | "KILL-FA-SCALE") {
        let probe = ["fa_unreachable", "pin_mismatch", "missing_source_revision", "compiler_unreachable"];
        let specific: &[&str] = match gate_id {
            "INT-FA-PL-001" => &[
                "missing_replay_pins", "prerequisite_failed", "incomplete_matrix",
                "full_exit_dictionary_required", "generated_trunk_control_required",
                "generated_grade_refused_at_intake_FA_REF_084", "physical_units_deferred_F1",
                "lab_runtime_1000_seeds_required", "release_100000_required",
                "release_1000_10000_100000_required",
            ],
            "GATE-FA-01" => &["incomplete_matrix"],
            "KILL-FA-FIT" => &["no_eligible_chart_result"],
            "KILL-FA-SCALE" => &["no_eligible_release_sample"],
            _ => &[],
        };
        permitted_not_run_reasons.extend(probe.into_iter().chain(specific.iter().copied()).map(str::to_owned));
    }
    // The gate's cadence covers many milestones. The declared admission
    // stage itself carries its exact milestone and per-build scope.
    let (milestone, scope) = if gate_id == "INT-AS-001" {
        stage.split_once('/').filter(|(_, scope)| scope.starts_with("profile:"))
            .unwrap_or((milestone, "m0"))
    } else {
        (milestone, "m0")
    };
    GateStageSpec {
        gate_id: gate_id.to_owned(),
        stage: stage.to_owned(),
        aliases: aliases.iter().filter(|a| *a != gate_id).cloned().collect(),
        milestone: milestone.to_owned(),
        acceptance,
        claim_kind,
        permitted_outcomes,
        permitted_not_run_reasons,
        not_run_preserves_prior_pass: false,
        required_subject: format!("subject:{gate_id}/{stage}"),
        required_scope: scope.to_owned(),
        forbidden_scopes: BTreeSet::new(),
        prerequisites: Vec::new(),
        allow_earlier_commit_equivalence: true,
    }
}

fn parse_primary_claim_kind(raw: &str) -> ClaimKind {
    for tok in raw.split(|c: char| !c.is_ascii_alphabetic()) {
        if let Some(ck) = ClaimKind::parse(tok) { return ck; }
    }
    ClaimKind::K
}

fn matches_milestone(field: &str, wanted: &str) -> bool {
    let w = wanted.trim().to_ascii_uppercase();
    field.to_ascii_uppercase().split(|c: char| !c.is_ascii_alphanumeric()).any(|tok| tok == w)
}

fn parse_canonical_header(expected_reg: &str, text: &str) -> Result<Table, RegistryError> {
    let doc = toml::parse(text).map_err(|e| cerr(expected_reg, "<document>", "<syntax>", ErrorKind::Syntax, e))?;
    match doc.get("schema") {
        Some(Value::Int(1)) => {}
        _ => return Err(cerr(expected_reg, "<document>", "schema", ErrorKind::UnsupportedSchema, "expected schema = 1")),
    }
    let reg = req_str(expected_reg, "<document>", &doc, "registry")?;
    if reg != expected_reg {
        return Err(cerr(expected_reg, "<document>", "registry", ErrorKind::InvalidValue, format!("expected registry = \"{expected_reg}\"")));
    }
    let _ = req_str(expected_reg, "<document>", &doc, "version")?;
    Ok(doc)
}

fn table_rows<'a>(reg: &str, doc: &'a Table, key: &str, required: bool) -> Result<Vec<&'a Table>, RegistryError> {
    inline_tables(reg, "<document>", doc, key, required)
}

fn inline_tables<'a>(reg: &str, row: &str, t: &'a Table, key: &str, required: bool) -> Result<Vec<&'a Table>, RegistryError> {
    match t.get(key) {
        Some(Value::Array(arr)) => {
            if required && arr.is_empty() {
                return Err(cerr(reg, row, key, ErrorKind::MissingField, "required inline table array is empty"));
            }
            arr.iter().map(|v| match v {
                Value::Table(sub) => Ok(sub),
                _ => Err(cerr(reg, row, key, ErrorKind::WrongType, "expected inline table")),
            }).collect()
        }
        None if !required => Ok(Vec::new()),
        None => Err(cerr(reg, row, key, ErrorKind::MissingField, "required field missing")),
        Some(_) => Err(cerr(reg, row, key, ErrorKind::WrongType, "expected array")),
    }
}

fn req_str(reg: &str, row: &str, t: &Table, key: &str) -> Result<String, RegistryError> {
    match t.get(key) {
        Some(Value::Str(s)) if !s.trim().is_empty() => Ok(s.clone()),
        Some(Value::Str(_)) => Err(cerr(reg, row, key, ErrorKind::InvalidValue, "string must not be blank")),
        Some(_) => Err(cerr(reg, row, key, ErrorKind::WrongType, "expected string")),
        None => Err(cerr(reg, row, key, ErrorKind::MissingField, "required string missing")),
    }
}

fn opt_str(t: &Table, key: &str) -> Option<String> {
    match t.get(key) { Some(Value::Str(s)) => Some(s.clone()), _ => None }
}

fn req_u16(reg: &str, row: &str, t: &Table, key: &str) -> Result<u16, RegistryError> {
    match t.get(key) {
        Some(Value::Int(n)) => u16::try_from(*n).map_err(|_| cerr(reg, row, key, ErrorKind::InvalidValue, "u16 out of range")),
        Some(_) => Err(cerr(reg, row, key, ErrorKind::WrongType, "expected integer")),
        None => Err(cerr(reg, row, key, ErrorKind::MissingField, "required integer missing")),
    }
}

fn opt_str_vec(t: &Table, key: &str) -> Result<Vec<String>, RegistryError> {
    let Some(v) = t.get(key) else { return Ok(Vec::new()); };
    let Value::Array(items) = v else {
        return Err(cerr("canonical", key, key, ErrorKind::WrongType, "expected string array"));
    };
    items.iter().map(|item| match item {
        Value::Str(s) => Ok(s.clone()),
        _ => Err(cerr("canonical", key, key, ErrorKind::WrongType, "expected string element")),
    }).collect()
}

fn escape_toml_str(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n").replace('\r', "\\r")
}

fn cerr(reg: &str, row: &str, field: &str, kind: ErrorKind, msg: impl Into<String>) -> RegistryError {
    RegistryError { registry: reg.into(), row: row.into(), field: field.into(), kind, message: msg.into() }
}
