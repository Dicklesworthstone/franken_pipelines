//! Source-backed filing discovery with explicit decision-time or public-as-of selection.
//!
//! The scalar projection remains a separate wire mode. This path requires the
//! complete retained extraction scope's current source authorization before it
//! filters, selects or paginates. Hiding one vintage must never revive another.
use std::{collections::{BTreeMap, BTreeSet}, io::Read};

use fpline_claim::{
    ClaimError, DisclosureVenue, FilingExtraction, FilingFactView, FilingForm,
    FilingLocator, FilingPeriod, FilingReadMode, FilingRespondent, FilingVintagePolicy, Projected,
    ScopeId, ViewContext,
};
use fpline_core::{Digest, hash::Hasher};
use fpline_envelope::{ExitCode, JsonValue, PageScope, PageTokenCodec, json};
use fpline_filing::admission::{ExtractionCoordinate, ExtractionProvenance, PeriodConvention, dbf_reporting_year, xbrl_reporting_year};
use fpline_object::CasStore;
use fpline_xbrl::xbrl::RetainedPeriods;
use fpline_projection::ProjectionCut;
use fpline_time::Instant;
use fpline_units::Registry;

use crate::daemon::{ServiceNode, ServiceReply, json_u64};
use crate::filing_access::{FilingReader, is_extracted_fact_id};
use crate::filing_store::{FilingDiscovery, FilingStoreError, StoredFilingView, query_facts};
use crate::session::VerifiedSession;

const VERB: &str = "filing.query";
const MAX_ROWS_BYTES: usize = 768 * 1024;
type Args = BTreeMap<String, JsonValue>;

struct Filters {
    company: Option<String>, form: Option<String>, schedule: Option<String>,
    concept: Option<(String, String)>, year_min: Option<i32>, year_max: Option<i32>,
}
struct Page {
    cut: ProjectionCut, after: Option<String>, limit: usize, fingerprint: Digest,
}

