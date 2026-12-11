//! Exact captured notice spans and BLS monthly observations.
//! The captured owner interpretation chooses roles and rounding; this adapter
//! neither classifies prose nor supplies missing authority or observations.
use super::*;
use fpline_claim::{LegalPayloadView, LegalView};
use fpline_core::{hash::sha256_bytes, rate_basis::{
    RateBasisAuthority, RateBasisAuthorityStatus, RateBasisKnowledgeCut,
}};
use fpline_filing::bls::decode_bls_months;
use fpline_regscreen::multiplier::{
    AnnualPrecision, MonthlyCalendar, MonthlyObservation, MonthlySet, MonthlySetSpec,
    NoticeBasis, NoticeBasisSpec, NoticeContext, ObservationStatus, PinnedRounding,
    PublishedAnnualFigure, SourcePin, reconstruct, source_signed_adjustment,
};
use fpline_units::{ClauseId, RuntimeId};

fn invalid() -> NoticeInputError { NoticeInputError::Invalid("notice exact source span or selected clause differs") }
pub(super) fn native_cut(cut: &QueryCut) -> RateBasisKnowledgeCut {
    RateBasisKnowledgeCut { anchor: cut.anchor().clone(), sequence: cut.sequence(),
        at_unix_seconds: cut.at().unix_seconds() }
}
fn repin(source: &SourcePin, locator: String) -> Result<SourcePin, NoticeInputError> {
    let mut spec = source.spec().clone(); spec.locator = locator;
    Ok(SourcePin::from_supplied(spec)?)
}
struct Terms<'a> {
    input: &'a NoticeInput,
    bytes: &'a BTreeMap<SourceSha256, Vec<u8>>,
    pins: &'a BTreeMap<SourceSha256, SourcePin>,
    values: Vec<NoticeTerm>,
}
impl Terms<'_> {
    fn text(&mut self, role: &str, span: &NoticeTextSpan, numeric: bool) -> Result<String, NoticeInputError> {
        let source = self.bytes.get(&span.source).ok_or_else(invalid)?;
        let raw = std::str::from_utf8(source).map_err(|_| invalid())?;
        let text = raw.get(span.start..span.end).filter(|text| !text.is_empty()).ok_or_else(invalid)?;
        // Do not extract a convenient prefix, exponent fragment, signless
        // suffix or decimal tail from a different printed number.
        if numeric {
            let continuation = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '+' | '-' | '−');
            let mut before = raw[..span.start].chars().rev();
            let left = before.next();
            let mut after = raw[span.end..].chars();
            let right = after.next();
            // A comma or full stop can delimit prose. Between digits it is
            // part of the printed quantity and cannot be silently dropped.
            if left.is_some_and(continuation) || right.is_some_and(continuation)
                || left == Some('.')
                || left == Some(',') && before.next().is_some_and(|c| c.is_ascii_digit())
                || matches!(right, Some('.' | ',')) && after.next().is_some_and(|c| c.is_ascii_digit())
            { return Err(invalid()); }
        }
        let source = &self.input.sources.get(&span.source).ok_or_else(invalid)?.input;
        let text_sha256 = SourceSha256::parse_hex(&Digest::from_bytes(sha256_bytes(text.as_bytes())).to_hex())?;
        self.values.push(NoticeTerm { role: role.into(), span: span.clone(), text: text.into(), text_sha256,
            cas_root: source.raw.cas_root, content_digest: source.raw.content_digest, committed: source.committed });
        Ok(text.into())
    }
    fn pin(&self, span: &NoticeTextSpan) -> Result<SourcePin, NoticeInputError> {
        let source = self.pins.get(&span.source).ok_or_else(invalid)?;
        repin(source, format!("notice.utf8-span@1:{}..{}", span.start, span.end))
    }
    fn rounding(&mut self, role: &str, spec: &NoticeRoundingSpec) -> Result<PinnedRounding, NoticeInputError> {
        self.text(role, &spec.authority, false)?;
        Ok(PinnedRounding { id: spec.id.clone(), mode: spec.mode, source: self.pin(&spec.authority)? })
    }
}

fn monthly(
    bytes: &BTreeMap<SourceSha256, Vec<u8>>, pins: &BTreeMap<SourceSha256, SourcePin>,
    source: SourceSha256, series: &str, year: i32,
) -> Result<MonthlySet, NoticeInputError> {
    let raw = bytes.get(&source).ok_or_else(invalid)?;
    let root = pins.get(&source).ok_or_else(invalid)?;
    let observations = decode_bls_months(raw, *source.as_bytes(), series, year)?.into_iter()
        .map(|row| Ok(MonthlyObservation {
            series_id: series.into(), period: row.period, release_vintage: root.spec().vintage.clone(),
            raw_token: row.raw_token,
            status: if row.preliminary { ObservationStatus::Preliminary } else { ObservationStatus::Unmarked },
            source: repin(root, row.locator)?,
        })).collect::<Result<Vec<_>, NoticeInputError>>()?;
    Ok(MonthlySet::from_supplied(MonthlySetSpec { series_id: series.into(), calendar_year: year,
        release_vintage: root.spec().vintage.clone(), source: root.clone(), observations })?)
}

