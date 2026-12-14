//! BD-121. Read the complete, authorized annual gas census before slicing it.
//! None of the operands or tariff dispositions are supplied by a reader.
mod e104;
mod capture;
mod tracker;
mod slices;
mod comparison;
mod projection;
mod coverage;
pub use capture::{FUEL_CAPTURE_CLAUSE_FIELD, FuelCaptureInput};

use crate::census_resolve::Supplements;
use crate::census_wire::{key, line, ratio};
use crate::{ServiceNode, ServiceReply, VerifiedSession};
use fpline_claim::SourceSha256;
use fpline_envelope::{ExitCode, JsonValue, json};
use fpline_ratebase::retention::{self, AnnualTally, ClauseTerms, FuelRetentionLedger, RetentionRow, TariffBasis};
use fpline_units::Rational;
use std::collections::BTreeMap;

type Fields = BTreeMap<String, JsonValue>;
const MAX_PAGE_BYTES: usize = 768 * 1024;

fn object<const N: usize>(fields: [(&str, JsonValue); N]) -> JsonValue {
    JsonValue::Object(
        fields
            .into_iter()
            .map(|(k, value)| (k.to_owned(), value))
            .collect(),
    )
}
fn text(v: impl ToString) -> JsonValue {
    JsonValue::string(v.to_string())
}
fn count(n: usize) -> JsonValue {
    JsonValue::unsigned(n as u64)
}
fn amount(v: Option<Rational>) -> JsonValue {
    v.map_or(JsonValue::Null, ratio)
}
fn share(observed: usize, population: usize) -> JsonValue {
    object([
        ("numerator", count(observed)),
        ("denominator", count(population)),
    ])
}

fn year_tally(year: i32, t: &AnnualTally) -> JsonValue {
    object([
        ("year", JsonValue::Number(year.to_string())),
        ("filers", count(t.filers)),
        ("members", count(t.members)),
        ("observed_lauf", count(t.observed_lauf)),
        ("negative_lauf_members", share(t.negative_lauf, t.members)),
        (
            "filers_with_negative_member",
            share(t.negative_filers, t.filers),
        ),
        ("captured", share(t.captured, t.members)),
        ("classified", share(t.classified, t.members)),
        (
            "unknown_by_cause",
            JsonValue::Object(
                t.unknown
                    .iter()
                    .map(|(cause, n)| (cause.as_str().to_owned(), count(*n)))
                    .collect(),
            ),
        ),
        ("comparable", count(t.comparable)),
        ("differences", count(t.differences)),
    ])
}

fn tariff_evidence(basis: &TariffBasis) -> JsonValue {
    let (zones, tracker) = match &basis.terms {
        ClauseTerms::FixedRetention(zones) => (Some(zones), JsonValue::Null),
        ClauseTerms::Tracker { zones, opening, true_up_posted } => (Some(zones), object([
            ("opening", line(*opening)),
            ("true_up_posted", line(*true_up_posted)),
        ])),
        _ => (None, JsonValue::Null),
    };
    object([
        ("component", text(&basis.component)),
        ("service_scope", text(&basis.service)),
        ("legal_fact", text(basis.clause)),
        ("source_sha256", text(basis.source.to_hex())),
        ("witness", text(basis.witness)),
        ("decision_unix_secs", JsonValue::Number(basis.cut.unix_seconds().to_string())),
        ("zones", JsonValue::Array(zones.into_iter().flat_map(|zones| zones.iter()).map(|(id, zone)| object([
            ("scope", text(id)), ("rate_ref", text(zone.rate_ref)),
            ("rate", ratio(zone.rate)), ("determinant", line(zone.determinant)),
        ])).collect())),
        ("tracker", tracker),
    ])
}

fn row_tariff_evidence(value: &RetentionRow, evidence: &Supplements) -> JsonValue {
    let mut tariff = value.tariff.as_ref().map_or(JsonValue::Null, tariff_evidence);
    if let (JsonValue::Object(fields), Some(slices)) = (&mut tariff, evidence.tariff_slices.get(&value.filing.key)) {
        // A first citation cannot stand in for a changing or zonal schedule.
        fields.insert("legal_fact".into(), JsonValue::Null);
        fields.insert("source_sha256".into(), JsonValue::Null);
        fields.insert("selection_scope".into(), text("source_selected_slices"));
        fields.insert("slices".into(), slices.clone());
    }
    if let (JsonValue::Object(fields), Some(form)) = (&mut tariff, evidence.comparison_forms.get(&value.filing.key)) {
        fields.insert("comparison_form".into(), text(form.as_str()));
    }
    if let (JsonValue::Object(fields), Some(coverage)) = (&mut tariff, evidence.true_up_sources.get(&value.filing.key)) {
        fields.insert("true_up_coverage".into(), coverage.clone());
    }
    tariff
}