fn object<const N: usize>(fields: [(&str, JsonValue); N]) -> JsonValue {
    JsonValue::Object(fields.into_iter().map(|(key, value)| (key.into(), value)).collect())
}
fn number(value: &JsonValue) -> Option<i64> {
    match value { JsonValue::Number(value) => value.parse().ok(), _ => None }
}
fn text(args: &Args, key: &str) -> Result<Option<String>, &'static str> {
    match args.get(key) {
        None | Some(JsonValue::Null) => Ok(None),
        Some(JsonValue::String(value)) if !value.is_empty() && value.len() <= 8192 => Ok(Some(value.clone())),
        _ => Err("Query identifiers and selectors must be nonempty bounded strings."),
    }
}
fn mode_name(mode: FilingReadMode) -> &'static str {
    match mode {
        FilingReadMode::Operational => "operational",
        FilingReadMode::HistoricalPublic => "historical-public",
    }
}
fn form(value: &FilingForm) -> &str {
    match value {
        FilingForm::Form2 => "FORM-2", FilingForm::Form2A => "FORM-2A",
        FilingForm::Form3Q => "FORM-3Q", FilingForm::Form6 => "FORM-6", FilingForm::Form6Q => "FORM-6Q",
        FilingForm::Cer(id) | FilingForm::Other(id) => id.as_str(),
    }
}
impl Filters {
    fn parse(args: &Args) -> Result<Self, &'static str> {
        let concept = text(args, "concept")?.map(|value| {
            let (namespace, local) = value.strip_prefix('{').and_then(|value| value.split_once('}'))
                .ok_or("concept must use the exact {namespace}local-name notation.")?;
            if namespace.is_empty() || local.is_empty() || local.contains(['{', '}']) {
                return Err("concept must use the exact {namespace}local-name notation.");
            }
            Ok((namespace.to_owned(), local.to_owned()))
        }).transpose()?;
        let year = |key: &str| match args.get(key) {
            None | Some(JsonValue::Null) => Ok(None),
            Some(value) => number(value).and_then(|year| i32::try_from(year).ok())
                .filter(|year| (1..=9999).contains(year)).map(Some)
                .ok_or("Reporting year filters must be integers between 1 and 9999."),
        };
        let year_min = year("report_year_min")?;
        let year_max = year("report_year_max")?;
        if year_min.zip(year_max).is_some_and(|(min, max)| min > max) {
            return Err("report_year_min must not exceed report_year_max.");
        }
        Ok(Self { company: text(args, "company_id")?, form: text(args, "form_kind")?,
            schedule: text(args, "schedule")?, concept, year_min, year_max })
    }
    fn matches(&self, fact: &FilingFactView, provenance: &ExtractionProvenance) -> bool {
        let cell = &fact.key().cell;
        if self.company.as_ref().is_some_and(|expected| match &cell.respondent {
            FilingRespondent::Cid(id) => id.as_str() != expected,
            FilingRespondent::Opid(id) => id.to_string() != *expected,
        }) || self.form.as_ref().is_some_and(|expected| form(&cell.form) != expected)
            || self.schedule.as_ref().is_some_and(|expected| &provenance.address.page != expected) {
            return false;
        }
        if let Some((namespace, local)) = &self.concept {
            match &cell.locator {
                FilingLocator::Xbrl { element, .. } | FilingLocator::XbrlText { element, .. }
                    if &element.namespace == namespace && &element.local_name == local => {},
                _ => return false,
            }
        }
        true
    }

    /// Resolve original periods after authorization and issuer selection. Each
    /// distinct source is opened once, even when many selected cells use it.
    fn by_reporting_year(&self, cas: &CasStore, facts: Vec<StoredFilingView>)
        -> Result<Vec<StoredFilingView>, FilingStoreError>
    {
        if self.year_min.is_none() && self.year_max.is_none() { return Ok(facts); }
        let includes = |year| self.year_min.is_none_or(|min| year >= min)
            && self.year_max.is_none_or(|max| year <= max);
        let mut by_source = BTreeMap::<Digest, Vec<usize>>::new();
        let mut keep = BTreeSet::new();
        for (index, view) in facts.iter().enumerate() {
            match (&view.provenance.coordinate, &view.fact.key().cell.locator) {
                (ExtractionCoordinate::Dbf { .. }, FilingLocator::PageLine { .. }) => {
                    let year = reporting_year(view.fact.key().cell.period, view.provenance.period_convention)
                        .map_err(FilingStoreError::Invalid)?;
                    if includes(year) { keep.insert(index); }
                }
                (ExtractionCoordinate::Xbrl { .. }, FilingLocator::Xbrl { .. } | FilingLocator::XbrlText { .. }) => {
                    by_source.entry(view.raw_cas_root).or_default().push(index);
                }
                _ => return Err(FilingStoreError::Integrity("retained filing source coordinate differs from its cell")),
            }
        }
        for (root, indices) in by_source {
            let expected = *facts[indices[0]].fact.source_sha256().as_bytes();
            let mut reader = cas.open_verified(root)?;
            let limit = fpline_xbrl::xbrl::XbrlLimits::default().xml.max_input_bytes;
            let size = usize::try_from(reader.manifest().total_bytes)
                .ok().filter(|size| *size <= limit)
                .ok_or(FilingStoreError::Integrity("retained XBRL source exceeds the supported period-reader bound"))?;
            if reader.manifest().raw_sha256 != expected {
                return Err(FilingStoreError::Integrity("XBRL CAS manifest differs from its admitted source"));
            }
            let mut bytes = Vec::with_capacity(size);
            reader.read_to_end(&mut bytes).map_err(|_| FilingStoreError::Integrity("cannot read the retained XBRL source"))?;
            let periods = RetainedPeriods::read(&bytes, expected)
                .map_err(|_| FilingStoreError::Integrity("cannot recover contexts from the retained XBRL instance"))?;
            for index in indices {
                let view = &facts[index];
                let cell = &view.fact.key().cell;
                let ExtractionCoordinate::Xbrl { locator, context, .. } = &view.provenance.coordinate
                    else { return Err(FilingStoreError::Integrity("missing XBRL source locator")); };
                let (FilingLocator::Xbrl { element, context: issued_context, .. }
                    | FilingLocator::XbrlText { element, context: issued_context, .. }) = &cell.locator
                    else { return Err(FilingStoreError::Integrity("missing XBRL cell locator")); };
                if view.fact.source_sha256().as_bytes() != &expected || context != issued_context {
                    return Err(FilingStoreError::Integrity("source or context differs from the selected filing"));
                }
                let source = periods.for_fact(locator, context, &element.namespace, &element.local_name)
                    .ok_or(FilingStoreError::Integrity("XBRL source fact cannot resolve its retained context"))?;
                let year = xbrl_reporting_year(source, cell.period, view.provenance.period_convention)
                    .map_err(|error| match error {
                        fpline_filing::admission::AdmissionError::UnsupportedPeriod =>
                            FilingStoreError::Invalid("Reporting-year filtering requires an instant, calendar quarter, year-to-date or annual duration. Remove year bounds to inspect other periods."),
                        _ => FilingStoreError::Integrity("XBRL source period differs from its issued filing period"),
                    })?;
                if includes(year) { keep.insert(index); }
            }
        }
        Ok(facts.into_iter().enumerate().filter_map(|(index, fact)| keep.contains(&index).then_some(fact)).collect())
    }
}

