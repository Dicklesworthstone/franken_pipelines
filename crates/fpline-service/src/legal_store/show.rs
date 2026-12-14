//! Inspect the immutable legal fact separately from the applicable version
//! as of two independent times. Only admitted versions and source evidence
//! visible under the current disclosure policy may enter a response.
use super::*;
use crate::pct_wire::{
    availability, interval, jurisdiction, legal_source, price, reference, retroactivity, status,
    supported,
};
use crate::{ServiceNode, ServiceReply, VerifiedSession};
use fpline_claim::{Issuer, LegalKind, LegalPayloadView, QueryCut};
use fpline_envelope::{ExitCode, json};
use fpline_units::RuntimeId;

type Fields = BTreeMap<String, JsonValue>;
const VERB: &str = "legal.show";
const MAX_BYTES: usize = 768 * 1024;
fn obj<const N: usize>(a: [(&str, JsonValue); N]) -> JsonValue {
    JsonValue::Object(a.into_iter().map(|(k, v)| (k.to_owned(), v)).collect())
}
fn text(v: impl ToString) -> JsonValue {
    JsonValue::string(v.to_string())
}
fn num(v: impl ToString) -> JsonValue {
    JsonValue::Number(v.to_string())
}
fn fits(data: &Fields) -> bool {
    json::encode_object(data).is_ok_and(|bytes| bytes.len() <= MAX_BYTES)
}

struct Query {
    fact: LegalFactId,
    effective: Option<Instant>,
    known: Option<Instant>,
    history: bool,
    offset: usize,
    limit: usize,
}

impl Query {
    fn parse(args: &Fields) -> Option<Self> {
        if args.keys().any(|name| {
            !matches!(
                name.as_str(),
                "legal_fact_id"
                    | "as_of"
                    | "as_effective"
                    | "as_known"
                    | "history"
                    | "limit"
                    | "row_offset"
            )
        }) {
            return None;
        }
        let token = args.get("legal_fact_id")?.as_str()?;
        let fact = LegalFactId::parse(token).ok()?;
        if fact.to_string() != token {
            return None;
        }
        let history = match args.get("history") {
            None => false,
            Some(JsonValue::Bool(value)) => *value,
            _ => return None,
        };
        if !history && (args.contains_key("limit") || args.contains_key("row_offset")) {
            return None;
        }
        let integer = |key: &str| -> Option<Option<i64>> {
            match args.get(key) {
                None => Some(None),
                Some(JsonValue::Number(raw)) => {
                    let n = raw.parse::<i64>().ok()?;
                    (n.to_string() == *raw).then_some(Some(n))
                }
                _ => None,
            }
        };
        let offset = usize::try_from(integer("row_offset")?.unwrap_or(0)).ok()?;
        let limit = usize::try_from(integer("limit")?.unwrap_or(32)).ok()?;
        if !(1..=128).contains(&limit) || (offset > 0 && !args.contains_key("as_of")) {
            return None;
        }
        Some(Self {
            fact,
            history,
            offset,
            limit,
            effective: integer("as_effective")?.map(Instant::from_unix_seconds),
            known: integer("as_known")?.map(Instant::from_unix_seconds),
        })
    }
}

fn kind(k: LegalKind) -> &'static str {
    match k {
        LegalKind::RateComponent => "rate_component",
        LegalKind::TariffRecord => "tariff_record",
        LegalKind::RateCase => "rate_case",
        LegalKind::Certificate => "certificate",
        LegalKind::Order => "order",
        LegalKind::Settlement => "settlement",
        LegalKind::ContractTerm => "contract_term",
        LegalKind::CapacityRight => "capacity_right",
        LegalKind::ScheduledQuantity => "scheduled_quantity",
        LegalKind::ConfirmedQuantity => "confirmed_quantity",
        LegalKind::AllocatedQuantity => "allocated_quantity",
        LegalKind::Notice => "notice",
        LegalKind::MaopOfRecord => "maop_of_record",
        LegalKind::Designation => "designation",
        LegalKind::IndexCeiling => "index_ceiling",
        LegalKind::FilingAct => "filing_act",
    }
}

fn issuer(value: &Issuer) -> JsonValue {
    let (kind, ids) = match value {
        Issuer::Ferc => ("ferc", vec![]),
        Issuer::Phmsa => ("phmsa", vec![]),
        Issuer::Cer => ("cer", vec![]),
        Issuer::StateCommission(id) => ("state_commission", vec![text(id)]),
        Issuer::Court(id) => ("court", vec![text(id)]),
        Issuer::Operator(id) => ("operator", vec![text(id)]),
        Issuer::Transporter(id) => ("transporter", vec![text(id)]),
        Issuer::Shipper(id) => ("shipper", vec![text(id)]),
        Issuer::ContractParties(ids) => ("contract_parties", ids.iter().map(text).collect()),
    };
    obj([("kind", text(kind)), ("ids", JsonValue::Array(ids))])
}