fn row(value: &RetentionRow, evidence: &Supplements, exception: bool) -> JsonValue {
    let f = &value.filing;
    let a = &value.assessment;
    let locators = evidence.locators.get(&f.key);
    let mut result = object([
        ("key", key(&f.key)),
        ("filing_id", text(f.filing_id.as_str())),
        (
            "published_unix_secs",
            JsonValue::Number(f.published.unix_seconds().to_string()),
        ),
        ("source_sha256", text(f.source.to_hex())),
        ("retention_mapped", JsonValue::Bool(locators.is_some())),
        (
            "locators",
            locators.cloned().map_or(JsonValue::Null, JsonValue::Object),
        ),
        (
            "reported",
            object([
                ("fuel_used", line(value.filed.fuel_used)),
                ("lauf_32", line(f.lauf_32)),
                ("retained_fuel", line(value.filed.retained_fuel)),
                ("retained_lauf", line(value.filed.retained_lauf)),
            ]),
        ),
        (
            "negative_lauf",
            a.measurement_dominated
                .map_or(JsonValue::Null, JsonValue::Bool),
        ),
        (
            "derived",
            object([
                ("actual_dth", amount(a.actual_dth)),
                ("filed_retained_dth", amount(a.filed_retained_dth)),
                ("filed_difference_dth", amount(a.filed_difference_dth)),
                (
                    "fuel_only_difference_dth",
                    amount(a.fuel_only_difference_dth),
                ),
                ("tariff_retained_dth", amount(a.retained_dth)),
                ("tariff_difference_dth", amount(a.difference_dth)),
                ("tracker_balance_dth", amount(a.tracker_balance_dth)),
            ]),
        ),
        ("tariff_basis", text(a.tariff_basis.as_str())),
        ("tariff_evidence", row_tariff_evidence(value, evidence)),
        ("tracker_sources", evidence.tracker_sources.get(&f.key).cloned().unwrap_or(JsonValue::Null)),
        ("basis_status", text(a.basis_status.as_str())),
        (
            "unknown_cause",
            a.unknown_cause
                .map_or(JsonValue::Null, |cause| text(cause.as_str())),
        ),
        ("exception", JsonValue::Bool(exception)),
    ]);
    if let (JsonValue::Object(fields), Some(projection)) = (&mut result, evidence.tracker_projections.get(&f.key)) {
        fields.insert("tracker_projection".into(), projection.clone());
    }
    result
}

#[derive(Clone)]
struct Page<'a> {
    cid: Option<&'a str>,
    year: Option<i32>,
    offset: usize,
    limit: usize,
    snapshot: Option<SourceSha256>,
    older: bool,
}

impl<'a> Page<'a> {
    fn parse(args: &'a Fields) -> Option<Self> {
        if args.keys().any(|name| {
            !matches!(
                name.as_str(),
                "company_id"
                    | "year"
                    | "as_of"
                    | "allow_older_cut"
                    | "limit"
                    | "row_offset"
                    | "snapshot_sha256"
            )
        }) {
            return None;
        }
        let cid = match args.get("company_id") {
            None => None,
            Some(JsonValue::String(v))
                if v.len() == 7
                    && v.strip_prefix('C')
                        .is_some_and(|digits| digits.bytes().all(|b| b.is_ascii_digit())) =>
            {
                Some(v.as_str())
            }
            _ => return None,
        };
        let integer = |name: &str, default| match args.get(name) {
            None => Some(default),
            Some(JsonValue::Number(n)) => n.parse::<usize>().ok(),
            _ => None,
        };
        let year = if args.contains_key("year") {
            Some(integer("year", 0).filter(|n| (2021..=2025).contains(n))? as i32)
        } else {
            None
        };
        let limit = integer("limit", 64).filter(|n| (1..=256).contains(n))?;
        let offset = integer("row_offset", 0)?;
        let snapshot = match args.get("snapshot_sha256") {
            None => None,
            Some(v) => Some(SourceSha256::parse_hex(v.as_str()?).ok()?),
        };
        if offset != 0
            && (snapshot.is_none() || args.get("as_of").and_then(JsonValue::as_str).is_none())
        {
            return None;
        }
        let older = match args.get("allow_older_cut") {
            None => false,
            Some(JsonValue::Bool(v)) => *v,
            _ => return None,
        };
        Some(Self {
            cid,
            year,
            limit,
            offset,
            snapshot,
            older,
        })
    }