fn reporting_year(period: FilingPeriod, convention: PeriodConvention) -> Result<i32, &'static str> {
    const UNSUPPORTED: &str = "Exact reporting-year filtering requires calendar annual, quarter or year-to-date duration support and a retained fixed-offset reporting convention. Remove year filters to inspect this fact's exact period.";
    dbf_reporting_year(period, convention).map_err(|_| UNSUPPORTED)
}

/// Bind every owner choice that can alter selection, rendering or permission.
/// The registry's complete deterministic debug representation is only an
/// opaque continuation discriminator, never a durable authority encoding.
fn fingerprint(args: &Args, session: &VerifiedSession, registry: &Registry,
    reader: &FilingReader, context: &ViewContext<'_>,
) -> Result<Digest, &'static str> {
    let filters = args.iter().filter(|(key, value)|
        !matches!(key.as_str(), "cursor" | "limit" | "as_of" | "allow_older_cut") && **value != JsonValue::Null)
        .filter(|(key, value)| key.as_str() != "read_mode" || value.as_str() != Some("operational"))
        .map(|(key, value)| (key.clone(), value.clone())).collect::<BTreeMap<_, _>>();
    let (venue_kind, venue) = match &reader.usage.venue {
        DisclosureVenue::Internal(id) => ("internal", id),
        DisclosureVenue::External(id) => ("external", id),
        DisclosureVenue::Public(id) => ("public", id),
    };
    let sources = reader.usage.sources.iter().map(|(source, usage)| object([
        ("source", JsonValue::string(source.source.to_hex())), ("terms", JsonValue::string(source.terms.to_hex())),
        ("fields", JsonValue::Array(usage.fields.iter().map(|id| JsonValue::string(id.as_str())).collect())),
        ("byte_objects", JsonValue::Array(usage.byte_objects.iter().map(|id| JsonValue::string(id.to_hex())).collect())),
        ("reconstruction_inputs", JsonValue::Array(usage.reconstruction_inputs.iter().map(|id| JsonValue::string(id.to_hex())).collect())),
        ("conditions", JsonValue::Object(usage.conditions.iter().map(|(id, digest)| (id.as_str().into(), JsonValue::string(digest.to_hex()))).collect())),
    ])).collect();
    let authority = object([
        ("world", JsonValue::string(session.world.to_string())), ("principal", JsonValue::string(&session.principal_id)),
        ("policy_epoch", JsonValue::unsigned(context.policy.epoch())), ("policy_digest", JsonValue::string(context.policy.digest().to_hex())),
        ("scope_world", JsonValue::string(reader.scope.world.to_string())), ("scope_context", JsonValue::string(reader.scope.context.as_str())),
        ("scope_principal", JsonValue::string(reader.scope.principal.as_str())), ("observation_policy", JsonValue::string(reader.scope.observation_policy.to_hex())),
        ("purpose", JsonValue::string(reader.purpose.as_str())), ("venue_kind", JsonValue::string(venue_kind)), ("venue", JsonValue::string(venue.as_str())),
        ("form", JsonValue::string(format!("{:?}", reader.usage.form))), ("sources", JsonValue::Array(sources)),
        ("registry", JsonValue::string(format!("{registry:?}"))),
    ]);
    let mut hash = Hasher::new();
    hash.update(b"fpline.service.filing.query.extracted/1\0");
    if filters.contains_key("report_year_min") || filters.contains_key("report_year_max") {
        hash.update(b"source-civil-reporting-year/1\0");
    }
    for value in [JsonValue::Object(filters), authority] {
        let bytes = json::encode(&value).map_err(|_| "The extracted query exceeds its supported encoding bound.")?;
        hash.update(&(bytes.len() as u64).to_le_bytes()); hash.update(&bytes);
    }
    Ok(hash.finalize())
}

