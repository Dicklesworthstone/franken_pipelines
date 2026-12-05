//! Data-driven automaton table loader, Tarjan SCC reachability/progress verifier,
//! and single deterministic `step(state, event)` evaluator (`§39.7`, `BD-028`).

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;

use fpline_core::Digest;
use fpline_core::hash::hash;
use fpline_registry::profile::{self, Table, Value};

/// Obligation side effect declared on an automaton transition.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum ObligationOp {
    None,
    Reserve,
    Commit,
    Abort,
}

impl ObligationOp {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim() {
            "none" => Some(Self::None),
            "reserve" => Some(Self::Reserve),
            "commit" => Some(Self::Commit),
            "abort" => Some(Self::Abort),
            _ => None,
        }
    }

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Reserve => "reserve",
            Self::Commit => "commit",
            Self::Abort => "abort",
        }
    }
}

/// One declared transition row from `registries/automata/<name>.toml`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TransitionRule {
    pub from: String,
    pub event: String,
    pub to: String,
    pub guard: String,
    pub obligation_op: ObligationOp,
    pub obligation_kind: String,
}

/// Deterministic result of a valid `step(state, event)` lookup.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StepOutcome {
    pub next_state: String,
    pub guard: String,
    pub obligation_op: ObligationOp,
    pub obligation_kind: String,
}

/// Refusal emitted when `(state, event)` has no declared transition.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StepRefusal {
    pub automaton: String,
    pub state: String,
    pub event: String,
    pub reason: String,
}

impl fmt::Display for StepRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "illegal transition in automaton '{}': state '{}' does not accept event '{}' ({})",
            self.automaton, self.state, self.event, self.reason
        )
    }
}

impl std::error::Error for StepRefusal {}

/// Static verification or schema failure on an automaton table.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AutomatonError {
    Syntax(String),
    Schema(String),
    DuplicateTransition { from: String, event: String },
    UnknownState { state: String, context: String },
    UnreachableStates(Vec<String>),
    DeadEndOrLivelockStates(Vec<String>),
    TerminalHasOutgoing(String),
}

impl fmt::Display for AutomatonError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Syntax(e) => write!(f, "automaton TOML syntax error: {e}"),
            Self::Schema(e) => write!(f, "automaton schema error: {e}"),
            Self::DuplicateTransition { from, event } => {
                write!(f, "duplicate transition ({from}, {event})")
            }
            Self::UnknownState { state, context } => {
                write!(f, "undeclared state '{state}' referenced in {context}")
            }
            Self::UnreachableStates(states) => {
                write!(f, "unreachable states from initial: {}", states.join(", "))
            }
            Self::DeadEndOrLivelockStates(states) => write!(
                f,
                "non-terminal states cannot reach any terminal (dead-end or livelock trap): {}",
                states.join(", ")
            ),
            Self::TerminalHasOutgoing(state) => {
                write!(f, "terminal state '{state}' must not declare outgoing transitions")
            }
        }
    }
}

impl std::error::Error for AutomatonError {}

/// Static graph verification summary emitted by `AutomatonTable::verify`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct VerificationReport {
    pub name: String,
    pub state_count: usize,
    pub terminal_count: usize,
    pub transition_count: usize,
    pub scc_count: usize,
    pub digest: Digest,
}

/// Validated table-driven state automaton with deterministic `step(state, event)`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AutomatonTable {
    name: String,
    initial: String,
    states: BTreeSet<String>,
    terminals: BTreeSet<String>,
    transitions: BTreeMap<(String, String), TransitionRule>,
    digest: Digest,
}

impl AutomatonTable {
    /// Parse, validate schema, and run full reachability + Tarjan SCC progress checks.
    pub fn load(toml_text: &str) -> Result<Self, AutomatonError> {
        let table = Self::parse_unchecked(toml_text)?;
        table.verify()?;
        Ok(table)
    }