/// Called only after the whole declaration and selected actual legal history
/// have passed current metadata guards and capture verification.
#[allow(clippy::too_many_arguments)]
pub(super) fn build(
    input: &NoticeInput, version: &NoticeVersionSpec, selected: &LegalView,
    legal_cut: &QueryCut, source_cut: &QueryCut, mapping: SourcePin,
    pins: &BTreeMap<SourceSha256, SourcePin>, bytes: &BTreeMap<SourceSha256, Vec<u8>>,
) -> Result<(MultiplierReconstruction, Vec<NoticeTerm>), NoticeInputError> {
    let LegalPayloadView::Clause { locator, text_sha256 } = selected.payload() else { return Err(invalid()); };
    let mut terms = Terms { input, bytes, pins, values: Vec::new() };
    let clause = terms.text("published_clause", &version.clause, false)?;
    if sha256_bytes(clause.as_bytes()) != *text_sha256.as_bytes() { return Err(invalid()); }
    let docket = terms.text("docket", &version.docket, false)?;
    let series_id = terms.text("series", &version.series, false)?;
    let adjustment_token = terms.text("adjustment", &version.adjustment, false)?;
    let signed_adjustment = source_signed_adjustment(&adjustment_token)?;
    let published_multiplier_token = terms.text("published_multiplier", &version.published_multiplier, true)?;
    let multiplier_rounding = terms.rounding("multiplier_rounding_authority", &version.multiplier_rounding)?;
    let prior = monthly(bytes, pins, version.prior_monthly, &series_id, input.spec.index_year - 2)?;
    let recent = monthly(bytes, pins, version.recent_monthly, &series_id, input.spec.index_year - 1)?;
    let annual_precision = match &version.annual_precision {
        NoticeAnnualPrecision::PublishedFigures { decimal_places, prior, recent } => AnnualPrecision::PublishedFigures {
            decimal_places: *decimal_places,
            prior: PublishedAnnualFigure { year: input.spec.index_year - 2,
                raw_token: terms.text("prior_published_annual", prior, true)?, source: terms.pin(prior)? },
            recent: PublishedAnnualFigure { year: input.spec.index_year - 1,
                raw_token: terms.text("recent_published_annual", recent, true)?, source: terms.pin(recent)? },
        },
        NoticeAnnualPrecision::RoundedMonthlyMean { decimal_places, rounding } =>
            AnnualPrecision::RoundedMonthlyMean { decimal_places: *decimal_places,
                rounding: terms.rounding("annual_rounding_authority", rounding)? },
    };
    let notice_source = repin(pins.get(&version.notice_source).ok_or_else(invalid)?,
        selected.instrument().locator.clone())?;
    let published_multiplier_source = repin(pins.get(&version.published_multiplier.source).ok_or_else(invalid)?,
        locator.clone())?;
    let context = NoticeContext { world: input.spec.scope.world.clone(), cut: native_cut(legal_cut),
        index_year: input.spec.index_year, notice_version: selected.instrument().version.as_str().into(),
        accession: selected.instrument().identity.as_str().into(), docket, effective: input.spec.effective,
        reporting_utc_offset_seconds: input.spec.reporting_utc_offset_seconds, notice_source,
        selection_source: mapping,
        authority: RateBasisAuthority {
            fact: RuntimeId::parse(&selected.id().to_string()).map_err(|_| invalid())?,
            // A stable adapter role for this exact immutable admitted clause.
            clause: ClauseId::parse(&format!("CLAUSE-notice-{}", selected.id().digest())).map_err(|_| invalid())?,
            status: RateBasisAuthorityStatus::Operative,
        },
        // Supersession and operative status come from the actual LegalHistory
        // selection. They are not reconstructed from dates or invented prose.
        history: Vec::new(),
    };
    let basis = NoticeBasis::from_supplied_at_source_cut(NoticeBasisSpec {
        context, series_id, monthly_calendar: MonthlyCalendar::CalendarYear,
        prior_monthly_set: prior.fingerprint(), recent_monthly_set: recent.fingerprint(), annual_precision,
        adjustment_token, signed_adjustment, adjustment_source: terms.pin(&version.adjustment)?,
        multiplier_rounding, published_multiplier_token, published_multiplier_source,
    }, native_cut(source_cut))?;
    let reconstruction = reconstruct(&basis, &prior, &recent)?;
    Ok((reconstruction, terms.values))
}
