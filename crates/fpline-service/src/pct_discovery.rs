//! Q-REGR-01. Discover authorized movements at one filing and legal cut.
//! Never derive the denominator from successful comparisons or filing hits.
use super::{
    CanonicalQuestions, ContextId, ExitCode, ServiceNode, ServiceReply, ServiceRoleCap,
    VerifiedSession, hash, json,
};
use crate::daemon::json_u64;
use crate::filing_access::FilingReader;
use crate::harvest_store::source_at_cut;
use crate::pct_inputs::{MAX_INPUTS, PctInput, guard_pct_input, pct_resolver};
use fpline_claim::{FilingDecisionScope, Projected, ScopeId, ViewContext};
use fpline_core::hash::{Hasher, keyed_hash};
use fpline_envelope::{JsonValue as J, PageScope, PageTokenCodec};
use fpline_ledger::Anchor;
use fpline_registry::canonical::QuestionCard;
use fpline_units::Registry;
use std::collections::BTreeMap;

type Map = BTreeMap<String, J>;
const SCREEN: &str = "ratebase.screen";
const QUESTION: &str = "question.run";
const VINTAGE: &str = "latest-at-cut";
const DISPOSITIONS: [&str; 6] = [
    "above_threshold",
    "below_threshold",
    "exact_threshold_tie",
    "zero_denominator",
    "missing_input",
    "refused",
];

fn disposition(data: &Map) -> Option<&'static str> {
    match data.get("disposition")?.as_str()? {
        "above_threshold" => Some("above_threshold"),
        "below_threshold" => Some("below_threshold"),
        "undecidable" => {
            let J::Array(reasons) = data.get("reasons")? else {
                return None;
            };
            // Preserve all reasons in the row, but count each movement once.
            ["missing_input", "zero_denominator", "exact_threshold_tie"]
                .into_iter()
                .find(|kind| {
                    reasons
                        .iter()
                        .any(|r| r.get("kind").and_then(J::as_str) == Some(*kind))
                })
        }
        _ => None,
    }
}

fn number(n: usize) -> J {
    J::unsigned(n as u64)
}

fn row(
    input: &PctInput,
    year: &str,
    anchor: &str,
    result: Result<Map, u16>,
) -> Option<(&'static str, J)> {
    let company = &input.spec.movement.carrier;
    let movement = input.spec.id.as_str();
    let basis = |rate: &Option<crate::pct_inputs::PctRateSpec>| {
        rate.as_ref()
            .map_or(J::Null, |r| J::string(r.denominator.id().as_str()))
    };
    let mut data = Map::from([
        ("company_id".into(), J::string(company)),
        ("movement".into(), J::string(movement)),
        ("prior_basis".into(), basis(&input.spec.prior_rate)),
        ("proposed_basis".into(), basis(&input.spec.proposed_rate)),
        ("index_year".into(), J::Number(year.into())),
        ("vintage".into(), J::string(VINTAGE)),
        (
            "declaration_digest".into(),
            J::string(input.fingerprint().ok()?.to_hex()),
        ),
    ]);
    let mut facts = Vec::new();
    let outcome = match result {
        Ok(mut screen) => {
            let category = disposition(&screen)?;
            let J::Array(inputs) = screen.remove("filing_inputs")? else {
                return None;
            };
            for fact in inputs {
                let id = fact.get("fact_id")?.as_str()?;
                if !super::valid_question_slot("fact_id", "fact_id", id)
                    || !super::valid_question_slot("company_id", "company_id", company)
                    || !super::valid_question_slot("movement", "movement", movement)
                {
                    return None;
                }
                let argv = [
                    "fpline",
                    "question",
                    "run",
                    "Q-REGR-01",
                    "--index-year",
                    year,
                    "--company-id",
                    company,
                    "--movement",
                    movement,
                    "--fact-id",
                    id,
                    "--as-of",
                    anchor,
                ];
                facts.push(J::Object(Map::from([
                    ("fact_id".into(), J::string(id)),
                    ("fact_digest".into(), fact.get("fact_digest")?.clone()),
                    ("source_sha256".into(), fact.get("source_sha256")?.clone()),
                    ("filing_id".into(), fact.get("filing_id")?.clone()),
                    ("issuer_vintage".into(), fact.get("issuer_vintage")?.clone()),
                    (
                        "inspect_argv".into(),
                        J::Array(argv.into_iter().map(J::string).collect()),
                    ),
                ])));
            }
            for key in [
                "gap_pp_exact",
                "rate_change_pct_exact",
                "cos_change_pct_exact",
                "threshold_pp",
                "reasons",
                "calculation_digest",
            ] {
                data.insert(key.into(), screen.remove(key)?);
            }
            category
        }
        Err(code) => {
            data.insert("refusal_code".into(), J::unsigned(code.into()));
            data.insert("gap_pp_exact".into(), J::Null);
            "refused"
        }
    };
    data.insert("filing_inputs".into(), J::Array(facts));
    data.insert("disposition".into(), J::string(outcome));
    Some((outcome, J::Object(data)))
}