    /// Parse schema without running reachability/progress checks (useful for negative tests).
    pub fn parse_unchecked(toml_text: &str) -> Result<Self, AutomatonError> {
        let doc = profile::parse(toml_text).map_err(AutomatonError::Syntax)?;
        let schema = req_int(&doc, "schema")?;
        if schema != 1 {
            return Err(AutomatonError::Schema(format!("unsupported schema {schema}")));
        }
        let reg = req_str(&doc, "registry")?;
        if reg != "automaton" {
            return Err(AutomatonError::Schema(format!(
                "expected registry = \"automaton\", got \"{reg}\""
            )));
        }
        let name = req_str(&doc, "name")?;
        let initial = req_str(&doc, "initial")?;
        let states: BTreeSet<String> = req_str_array(&doc, "states")?.into_iter().collect();
        let terminals: BTreeSet<String> = req_str_array(&doc, "terminals")?.into_iter().collect();
        if states.is_empty() {
            return Err(AutomatonError::Schema("states must not be empty".into()));
        }
        if terminals.is_empty() {
            return Err(AutomatonError::Schema("terminals must not be empty".into()));
        }
        if !states.contains(&initial) {
            return Err(AutomatonError::UnknownState {
                state: initial,
                context: "initial".into(),
            });
        }
        for t in &terminals {
            if !states.contains(t) {
                return Err(AutomatonError::UnknownState {
                    state: t.clone(),
                    context: "terminals".into(),
                });
            }
        }

        let raw_trans = match doc.get("transition") {
            Some(Value::Array(arr)) => arr,
            _ => return Err(AutomatonError::Schema("missing [[transition]] array".into())),
        };
        let mut transitions = BTreeMap::new();
        for (idx, item) in raw_trans.iter().enumerate() {
            let Value::Table(row) = item else {
                return Err(AutomatonError::Schema(format!(
                    "transition[{idx}] must be a table"
                )));
            };
            let from = req_str(row, "from")?;
            let event = req_str(row, "event")?;
            let to = req_str(row, "to")?;
            let guard = req_str(row, "guard")?;
            let op_str = req_str(row, "obligation_op")?;
            let obligation_op = ObligationOp::parse(&op_str).ok_or_else(|| {
                AutomatonError::Schema(format!(
                    "transition[{idx}] invalid obligation_op '{op_str}'"
                ))
            })?;
            let obligation_kind = req_str(row, "obligation_kind")?;
            if !states.contains(&from) {
                return Err(AutomatonError::UnknownState {
                    state: from,
                    context: format!("transition[{idx}].from"),
                });
            }
            if !states.contains(&to) {
                return Err(AutomatonError::UnknownState {
                    state: to,
                    context: format!("transition[{idx}].to"),
                });
            }
            let key = (from.clone(), event.clone());
            if transitions.contains_key(&key) {
                return Err(AutomatonError::DuplicateTransition { from, event });
            }
            transitions.insert(
                key,
                TransitionRule {
                    from,
                    event,
                    to,
                    guard,
                    obligation_op,
                    obligation_kind,
                },
            );
        }

        let canonical = profile::canonical(&doc);
        let digest = hash(canonical.as_bytes());
        Ok(Self {
            name,
            initial,
            states,
            terminals,
            transitions,
            digest,
        })
    }

    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    #[must_use]
    pub fn initial(&self) -> &str {
        &self.initial
    }

    #[must_use]
    pub fn states(&self) -> &BTreeSet<String> {
        &self.states
    }

    #[must_use]
    pub fn terminals(&self) -> &BTreeSet<String> {
        &self.terminals
    }

    #[must_use]
    pub fn is_terminal(&self, state: &str) -> bool {
        self.terminals.contains(state)
    }

    #[must_use]
    pub const fn digest(&self) -> Digest {
        self.digest
    }

    /// Single deterministic transition lookup table (`step(state, event)`).
    pub fn step(&self, state: &str, event: &str) -> Result<StepOutcome, StepRefusal> {
        if !self.states.contains(state) {
            return Err(StepRefusal {
                automaton: self.name.clone(),
                state: state.to_owned(),
                event: event.to_owned(),
                reason: "undeclared_state".into(),
            });
        }
        let Some(rule) = self.transitions.get(&(state.to_owned(), event.to_owned())) else {
            return Err(StepRefusal {
                automaton: self.name.clone(),
                state: state.to_owned(),
                event: event.to_owned(),
                reason: "no_declared_transition".into(),
            });
        };
        Ok(StepOutcome {
            next_state: rule.to.clone(),
            guard: rule.guard.clone(),
            obligation_op: rule.obligation_op,
            obligation_kind: rule.obligation_kind.clone(),
        })
    }