fn payload(value: &LegalPayloadView) -> JsonValue {
    match value {
        LegalPayloadView::Rate {
            schedule,
            component,
            value,
            minimum,
            maximum,
        } => obj([
            ("kind", text("rate")),
            ("schedule", text(schedule)),
            ("component", text(component)),
            ("rate", price(value)),
            ("minimum", minimum.as_ref().map_or(JsonValue::Null, price)),
            ("maximum", maximum.as_ref().map_or(JsonValue::Null, price)),
        ]),
        LegalPayloadView::Money(m) => obj([
            ("kind", text("money")),
            ("currency", text(m.ccy().code())),
            ("minor", text(m.minor())),
            ("source_scale", num(m.source_scale())),
            ("reporting_scale", num(m.reporting_scale())),
        ]),
        LegalPayloadView::Quantity {
            quantity,
            unit,
            basis,
        } => obj([
            ("kind", text("quantity")),
            ("mantissa", text(quantity.mantissa)),
            ("scale", num(quantity.scale)),
            ("unit", text(unit)),
            ("basis_id", text(basis.id().as_str())),
            ("source_scale", num(quantity.source_scale)),
            ("reporting_scale", num(quantity.reporting_scale)),
        ]),
        // Typed-value permission does not release the text of a clause.
        LegalPayloadView::Clause { text_sha256, .. } => obj([
            ("kind", text("clause")),
            ("text_sha256", text(text_sha256.to_hex())),
        ]),
        LegalPayloadView::Right { subject, terms } => obj([
            ("kind", text("right")),
            ("subject", text(subject)),
            ("terms_digest", text(terms)),
        ]),
        LegalPayloadView::Designation { subject, category } => obj([
            ("kind", text("designation")),
            ("subject", text(subject)),
            ("category", text(category)),
        ]),
    }
}

fn eligible(record: &RetainedFact, at: Instant) -> bool {
    record.event.available_to_decider.available_by(at)
        && record.event.act_time.available_by(at)
        && record.event.publication_time.available_by(at)
}

fn record_data(record: &RetainedFact, view: &LegalView) -> JsonValue {
    obj([
        ("legal_fact_id", text(view.id())),
        ("kind", text(kind(view.kind()))),
        ("issuer", issuer(view.issuer())),
        ("instrument", text(&view.instrument().identity)),
        ("version", text(&view.instrument().version)),
        ("payload", payload(view.payload())),
        ("effective", interval(view.time().effective())),
        ("act_time", supported(view.act().time())),
        ("publication", availability(view.time().publication_time())),
        (
            "available_to_decider",
            availability(record.event.available_to_decider),
        ),
        ("status", status(view.status())),
        ("jurisdiction", jurisdiction(view.jurisdiction())),
        ("retroactivity", retroactivity(view.retroactivity())),
        (
            "conditions",
            JsonValue::Array(view.conditions().iter().map(text).collect()),
        ),
        (
            "refund_conditions",
            JsonValue::Array(view.refund_conditions().iter().map(text).collect()),
        ),
        (
            "resolutions",
            JsonValue::Array(
                view.resolutions()
                    .iter()
                    .map(|r| obj([("condition", text(&r.condition)), ("order", text(r.order))]))
                    .collect(),
            ),
        ),
        (
            "supersedes",
            record.event.previous.map_or(JsonValue::Null, text),
        ),
        ("committed", reference(record.committed)),
        (
            "sources",
            JsonValue::Array(record.sources.iter().map(legal_source).collect()),
        ),
    ])
}