#[cfg(test)]
mod tests {
    use super::*;
    use fpline_claim::SourceSha256;
    use fpline_time::{CivilDate, TimeInterval};

    fn midnight(year: i32, month: u8, day: u8) -> Instant {
        Instant::from_utc(CivilDate::new(year, month, day).unwrap(), 0, 0, 0).unwrap()
    }
    fn convention(offset: i16) -> PeriodConvention {
        PeriodConvention::FixedOffset { minutes_east_of_utc: offset,
            authority: SourceSha256::parse_hex(&"11".repeat(32)).unwrap() }
    }

    #[test]
    fn reporting_year_accepts_exact_calendar_annual_quarter_and_ytd_support() {
        for (start, end) in [(midnight(2025, 1, 1), midnight(2026, 1, 1)),
            (midnight(2025, 10, 1), midnight(2026, 1, 1)), (midnight(2025, 1, 1), midnight(2025, 10, 1))] {
            for offset in [-300, 0, 330] {
                let start = start.checked_add_seconds(-i64::from(offset) * 60).unwrap();
                let end = end.checked_add_seconds(-i64::from(offset) * 60).unwrap();
                assert_eq!(reporting_year(FilingPeriod::Duration(TimeInterval::new(start, end).unwrap()), convention(offset)), Ok(2025));
            }
        }
    }

    #[test]
    fn reporting_year_refuses_ambiguous_instants_zones_and_noncalendar_durations() {
        assert!(reporting_year(FilingPeriod::Instant(midnight(2025, 1, 1)), convention(0)).is_err());
        let annual = FilingPeriod::Duration(TimeInterval::new(midnight(2025, 1, 1), midnight(2026, 1, 1)).unwrap());
        assert!(reporting_year(annual, PeriodConvention::RequireTimezone).is_err());
        assert!(reporting_year(annual, convention(-300)).is_err(), "explicit source timezone may differ from the fallback convention");
        let daily = FilingPeriod::Duration(TimeInterval::new(midnight(2025, 1, 1), midnight(2025, 1, 2)).unwrap());
        assert!(reporting_year(daily, convention(0)).is_err());
    }
}