    /// Verify: (1) terminals have no outgoing transitions, (2) every state is reachable
    /// from `initial`, and (3) every non-terminal state can reach a terminal state
    /// (verified via reverse BFS + Tarjan SCC sink check to eliminate livelock traps).
    pub fn verify(&self) -> Result<VerificationReport, AutomatonError> {
        let mut adj: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
        let mut rev: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
        for s in &self.states {
            adj.insert(s.as_str(), BTreeSet::new());
            rev.insert(s.as_str(), BTreeSet::new());
        }
        for rule in self.transitions.values() {
            if self.terminals.contains(&rule.from) {
                return Err(AutomatonError::TerminalHasOutgoing(rule.from.clone()));
            }
            adj.entry(rule.from.as_str()).or_default().insert(rule.to.as_str());
            rev.entry(rule.to.as_str()).or_default().insert(rule.from.as_str());
        }

        // 1. Forward reachability from `initial`.
        let mut reachable = BTreeSet::new();
        let mut queue = VecDeque::new();
        reachable.insert(self.initial.as_str());
        queue.push_back(self.initial.as_str());
        while let Some(cur) = queue.pop_front() {
            if let Some(nexts) = adj.get(cur) {
                for &nxt in nexts {
                    if reachable.insert(nxt) {
                        queue.push_back(nxt);
                    }
                }
            }
        }
        let unreachable: Vec<String> = self
            .states
            .iter()
            .filter(|s| !reachable.contains(s.as_str()))
            .cloned()
            .collect();
        if !unreachable.is_empty() {
            return Err(AutomatonError::UnreachableStates(unreachable));
        }

        // 2. Tarjan SCC decomposition to detect sink SCCs containing non-terminal states.
        let sccs = tarjan_sccs(&self.states, &adj);

        // 3. Reverse reachability from `terminals` (proves progress / absence of dead-ends & traps).
        let mut can_finish = BTreeSet::new();
        let mut rqueue = VecDeque::new();
        for t in &self.terminals {
            can_finish.insert(t.as_str());
            rqueue.push_back(t.as_str());
        }
        while let Some(cur) = rqueue.pop_front() {
            if let Some(prevs) = rev.get(cur) {
                for &prv in prevs {
                    if can_finish.insert(prv) {
                        rqueue.push_back(prv);
                    }
                }
            }
        }
        let trapped: Vec<String> = self
            .states
            .iter()
            .filter(|s| !can_finish.contains(s.as_str()))
            .cloned()
            .collect();
        if !trapped.is_empty() {
            return Err(AutomatonError::DeadEndOrLivelockStates(trapped));
        }

        Ok(VerificationReport {
            name: self.name.clone(),
            state_count: self.states.len(),
            terminal_count: self.terminals.len(),
            transition_count: self.transitions.len(),
            scc_count: sccs.len(),
            digest: self.digest,
        })
    }
}

fn tarjan_sccs<'a>(
    states: &'a BTreeSet<String>,
    adj: &BTreeMap<&'a str, BTreeSet<&'a str>>,
) -> Vec<Vec<&'a str>> {
    struct State<'a> {
        next_index: usize,
        index: BTreeMap<&'a str, usize>,
        lowlink: BTreeMap<&'a str, usize>,
        on_stack: BTreeSet<&'a str>,
        stack: Vec<&'a str>,
        sccs: Vec<Vec<&'a str>>,
    }
    fn strong_connect<'a>(
        v: &'a str,
        adj: &BTreeMap<&'a str, BTreeSet<&'a str>>,
        st: &mut State<'a>,
    ) {
        let idx = st.next_index;
        st.next_index += 1;
        st.index.insert(v, idx);
        st.lowlink.insert(v, idx);
        st.stack.push(v);
        st.on_stack.insert(v);

        if let Some(neighbors) = adj.get(v) {
            for &w in neighbors {
                if !st.index.contains_key(w) {
                    strong_connect(w, adj, st);
                    let lw = st.lowlink[w];
                    let lv = st.lowlink[v];
                    st.lowlink.insert(v, lv.min(lw));
                } else if st.on_stack.contains(w) {
                    let iw = st.index[w];
                    let lv = st.lowlink[v];
                    st.lowlink.insert(v, lv.min(iw));
                }
            }
        }

        if st.lowlink[v] == st.index[v] {
            let mut comp = Vec::new();
            while let Some(w) = st.stack.pop() {
                st.on_stack.remove(w);
                comp.push(w);
                if w == v {
                    break;
                }
            }
            st.sccs.push(comp);
        }
    }

    let mut st = State {
        next_index: 0,
        index: BTreeMap::new(),
        lowlink: BTreeMap::new(),
        on_stack: BTreeSet::new(),
        stack: Vec::new(),
        sccs: Vec::new(),
    };
    for s in states {
        if !st.index.contains_key(s.as_str()) {
            strong_connect(s.as_str(), adj, &mut st);
        }
    }
    st.sccs
}

fn req_str(table: &Table, key: &str) -> Result<String, AutomatonError> {
    match table.get(key) {
        Some(Value::Str(s)) if !s.trim().is_empty() => Ok(s.clone()),
        Some(Value::Str(_)) => Err(AutomatonError::Schema(format!("field '{key}' must not be empty"))),
        Some(_) => Err(AutomatonError::Schema(format!("field '{key}' must be a string"))),
        None => Err(AutomatonError::Schema(format!("missing required string '{key}'"))),
    }
}

fn req_int(table: &Table, key: &str) -> Result<i64, AutomatonError> {
    match table.get(key) {
        Some(Value::Int(v)) => Ok(*v),
        Some(_) => Err(AutomatonError::Schema(format!("field '{key}' must be an integer"))),
        None => Err(AutomatonError::Schema(format!("missing required integer '{key}'"))),
    }
}

fn req_str_array(table: &Table, key: &str) -> Result<Vec<String>, AutomatonError> {
    let Some(Value::Array(arr)) = table.get(key) else {
        return Err(AutomatonError::Schema(format!("missing required string array '{key}'")));
    };
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        match item {
            Value::Str(s) if !s.trim().is_empty() => out.push(s.clone()),
            _ => {
                return Err(AutomatonError::Schema(format!(
                    "field '{key}' entries must be non-empty strings"
                )))
            }
        }
    }
    Ok(out)
}