struct Page {
    rows: Vec<J>,
    counts: BTreeMap<&'static str, usize>,
    digest: String,
}

// Disclosure use can change without a change to the grants themselves.
// Only internal typed-value reads reach a nonempty page (guard_pct_input).
// Frame each variable collection so different fields, grants or conditions
// cannot alias a previously issued continuation.
fn bind_reader(seal: &mut Hasher, reader: &FilingReader) {
    let name = |s: &ScopeId| hash(s.as_str().as_bytes());
    seal.update(reader.scope.observation_policy.as_bytes());
    seal.update(name(&reader.scope.principal).as_bytes());
    seal.update(name(&reader.scope.context).as_bytes());
    seal.update(name(&reader.purpose).as_bytes());
    if let fpline_claim::DisclosureVenue::Internal(venue) = &reader.usage.venue {
        seal.update(name(venue).as_bytes());
    }
    seal.update(&(reader.usage.sources.len() as u64).to_le_bytes());
    for (rights, usage) in &reader.usage.sources {
        seal.update(rights.source.as_bytes());
        seal.update(rights.terms.as_bytes());
        seal.update(&(usage.fields.len() as u64).to_le_bytes());
        for field in &usage.fields {
            seal.update(name(field).as_bytes());
        }
        for set in [&usage.byte_objects, &usage.reconstruction_inputs] {
            seal.update(&(set.len() as u64).to_le_bytes());
            for digest in set {
                seal.update(digest.as_bytes());
            }
        }
        seal.update(&(usage.conditions.len() as u64).to_le_bytes());
        for (condition, proof) in &usage.conditions {
            seal.update(name(condition).as_bytes());
            seal.update(proof.as_bytes());
        }
    }
}

impl Page {
    // The signed cursor exposes no private movement key. Bind the precise
    // boundary as well as the full ordered, currently visible population.
    fn boundary(&self, next: usize) -> Option<String> {
        let last = self.rows.get(next.checked_sub(1)?)?;
        let key = last.get("declaration_digest")?.as_str()?;
        Some(format!("{next}.{}.{key}", self.digest))
    }
}