impl ServiceNode {
    fn extracted_query_refusal(&self, session: &VerifiedSession, code: u16, title: &str, message: &str, exit: ExitCode) -> ServiceReply {
        self.reply_refusal_for(Some(session), Some("CELL-FIL"), VERB, code, title, message, exit, vec![])
    }
    fn extracted_cursor_refusal(&self, session: &VerifiedSession) -> Box<ServiceReply> {
        Box::new(self.extracted_query_refusal(session, 305, "WorldMismatch",
            "This continuation is unavailable for the current principal, disclosure policy, source use, cut or filters. Restart the query.", ExitCode::Authorization))
    }
    fn extracted_page(&self, session: &VerifiedSession, args: &Args, fingerprint: Digest) -> Result<Page, Box<ServiceReply>> {
        let invalid = |message| Box::new(self.extracted_query_refusal(session, 201, "InvalidFilter", message, ExitCode::Usage));
        let limit = match args.get("limit") {
            None | Some(JsonValue::Null) => 100,
            Some(value) => json_u64(value).filter(|value| (1..=100).contains(value))
                .ok_or_else(|| invalid("limit must be an integer between 1 and 100."))? as usize,
        };
        let allow_older = match args.get("allow_older_cut") {
            None | Some(JsonValue::Null) => false, Some(JsonValue::Bool(value)) => *value,
            _ => return Err(invalid("allow_older_cut must be a boolean.")),
        };
        let mut cut_args = BTreeMap::new();
        if let Some(value) = args.get("as_of") { cut_args.insert("as_of".into(), value.clone()); }
        let mut after = None;
        if let Some(value) = args.get("cursor").filter(|value| **value != JsonValue::Null) {
            let token = value.as_str().ok_or_else(|| self.extracted_cursor_refusal(session))?;
            let cursor = PageTokenCodec::new(self.lane_secret).resume_at_pinned_cut(
                token, &session.principal_id, session.policy_epoch, fingerprint,
            ).map_err(|_| self.extracted_cursor_refusal(session))?;
            let pinned = cursor.scope().anchor();
            if cut_args.get("as_of").is_some_and(|value| value != &JsonValue::Null && value.as_str() != Some(pinned)) {
                return Err(self.extracted_cursor_refusal(session));
            }
            let (last, digest) = cursor.sort_key().split_once('.').ok_or_else(|| self.extracted_cursor_refusal(session))?;
            if !is_extracted_fact_id(last) || self.anchor_at(pinned).is_none_or(|anchor| anchor.digest().to_hex() != digest) {
                return Err(self.extracted_cursor_refusal(session));
            }
            after = Some(last.into()); cut_args.insert("as_of".into(), JsonValue::string(pinned));
        }
        let cut = self.filing_read_cut(session, VERB, &cut_args, allow_older && after.is_none())?;
        Ok(Page { cut, after, limit, fingerprint })
    }

