//! A guarded, exact monthly series selection, independently replayed against
//! the retained BD-058 bytes before publishing the two reported columns.
use super::*;
use fpline_claim::{
    Existence, FilingAdmission, FilingCell, FilingExtraction, FilingFact, FilingFactSpec,
    FilingForm, FilingKey, FilingLocator, FilingPeriod, FilingValue, FilingVintage, Label,
    LegalFact,
};
use fpline_core::hash::hash;
use fpline_firm::{CER_THROUGHPUT, CommittedTranche, Filed, FilingScope, OilVolume, Raw};
use fpline_formats::json::{Value as V, encode_sorted};
use fpline_harvest::cer::{
    CerMonthlySeriesKey, CerOilSeriesSnapshot, CerOilSnapshot, MAX_CER_BYTES,
};
use fpline_object::CasStore;
use fpline_time::{Month, TimeInterval};

/// The exact source dimensions have already been reconciled by the source
/// owner. No substring search for a particular point or company is allowed.
pub struct LiquidsSelection<'a> {
    pub scope: FilingScope,
    pub series: &'a CerOilSeriesSnapshot,
    pub committed_key: &'a CerMonthlySeriesKey,
    pub month: Month,
    pub root: Digest,
    pub filing: &'a LegalFact,
    pub vintage: FilingVintage,
}
fn id(s: &str) -> Result<ScopeId> {
    ScopeId::parse(s).map_err(|_| Error::Schema)
}
fn dimensions(k: &CerMonthlySeriesKey) -> Result<Digest> {
    // Service is the only permitted distinction between the two rows.
    let field = |s: &Option<String>| s.as_ref().map_or(V::Null, V::string);
    let values = V::Array(vec![
        V::string("firm.cer-dimensions/1"),
        V::string(&k.company),
        V::string(&k.pipeline),
        V::string(&k.point),
        field(&k.direction),
        field(&k.trade_type),
        field(&k.commodity),
        field(&k.product),
    ]);
    Ok(hash(&encode_sorted(&values).map_err(|_| Error::Schema)?))
}
impl LiquidsSelection<'_> {
    pub fn tranche(&self, cas: &CasStore, view: &ViewContext<'_>) -> Result<CommittedTranche> {
        let Ok(Projected::Visible(Ok(selected))) = self.series.project(&Label::public(), view)
        else {
            return Err(Error::Grant);
        };
        let Ok(Projected::Visible(Ok(act))) = self.filing.project(view) else {
            return Err(Error::Grant);
        };
        let capture = selected.capture();
        if selected.scope().world != *self.scope.world()
            || selected.scope().world != *view.viewer.world()
        {
            return Err(Error::World);
        }
        if self.scope.system().as_str() != "SYS-LIQ-1"
            || self.committed_key.service.as_deref() != Some("Committed")
            || !selected.keys().contains(self.committed_key)
            || selected.keys().len() > 2
            || !act.provenance().sources.contains(&capture.source_sha256)
            || act.time().publication_time() != capture.publication
        {
            return Err(Error::Support);
        }
        if selected.cut().at() > view.viewer.at() {
            return Err(Error::Future);
        }
        let key = dimensions(self.committed_key)?;
        for k in selected.keys() {
            if dimensions(k)? != key
                || !matches!(
                    k.service.as_deref(),
                    Some("Committed" | "Uncommitted" | "Spot")
                )
            {
                return Err(Error::Support);
            }
        }
        let manifest = cas.verify_object(self.root).map_err(|_| Error::Replay)?;
        if manifest.total_bytes > MAX_CER_BYTES as u64
            || manifest.raw_sha256 != *capture.source_sha256.as_bytes()
            || manifest
                .provenance
                .as_ref()
                .is_none_or(|p| p.source_key != capture.source_key)
        {
            return Err(Error::Replay);
        }
        let (_, bytes) = cas.get_verified(self.root).map_err(|_| Error::Replay)?;
        let parsed = CerOilSnapshot::parse(&bytes, selected.schema().clone(), capture.clone())
            .map_err(|_| Error::Replay)?;
        let admission = FilingAdmission {
            restrictions: selected.source_restrictions().clone(),
            ..capture.admission.clone()
        };
        let raw = Raw {
            sha256: capture.source_sha256,
            root: self.root,
            run: selected.fingerprint(),
        };
        let boundary = |m: Month| Instant::from_utc(m.start(), 0, 0, 0).map_err(|_| Error::Support);
        let period = TimeInterval::new(
            boundary(self.month)?,
            boundary(
                self.month
                    .checked_add_months(1)
                    .map_err(|_| Error::Support)?,
            )?,
        )
        .map_err(|_| Error::Support)?;
        let mut committed = None;
        let mut spot = None;
        for row in selected.rows().iter().filter(|row| row.month == self.month) {
            let index = usize::try_from(row.record)
                .ok()
                .and_then(|i| i.checked_sub(1))
                .ok_or(Error::Replay)?;
            if parsed.rows().get(index) != Some(row) || !selected.keys().contains(&row.key) {
                return Err(Error::Replay);
            }
            let primary = row.key == *self.committed_key;
            let Some(throughput) = &row.throughput else {
                if primary {
                    return Err(Error::Unavailable);
                }
                continue;
            };
            let line = OilVolume::locator(key, &row.locator)?;
            let field = |column: &str| -> Result<Filed> {
                let source = row.fields.get(column).ok_or(Error::Unavailable)?;
                if bytes.get(source.span.clone()) != Some(source.raw_token.as_bytes()) {
                    return Err(Error::Replay);
                }
                let cell = FilingCell {
                    respondent: self.scope.respondent().clone(),
                    form: FilingForm::Cer(id("cer.oil")?),
                    period: FilingPeriod::Duration(period),
                    locator: FilingLocator::PageLine {
                        page: "cer.oil".into(),
                        line: line.clone(),
                        column: Some(column.into()),
                    },
                };
                let fact = FilingFact::from_admitted_act(
                    FilingFactSpec {
                        key: FilingKey {
                            cell,
                            vintage: self.vintage,
                        },
                        world: self.scope.world().clone(),
                        filing_id: act.instrument().identity.clone(),
                        value: FilingValue::text(&source.value).map_err(|_| Error::Schema)?,
                        publication_time: capture.publication,
                        raw_token: source.raw_token.clone(),
                        source_sha256: capture.source_sha256,
                        extraction: FilingExtraction {
                            parser: id("cer.oil-csv")?,
                            parser_version: id(&format!("v1.{}", selected.schema().fingerprint()))?,
                        },
                        confidentiality: admission.restrictions.label.clone(),
                        rights: admission.restrictions.rights.clone(),
                        existence: Existence::ContentOnly,
                    },
                    self.filing,
                    &admission.restrictions,
                    &Label::public(),
                )
                .map_err(|_| Error::Authority)?;
                Filed::from_admitted(
                    self.scope.clone(),
                    Route::CerOil,
                    raw,
                    &fact,
                    self.filing,
                    &admission,
                    selected.cut(),
                    view,
                )
            };
            let value = OilVolume::reported(
                key,
                self.month,
                &row.locator,
                field("Service")?,
                field(CER_THROUGHPUT)?,
                view,
            )?;
            if value.value() != throughput.value() {
                return Err(Error::Replay);
            }
            let slot = if primary { &mut committed } else { &mut spot };
            if slot.replace(value).is_some() {
                return Err(Error::Support);
            }
        }
        CommittedTranche::new(committed.ok_or(Error::Unavailable)?, spot, view)
    }
}