impl ServiceNode {
    pub(super) fn discover_pct(
        &self,
        session: &VerifiedSession,
        args: &Map,
        slots: &BTreeMap<String, String>,
        card: &QuestionCard,
    ) -> ServiceReply {
        let mut query = Map::from([
            ("recipe".into(), J::string("pct_discovery")),
            ("year".into(), J::Number(slots["index_year"].clone())),
            ("vintage".into(), J::string(VINTAGE)),
        ]);
        if let Some(limit) = slots.get("page_size") {
            query.insert("limit".into(), J::Number(limit.clone()));
        }
        for key in ["as_of", "cursor"] {
            if let Some(value) = args.get(key) {
                query.insert(key.into(), value.clone());
            }
        }
        let heads = self.ledger.all_heads();
        let reply = self.handle_ratebase_screen(session, &query);
        if reply.exit != ExitCode::Ok {
            return reply.map_screen(|s| s.verb = QUESTION.into());
        }
        let invalid = || {
            self.reply_refusal(
                QUESTION,
                542,
                "InvalidPctPage",
                "The discovery page could not be bound to a single filing cut.",
                ExitCode::Degraded,
                vec![],
            )
        };
        let data = reply.envelope.data();
        let Some(anchor) = reply.envelope.anchor() else {
            return invalid();
        };
        if heads != self.ledger.all_heads()
            || data.get("input_anchor").and_then(J::as_str) != Some(anchor)
            || data.get("index_year") != query.get("year")
            || data.get("vintage") != query.get("vintage")
            || data.get("recipe") != query.get("recipe")
            || !matches!(data.get("rows"), Some(J::Array(_)))
        {
            return invalid();
        }
        let Ok(envelope) = reply.envelope.to_value() else {
            return invalid();
        };
        let step = J::Object(Map::from([
            ("step_index".into(), number(0)),
            ("verb".into(), J::string(SCREEN)),
            ("class".into(), J::string("compute")),
            ("ok".into(), J::Bool(true)),
            ("expected_refusal_answer".into(), J::Bool(false)),
            ("exit_code".into(), number(0)),
            ("envelope".into(), envelope),
        ]));
        let summary = data
            .iter()
            .filter(|(name, _)| name.as_str() != "rows")
            .map(|(name, value)| (name.clone(), value.clone()))
            .collect();
        let answer = Map::from([
            (
                "questions_registry_digest".into(),
                J::string(CanonicalQuestions::embedded().digest().to_hex()),
            ),
            ("question_id".into(), J::string(&card.id)),
            ("reader".into(), J::string(&card.reader)),
            ("question".into(), J::string(&card.question)),
            ("authority_unchanged".into(), J::Bool(true)),
            ("pinned_anchor".into(), J::string(anchor)),
            ("answered_by_expected_refusal".into(), J::Bool(false)),
            ("steps_executed".into(), number(1)),
            ("steps".into(), J::Array(vec![step])),
            ("discovery".into(), J::Object(summary)),
            ("next_action".into(), J::Null),
            (
                "expected_refusals".into(),
                J::Array(
                    card.expected_refusals
                        .iter()
                        .map(|v| J::unsigned((*v).into()))
                        .collect(),
                ),
            ),
            ("untrusted".into(), J::Array(vec![])),
        ]);
        self.reply_ok(QUESTION, Some(anchor.to_owned()), answer, reply.human)
    }

    fn pct_population(
        &self,
        year: &str,
        anchor: &Anchor,
        registry: &Registry,
        reader: &FilingReader,
        context: &ViewContext<'_>,
    ) -> Option<Page> {
        let inputs = self.filing_reads.as_ref()?.pct_inputs();
        if inputs.len() > MAX_INPUTS {
            return None;
        }
        let scope = &reader.scope;
        let legal_scope = FilingDecisionScope {
            context: ScopeId::parse(ContextId::CellReg.as_str()).ok()?,
            ..scope.clone()
        };
        let at = anchor.record_time.observed_at();
        if at > context.viewer.at() {
            return None;
        }
        let seq = anchor
            .contexts
            .get(&ContextId::CellFil)
            .map_or(0, |h| h.seq);
        let mut ready = BTreeMap::new();
        let mut candidates = BTreeMap::new();
        for input in
            crate::pct_inputs::pct_at_cut(inputs, scope, year.parse().ok()?, anchor).into_values()
        {
            let spec = &input.spec;
            if spec.cut.at() > at
                || spec.cut.sequence() > seq
                || spec.admission.sequence > seq
                || !spec.admission.available_to_decider.available_by(at)
            {
                continue;
            }
            let Projected::Visible(_) =
                guard_pct_input(&self.ledger, input, scope, &legal_scope, anchor, context).ok()?
            else {
                continue;
            };
            if !source_at_cut(&self.ledger, &input.mapping, anchor, at, &mut ready).ok()? {
                continue;
            }
            let key = (
                &spec.movement.carrier,
                spec.id.as_str(),
                spec.prior_rate
                    .as_ref()
                    .map(|r| r.denominator.id().as_str()),
                spec.proposed_rate
                    .as_ref()
                    .map(|r| r.denominator.id().as_str()),
                spec.index_year,
                VINTAGE,
                input.fingerprint().ok()?.to_hex(),
            );
            if candidates.insert(key, input).is_some() {
                return None;
            }
        }

        let mut counts: BTreeMap<_, _> = DISPOSITIONS.into_iter().map(|k| (k, 0)).collect();
        let mut rows = Vec::new();
        let mut seal = Hasher::new();
        seal.update(b"fpline.pct_discovery.population/1\0");
        seal.update(anchor.digest().as_bytes());
        seal.update(context.policy.digest().as_bytes());
        bind_reader(&mut seal, reader);
        // Use the same exact assessment and wire conversion as the single
        // movement read. Even a metadata-visible input can be withheld here.
        let mut resolve = pct_resolver(&self.ledger, &self.cas, scope, anchor, registry, context);
        for input in candidates.into_values() {
            let result = match resolve(input) {
                Ok(Projected::Visible(value)) => {
                    let data = crate::pct_wire::pct_data(input, &value, context)?;
                    if json::encode_object(&data).ok()?.len() > crate::pct_compute::MAX_REPLY_BYTES
                    {
                        Err(201)
                    } else {
                        Ok(data)
                    }
                }
                Ok(_) => continue,
                Err(crate::pct_inputs::PctInputError::Screen(error)) => {
                    match error.refusal_code() {
                        Some(code @ (103 | 180 | 182 | 184 | 208 | 242 | 247)) => Err(code),
                        _ => return None,
                    }
                }
                Err(error) => match error.refusal_code() {
                    Some(code @ (208 | 221 | 270 | 706)) => Err(code),
                    // Never turn integrity failures or opaque denials into
                    // individually enumerable private rows.
                    _ => return None,
                },
            };
            let (category, item) = row(input, year, &anchor.anchor_id, result)?;
            let bytes = json::encode(&item).ok()?;
            if bytes.len() > 32 * 1024 {
                return None;
            }
            seal.update(hash(&bytes).as_bytes());
            *counts.get_mut(category)? += 1;
            rows.push(item);
        }
        Some(Page {
            rows,
            counts,
            digest: seal.finalize().to_hex(),
        })
    }