    pub(crate) fn handle_extracted_filing_query(&self, session: &VerifiedSession, args: &Args) -> ServiceReply {
        match self.with_filing_read_context(session, VERB, |registry, reader, context, _, _| {
            let invalid = |message| self.extracted_query_refusal(session, 201, "InvalidFilter", message, ExitCode::Usage);
            if args.keys().any(|key| !matches!(key.as_str(), "source" | "read_mode" | "vintage_policy" | "decided_at_unix_secs"
                | "parser" | "parser_version" | "company_id" | "form_kind" | "schedule" | "concept"
                | "report_year_min" | "report_year_max" | "as_of" | "allow_older_cut" | "limit" | "cursor")) {
                return invalid("Extracted filing discovery accepts typed selectors, not legacy amounts, aggregates or numeric vintages.");
            }
            let mode = match args.get("read_mode") {
                None | Some(JsonValue::Null) => FilingReadMode::Operational,
                Some(JsonValue::String(name)) if name == "operational" => FilingReadMode::Operational,
                Some(JsonValue::String(name)) if name == "historical-public" => FilingReadMode::HistoricalPublic,
                _ => return invalid("read_mode must be operational or historical-public."),
            };
            let policy_name = match text(args, "vintage_policy") {
                Ok(Some(value)) if matches!(value.as_str(), "as-originally-filed" | "latest-as-known-at") => value,
                Ok(None) => return self.extracted_query_refusal(session, 221, "VintageUnspecified",
                    "Specify vintage_policy as as-originally-filed or latest-as-known-at.", ExitCode::DomainLaw),
                _ => return invalid("vintage_policy must be as-originally-filed or latest-as-known-at."),
            };
            let Some(at) = args.get("decided_at_unix_secs").and_then(number).map(Instant::from_unix_seconds) else {
                return invalid("decided_at_unix_secs must be an explicit signed 64-bit Unix timestamp.");
            };
            let parser_id = |key| text(args, key).ok().flatten().and_then(|value| ScopeId::parse(&value).ok());
            let (Some(parser), Some(parser_version)) = (parser_id("parser"), parser_id("parser_version")) else {
                return invalid("parser and parser_version must explicitly identify the pinned extraction.");
            };
            let filters = match Filters::parse(args) { Ok(filters) => filters, Err(message) => return invalid(message) };
            let fingerprint = match fingerprint(args, session, registry, reader, context) {
                Ok(fingerprint) => fingerprint, Err(message) => return invalid(message),
            };
            let page = match self.extracted_page(session, args, fingerprint) { Ok(page) => page, Err(reply) => return *reply };
            let anchor = self.anchor_at(&page.cut.anchor_id).expect("verified retained filing query cut");
            if at > context.viewer.at() || at > anchor.record_time.observed_at() {
                return self.filing_reply_at_cut(self.extracted_query_refusal(session, 208, "AvailabilityLookahead",
                    "The decision cutoff must not exceed the current owner clock or the served anchor's record time.", ExitCode::DomainLaw), &page.cut);
            }
            let policy = if policy_name == "as-originally-filed" { FilingVintagePolicy::AsOriginallyFiled }
                else { FilingVintagePolicy::LatestAsKnownAt(at) };
            let query = FilingDiscovery { at, mode, parser: FilingExtraction { parser, parser_version }, policy };
            let facts = match query_facts(&self.ledger, &self.cas, &reader.scope, registry, context, anchor,
                &query, |fact, provenance| filters.matches(fact, provenance)) {
                Ok(Projected::Visible(facts)) => match filters.by_reporting_year(&self.cas, facts) {
                    Ok(facts) => facts,
                    Err(error) => return self.filing_reply_at_cut(self.extracted_query_error(session, error), &page.cut),
                },
                Ok(_) => return self.filing_reply_at_cut(self.extracted_query_refusal(session, 270, "FilingIncomplete",
                    "The complete retained filing scope is unavailable under current authorization.", ExitCode::DomainLaw), &page.cut),
                Err(error) => return self.filing_reply_at_cut(self.extracted_query_error(session, error), &page.cut),
            };
            let (rows, next_cursor) = match self.extracted_rows(session, &page, &facts, context) {
                Ok(rows) => rows, Err(reply) => return self.filing_reply_at_cut(*reply, &page.cut),
            };
            let data = BTreeMap::from([
                ("source".into(), JsonValue::string("extracted")), ("read_mode".into(), JsonValue::string(mode_name(mode))),
                ("vintage_policy".into(), JsonValue::string(&policy_name)), ("decided_at_unix_secs".into(), JsonValue::Number(at.unix_seconds().to_string())),
                ("parser".into(), JsonValue::string(query.parser.parser.as_str())), ("parser_version".into(), JsonValue::string(query.parser.parser_version.as_str())),
                ("disclosure_policy_epoch".into(), JsonValue::unsigned(context.policy.epoch())),
                ("disclosure_policy_digest".into(), JsonValue::string(context.policy.digest().to_hex())),
                ("scope_authorization".into(), JsonValue::string("complete_retained_scope")),
                ("rows".into(), JsonValue::Array(rows)), ("next_cursor".into(), next_cursor),
            ]);
            self.reply_ok(VERB, Some(page.cut.anchor_id), data,
                match mode {
                    FilingReadMode::Operational => "source-extracted filing selections at the pinned operational cut",
                    FilingReadMode::HistoricalPublic => "historical public reconstruction from retained publication evidence (hindcast)",
                }.into())
        }) { Ok(reply) => reply, Err(reply) => *reply }
    }

    fn extracted_query_error(&self, session: &VerifiedSession, error: FilingStoreError) -> ServiceReply {
        match error {
            FilingStoreError::Invalid(message) => self.extracted_query_refusal(session, 201, "InvalidFilter", message, ExitCode::Usage),
            FilingStoreError::Query(error) => self.extracted_query_refusal(session, error.refusal_code().unwrap_or(201),
                "FilingSelectionUnavailable", "The requested cells have no unambiguous eligible selection under this vintage policy and parser.", ExitCode::DomainLaw),
            FilingStoreError::Claim(ClaimError::Refused(refusal)) => self.extracted_query_refusal(session,
                refusal.code.number(), refusal.code.title(), "Current source disclosure policy refuses this filing query.",
                if refusal.code.exit_code() == 7 { ExitCode::Authorization } else { ExitCode::DomainLaw }),
            _ => self.extracted_query_refusal(session, 542, "FilingEvidenceUnavailable",
                "Retained filing evidence could not be verified under the current registry and disclosure policy.", ExitCode::Degraded),
        }
    }