    fn data(&self, ledger: &FuelRetentionLedger, evidence: &Supplements) -> Option<Fields> {
        self.data_from_population(ledger, ledger, evidence)
    }

    // Term selection narrows displayed rows, never the census denominator.
    fn data_from_population(&self, ledger: &FuelRetentionLedger,
        population: &FuelRetentionLedger, evidence: &Supplements) -> Option<Fields> {
        let comparisons = retention::comparison::candidate(population, &evidence.comparison_forms, &evidence.true_up_coverage).ok()?;
        let selected: Vec<_> = ledger
            .rows
            .iter()
            .filter(|(k, _)| {
                self.cid.is_none_or(|cid| k.cid.as_str() == cid)
                    && self.year.is_none_or(|y| k.year == y)
            })
            .collect();
        let mut size = self.limit.min(selected.len().checked_sub(self.offset)?);
        if size == 0 {
            return None;
        }
        let yearly = JsonValue::Array(
            ledger
                .years
                .iter()
                .map(|(year, tally)| year_tally(*year, tally))
                .collect(),
        );
        loop {
            let end = self.offset + size;
            let page = &selected[self.offset..end];
            let rows = page
                .iter()
                .map(|&(k, v)| row(v, evidence, ledger.exceptions.contains(k)))
                .collect();
            let exceptions = page
                .iter()
                .filter_map(|&(k, _)| ledger.exceptions.contains(k).then(|| key(k)))
                .collect();
            let data = Fields::from([
                ("schema".into(), text("fpline.fuel-retention/1")),
                ("status".into(), text("screen-only")),
                ("scope".into(), text("annual_reported_energy")),
                ("unit".into(), text("Dth")),
                ("physical_attribution".into(), JsonValue::Bool(false)),
                ("known_answer_qualified".into(), JsonValue::Bool(false)),
                (
                    "cut_unix_secs".into(),
                    JsonValue::Number(ledger.cut.unix_seconds().to_string()),
                ),
                (
                    "filing_cut_unix_secs".into(),
                    JsonValue::Number(ledger.filing_cut.unix_seconds().to_string()),
                ),
                (
                    "snapshot_sha256".into(),
                    text(ledger.pins.snapshot.to_hex()),
                ),
                (
                    "linkbase_sha256".into(),
                    text(ledger.pins.linkbase.to_hex()),
                ),
                (
                    "tolerance_sha256".into(),
                    text(ledger.pins.tolerance_row.to_hex()),
                ),
                ("retained_used".into(), comparison::render(&comparisons, population, evidence,
                    page.iter().map(|(key, _)| *key))),
                ("row_count".into(), count(ledger.rows.len())),
                ("selected_count".into(), count(selected.len())),
                ("annual_population".into(), yearly.clone()),
                ("row_offset".into(), count(self.offset)),
                ("rows".into(), JsonValue::Array(rows)),
                ("exceptions_in_page".into(), JsonValue::Array(exceptions)),
                (
                    "next_offset".into(),
                    if end < selected.len() {
                        count(end)
                    } else {
                        JsonValue::Null
                    },
                ),
            ]);
            if json::encode_object(&data).is_ok_and(|bytes| bytes.len() <= MAX_PAGE_BYTES) {
                return Some(data);
            }
            if size == 1 {
                return None;
            }
            size /= 2;
        }
    }
}

impl ServiceNode {
    pub(crate) fn handle_prover_fuel(
        &self,
        session: &VerifiedSession,
        args: &Fields,
    ) -> ServiceReply {
        self.fuel_read(session, args, "prover.fuel.show", false)
    }

    pub(crate) fn run_fuel_reproduction(
        &self,
        session: &VerifiedSession,
        args: &Fields,
    ) -> ServiceReply {
        self.fuel_read(session, args, "ratebase.known_answer", true)
    }