fn project(
    state: &State,
    scope: &FilingDecisionScope,
    context: &ViewContext<'_>,
    anchor: &Anchor,
    at: Instant,
    query: &Query,
) -> Option<Fields> {
    let requested = state
        .facts
        .get(&query.fact)
        .filter(|value| eligible(value, at))?;
    let fact = shown(requested.fact.project(context).ok()?).ok()??;
    let seq = anchor.contexts.get(&ContextId::CellReg)?.seq;
    let mut data = Fields::from([
        ("fact".into(), record_data(requested, &fact)),
        ("as_known".into(), num(at.unix_seconds())),
        ("sequence".into(), num(seq)),
    ]);
    let instrument = &fact.instrument().identity;
    let effective = fact.time().effective();
    if let Some(point) = query.effective {
        if !effective.contains(point) {
            return None;
        }
        let cut = QueryCut::new(RuntimeId::parse(&anchor.anchor_id).ok()?, seq, at).ok()?;
        let history = histories(state).ok()?.remove(instrument)?;
        let selected = shown(
            history
                .project_at(&scope.world, point, &cut, context)
                .ok()?,
        )
        .ok()??;
        let source = state
            .facts
            .get(&selected.id())
            .filter(|r| eligible(r, at))?;
        let witness = selected.status_witness().ok()?;
        if witness.receipt != source.committed.digest {
            return None;
        }
        data.insert("selected".into(), record_data(source, &selected));
        data.insert("as_effective".into(), num(point.unix_seconds()));
        data.insert("status_witness".into(), text(witness.receipt));
    }
    if !query.history {
        return fits(&data).then_some(data);
    }
    let selection = shown(
        read::select_interval(state, scope, instrument, effective, context, anchor, at).ok()?,
    )
    .ok()??
    .selection;
    let mut versions = selection
        .sources()
        .iter()
        .map(|s| state.facts.get(&s.fact()).filter(|r| eligible(r, at)))
        .collect::<Option<Vec<_>>>()?;
    versions.sort_unstable_by_key(|r| r.committed.seq);
    if query.offset >= versions.len() || !versions.iter().any(|r| r.event.fact == query.fact) {
        return None;
    }
    let segments = selection
        .segments()
        .iter()
        .map(|segment| {
            let v = segment.view();
            Some(obj([
                ("interval", interval(segment.interval())),
                ("legal_fact_id", text(v.id())),
                ("status", status(v.status())),
                ("status_witness", text(v.status_witness().ok()?.receipt)),
            ]))
        })
        .collect::<Option<Vec<_>>>()?;
    data.extend(Fields::from([
        ("selection_digest".into(), text(selection.fingerprint())),
        ("segments".into(), JsonValue::Array(segments)),
        ("version_count".into(), num(versions.len())),
        ("row_offset".into(), num(query.offset)),
    ]));
    // Reserve space for the two paging fields and account for each row
    // once. Never truncate the adjudicated timeline to fit more versions.
    let mut size = json::encode_object(&data).ok()?.len().checked_add(64)?;
    let mut rows = Vec::new();
    for record in versions.iter().skip(query.offset).take(query.limit) {
        let view = shown(record.fact.project(context).ok()?).ok()??;
        let value = record_data(record, &view);
        size = size.checked_add(json::encode(&value).ok()?.len() + 1)?;
        if size > MAX_BYTES {
            break;
        }
        rows.push(value);
    }
    if rows.is_empty() {
        return None;
    }
    let end = query.offset + rows.len();
    data.insert(
        "next_offset".into(),
        if end < versions.len() {
            num(end)
        } else {
            JsonValue::Null
        },
    );
    data.insert("versions".into(), JsonValue::Array(rows));
    fits(&data).then_some(data)
}

impl ServiceNode {
    pub(crate) fn handle_legal_show(
        &self,
        session: &VerifiedSession,
        args: &Fields,
    ) -> ServiceReply {
        if let Err(error) = self
            .sessions
            .require_role(session, crate::session::ServiceRoleCap::OperatorRead)
        {
            return self.reply_auth_err(VERB, &error);
        }
        let invalid = || {
            self.reply_refusal_for(Some(session), Some("CELL-REG"), VERB, 201,
            "InvalidLegalSelection", "Supply an admitted legal fact ID. Use integer Unix seconds for effective and knowledge times. History continuation needs an explicit anchor.", ExitCode::Usage, vec![])
        };
        let Some(query) = Query::parse(args) else {
            return invalid();
        };
        let id = match args.get("as_of") {
            None => self.latest_anchor_id.as_deref(),
            Some(JsonValue::String(id)) if !id.is_empty() => Some(id.as_str()),
            _ => return invalid(),
        };
        let Some(anchor) = id.and_then(|id| self.anchor_at(id)) else {
            return self.reply_refusal(
                VERB,
                561,
                "StaleAnchor",
                "No retained legal anchor is available.",
                ExitCode::Conflict,
                vec![],
            );
        };
        let latest = anchor.record_time.supported().earliest();
        let at = query.known.unwrap_or(latest);
        if at > latest {
            return self.reply_refusal_for(
                Some(session),
                Some("CELL-REG"),
                VERB,
                208,
                "AvailabilityLookahead",
                "The knowledge time is later than the retained anchor.",
                ExitCode::DomainLaw,
                vec![],
            );
        }
        let result =
            self.with_filing_read_context(session, VERB, |registry, reader, context, _, _| {
                if at > context.viewer.at() {
                    return None;
                }
                let scope = FilingDecisionScope {
                    context: ScopeId::parse(ContextId::CellReg.as_str()).ok()?,
                    ..reader.scope.clone()
                };
                let cap = anchor.contexts.get(&ContextId::CellReg)?.seq;
                let Projected::Visible(state) = read::recover(
                    &self.ledger,
                    &self.cas,
                    &scope,
                    registry,
                    context,
                    cap,
                    Some(anchor),
                    Some(at),
                )
                .ok()?
                else {
                    return None;
                };
                project(&state, &scope, context, anchor, at, &query)
            });
        match result {
            Err(reply) => *reply,
            Ok(None) => self.reply_refusal_for(
                Some(session),
                Some("CELL-REG"),
                VERB,
                222,
                "LegalStatusInsufficient",
                "The requested legal evidence is unavailable under this cut and disclosure policy.",
                ExitCode::DomainLaw,
                vec![],
            ),
            Ok(Some(data)) => self.reply_ok(
                VERB,
                Some(anchor.anchor_id.clone()),
                data,
                "Admitted legal evidence at the selected knowledge cut.".into(),
            ),
        }
    }
}