    fn extracted_rows(&self, session: &VerifiedSession, page: &Page, facts: &[StoredFilingView],
        context: &ViewContext<'_>,
    ) -> Result<(Vec<JsonValue>, JsonValue), Box<ServiceReply>> {
        let remaining: Vec<_> = facts.iter().filter(|view| page.after.as_ref().is_none_or(|last| view.fact.id().as_str() > last.as_str())).collect();
        let mut rows = Vec::new();
        let mut bytes = 2usize;
        for view in remaining.iter().take(page.limit) {
            let selection = view.selection.as_ref().expect("discovered facts have verified selections");
            let mut fields = crate::filing_wire::filing_view(view, context.policy.epoch(), context.policy.digest());
            let mut proof = BTreeMap::from([
                ("digest", JsonValue::string(selection.selection_digest().to_hex())),
                ("anchor", JsonValue::string(selection.cut().anchor().as_str())),
                ("decided_at_unix_secs", JsonValue::Number(selection.cut().at().unix_seconds().to_string())),
                ("policy", JsonValue::string(match selection.policy() {
                    FilingVintagePolicy::AsOriginallyFiled => "as-originally-filed", FilingVintagePolicy::LatestAsKnownAt(_) => "latest-as-known-at",
                    FilingVintagePolicy::AsUsedBy(_) => "as-used-by",
                })), ("mode", JsonValue::string(mode_name(selection.mode()))),
                ("admission_witness", JsonValue::string(selection.admission_witness().to_hex())),
                ("revision_witnesses", JsonValue::Array(selection.revision_witnesses().iter().map(|digest| JsonValue::string(digest.to_hex())).collect())),
                ("source_sha256s", JsonValue::Array(selection.material_source_sha256s().iter().map(|sha| JsonValue::string(sha.to_hex())).collect())),
            ]);
            let evidence_key = if let Some(public) = selection.public_proof() {
                proof.insert("publication_proof", object([
                    ("source_sha256", JsonValue::string(public.source_sha256.to_hex())),
                    ("witness_digest", JsonValue::string(public.witness.to_hex())),
                    ("earliest_unix_seconds", JsonValue::Number(public.public_at.earliest().unix_seconds().to_string())),
                    ("latest_unix_seconds", JsonValue::Number(public.public_at.latest().unix_seconds().to_string())),
                ]));
                "reconstruction_sources"
            } else { "decision_sources" };
            fields.insert("selection".into(), JsonValue::Object(proof.into_iter().map(|(key, value)| (key.into(), value)).collect()));
            fields.insert(evidence_key.into(), JsonValue::Array(view.decision_sources.iter().map(|digest| JsonValue::string(digest.to_hex())).collect()));
            let value = JsonValue::Object(fields);
            let size = json::encode(&value).map_or(usize::MAX, |bytes| bytes.len());
            let next = bytes.saturating_add(size).saturating_add(usize::from(!rows.is_empty()));
            if next > MAX_ROWS_BYTES {
                if rows.is_empty() {
                    return Err(Box::new(self.extracted_query_refusal(session, 201, "FilingRowTooLarge",
                        "One complete filing selection exceeds the page byte limit. Retrieve the fact by ID.", ExitCode::DomainLaw)));
                }
                break;
            }
            bytes = next; rows.push(value);
        }
        let cursor = if rows.len() < remaining.len() {
            let last = remaining[rows.len() - 1].fact.id().as_str();
            let anchor = self.anchor_at(&page.cut.anchor_id).expect("verified retained filing query cut");
            let scope = PageScope::new(&page.cut.anchor_id, &session.principal_id, session.policy_epoch, page.fingerprint)
                .map_err(|_| self.extracted_cursor_refusal(session))?;
            let token = PageTokenCodec::new(self.lane_secret).issue(&scope, format!("{last}.{}", anchor.digest().to_hex()))
                .map_err(|_| self.extracted_cursor_refusal(session))?;
            JsonValue::string(token)
        } else { JsonValue::Null };
        Ok((rows, cursor))
    }
}