    fn fuel_read(
        &self,
        session: &VerifiedSession,
        args: &Fields,
        verb: &str,
        reproduction: bool,
    ) -> ServiceReply {
        if let Err(error) = self
            .sessions
            .require_role(session, crate::session::ServiceRoleCap::OperatorRead)
        {
            return self.reply_auth_err(verb, &error);
        }
        let selection = if reproduction {
            e104::selection(args)
        } else {
            Page::parse(args).map(|page| (page, None))
        };
        let Some((page, oracle)) = selection else {
            return self.reply_refusal_for(Some(session), Some("CELL-FIL"), verb, 201, "InvalidFuelSelection",
                if reproduction { "KA-MEAS-03 uses the full frozen cohort. Supply only the anchor and optional oracle SHA-256." }
                else { "Select an optional CID and year. Continue with the previous anchor and snapshot SHA-256." },
                ExitCode::Usage, vec![]);
        };
        let cut = match self.filing_read_cut(session, verb, args, page.older) {
            Ok(value) => value,
            Err(reply) => return *reply,
        };
        let unavailable = || {
            self.filing_reply_at_cut(
                self.reply_refusal_for(
                    Some(session),
                    Some("CELL-FIL"),
                    verb,
                    270,
                    "FilingIncomplete",
                    "No complete authorized annual gas filing selection is available at this cut.",
                    ExitCode::DomainLaw,
                    vec![],
                ),
                &cut,
            )
        };
        if (page.offset != 0 || (reproduction && args.contains_key("as_of")))
            && args.get("as_of").and_then(JsonValue::as_str) != Some(cut.anchor_id.as_str())
        {
            return unavailable();
        }
        let Some(anchor) = self.anchor_at(&cut.anchor_id) else {
            return unavailable();
        };
        let projected =
            self.with_filing_read_context(session, verb, |registry, reader, context, _, _| {
                let input = self
                    .filing_reads
                    .as_ref().ok_or(270_u16)?
                    .census_panels
                    .iter()
                    .find(|input| input.scope == reader.scope).ok_or(270_u16)?;
                if page
                    .snapshot
                    .is_some_and(|pin| pin != input.sources[0].raw.source_sha256)
                {
                    return Err(270);
                }
                if oracle.is_some_and(|pin| pin != input.sources[3].raw.source_sha256) {
                    return Err(270);
                }
                // E104 compares only the frozen reported fields. Its oracle
                // does not depend on a later tariff interpretation.
                let declared = if reproduction { None } else {
                    Some(capture::prepare_for_read(self, anchor, reader, context)?)
                };
                let (census, comparison, mut evidence) = crate::census_resolve::resolve_panel(
                    self, input, anchor, registry, context, true).ok_or(270_u16)?;
                let (ledger, source) = if let Some(declared) = declared {
                    let resolved = capture::resolve_ledger(self, &census, &mut evidence, declared,
                        anchor, registry, reader, context)?;
                    (resolved.ledger, resolved.source)
                } else {
                    let ledger = evidence.error.map_or_else(|| retention::ledger(&census, &evidence.inputs), Err)
                        .map_err(|error| error.refusal_code())?;
                    (ledger, None)
                };
                Ok((ledger, comparison, evidence, source))
            });
        let (ledger, comparison, evidence, capture_source) = match projected {
            Ok(Ok(value)) => value,
            Ok(Err(code)) => return self.filing_reply_at_cut(self.reply_refusal_for(Some(session), Some("CELL-FIL"),
                verb, code, if code == 222 { "LegalStatusInsufficient" } else { "RetentionUnavailable" },
                "Verify the energy basis, vintage, clause selection and distinct operands of the retained annual filing.",
                ExitCode::DomainLaw, vec![]), &cut),
            Err(reply) => return self.filing_reply_at_cut(*reply, &cut),
        };
        if reproduction {
            return self.fuel_reproduction_reply(
                session,
                &cut,
                &ledger,
                &evidence,
                comparison.manifest,
            );
        }
        let Some(mut data) = page.data(&ledger, &evidence) else {
            return unavailable();
        };
        data.insert("capture_source_sha256".into(), capture_source.map_or(JsonValue::Null, |source| text(source.to_hex())));
        data.insert("annual_tally_basis".into(), text("resolved_filing_and_tariff_evidence"));
        self.reply_ok(verb, Some(cut.anchor_id), data,
            "Annual Form 2 gas retention screen. Negative LAUF requires measurement and reporting review.".into())
    }
}