    pub(crate) fn run_pct_discovery(&self, session: &VerifiedSession, args: &Map) -> ServiceReply {
        if let Err(e) = self
            .sessions
            .require_role(session, ServiceRoleCap::PublicRead)
        {
            return self.reply_auth_err(SCREEN, &e);
        }
        let invalid = || {
            self.reply_refusal(
                SCREEN,
                201,
                "InvalidPctDiscovery",
                "Choose a four-digit year, latest-at-cut vintage and a limit from 1 to 16.",
                ExitCode::Usage,
                vec![],
            )
        };
        if args.keys().any(|k| {
            !matches!(
                k.as_str(),
                "recipe" | "year" | "vintage" | "limit" | "cursor" | "as_of"
            )
        }) {
            return invalid();
        }
        let Some(year) = args
            .get("year")
            .and_then(json_u64)
            .filter(|n| (1900..=9998).contains(n))
        else {
            return invalid();
        };
        let year = year.to_string();
        let limit = match args.get("limit") {
            None => 8,
            Some(value) => match json_u64(value) {
                Some(n @ 1..=16) => n as usize,
                _ => return invalid(),
            },
        };
        match args.get("vintage") {
            None | Some(J::Null) => {
                return self.reply_refusal(
                    SCREEN,
                    221,
                    "VintageUnspecified",
                    "Choose --vintage latest-at-cut for this screen.",
                    ExitCode::DomainLaw,
                    vec![],
                );
            }
            Some(v) if v.as_str() == Some(VINTAGE) => {}
            _ => return invalid(),
        }
        let restart = || {
            self.reply_refusal(SCREEN, 305, "RestartRequired",
            &format!("Restart with fpline question run Q-REGR-01 --index-year {year} using the current reader."),
            ExitCode::Authorization, vec![])
        };
        let reader_key = keyed_hash(
            &self.lane_secret,
            format!("fpline.pct_discovery.reader/1\0{}", session.principal_id).as_bytes(),
        )
        .to_hex();
        let fingerprint = hash(
            format!(
                "fpline.pct_discovery/1\0{}\0{year}\0{VINTAGE}\0{}\0{}\0{}",
                session.world,
                session.bound_uid,
                session.surface.as_str(),
                session
                    .roles
                    .iter()
                    .map(|role| role.as_str())
                    .collect::<Vec<_>>()
                    .join(",")
            )
            .as_bytes(),
        );
        let codec = PageTokenCodec::new(self.lane_secret);
        let mut selection = Map::new();
        if let Some(value) = args.get("as_of") {
            if value.as_str().is_none_or(|v| v.trim().is_empty()) {
                return invalid();
            }
            selection.insert("as_of".into(), value.clone());
        }
        let cursor = match args.get("cursor") {
            None => None,
            Some(value) => {
                let Some(token) = value.as_str() else {
                    return invalid();
                };
                let Ok(c) = codec.resume_at_pinned_cut(
                    token,
                    &reader_key,
                    session.policy_epoch,
                    fingerprint,
                ) else {
                    return restart();
                };
                let pinned = c.scope().anchor();
                if selection
                    .get("as_of")
                    .is_some_and(|v| v.as_str() != Some(pinned))
                    || self.anchor_at(pinned).is_none()
                {
                    return restart();
                }
                selection.insert("as_of".into(), J::string(pinned));
                Some(c)
            }
        };
        let cut = match self.filing_read_cut(session, SCREEN, &selection, false) {
            Ok(cut) => cut,
            Err(e) => return *e,
        };
        let Some(anchor) = self.anchor_at(&cut.anchor_id) else {
            return restart();
        };
        let page = match self.with_filing_read_context(
            session,
            SCREEN,
            |registry, reader, context, _, _| {
                self.pct_population(&year, anchor, registry, reader, context)
            },
        ) {
            Ok(Some(page)) => page,
            Err(e) => return *e,
            Ok(None) => {
                return self.reply_refusal(
                    SCREEN,
                    542,
                    "PctPopulationUnavailable",
                    "Cannot establish a bounded, verified population at this cut.",
                    ExitCode::Degraded,
                    vec![],
                );
            }
        };
        let start = if let Some(c) = &cursor {
            let Some(rank) = c
                .sort_key()
                .split_once('.')
                .and_then(|(n, _)| n.parse::<usize>().ok())
            else {
                return restart();
            };
            if rank >= page.rows.len() || page.boundary(rank).as_deref() != Some(c.sort_key()) {
                return restart();
            }
            rank
        } else {
            0
        };
        let total = page.rows.len();
        let end = total.min(start + limit);
        let next = if end < total {
            let Ok(scope) = PageScope::new(
                &cut.anchor_id,
                &reader_key,
                session.policy_epoch,
                fingerprint,
            ) else {
                return restart();
            };
            let Some(boundary) = page.boundary(end) else {
                return restart();
            };
            let Ok(token) = codec.issue(&scope, boundary) else {
                return restart();
            };
            J::string(token)
        } else {
            J::Null
        };
        let mut human = format!(
            "PCT screen only · {year} · {} of {total} visible movements on this page · {} above the threshold",
            end - start,
            page.counts["above_threshold"]
        );
        for item in &page.rows[start..end] {
            let field = |key| item.get(key).and_then(J::as_str).unwrap_or("unavailable");
            human.push_str(&format!(
                "\n{}  {}  {}  gap (pp) {}",
                field("company_id"),
                field("movement"),
                field("disposition"),
                field("gap_pp_exact")
            ));
        }
        if end > start {
            human.push_str("\nUse inspect_argv in the JSON filing inputs to open a supporting fact at this cut.");
        }
        if let Some(token) = next.as_str() {
            human.push_str(&format!(
                "\nNext page: fpline question run Q-REGR-01 --index-year {year} --cursor {token}"
            ));
        }
        let data = Map::from([
            ("recipe".into(), J::string("pct_discovery")),
            ("status".into(), J::string("screen-only")),
            ("assured".into(), J::Bool(false)),
            ("input_anchor".into(), J::string(&cut.anchor_id)),
            ("index_year".into(), J::Number(year)),
            ("vintage".into(), J::string(VINTAGE)),
            ("eligible_count".into(), number(total)),
            (
                "counts".into(),
                J::Object(
                    page.counts
                        .into_iter()
                        .map(|(k, v)| (k.into(), number(v)))
                        .collect(),
                ),
            ),
            (
                "rows".into(),
                J::Array(page.rows.into_iter().skip(start).take(limit).collect()),
            ),
            ("next_cursor".into(), next),
        ]);
        self.reply_ok(SCREEN, Some(cut.anchor_id), data, human)
    }
}
