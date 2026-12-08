//! Validate a decision-time panel against the SourceCard registry retained
//! by the acquisition authority at the same cut.
use super::*;
use fpline_harvest::{SourceCatalog, cer::{
    CerCoverageQuantity, CerCoverageRead, CerCoverageRequest, CerSliceRead, CerValidatedSlice,
}};
use fpline_time::CivilDate;

#[allow(clippy::too_many_arguments)]
pub(super) fn validate_slice(
    catalog: &SourceCatalog,
    history: &CerGasHistory,
    series: &CerSeriesSnapshot,
    input: &FuelCerInput,
    ledger: &LedgerStore,
    snapshot: &CrossScheduleSnapshot,
    anchor: &Anchor,
    sender: &Label,
    context: &ViewContext<'_>,
) -> Result<Projected<CerValidatedSlice>, FuelCerError> {
    let last = input.spec.last_complete_year;
    let request = CerCoverageRequest {
        key: input.spec.series_key.clone(),
        start: CivilDate::new(last - 2, 1, 1).map_err(|_| CrossScheduleError::Arithmetic)?,
        end_exclusive: CivilDate::new(last + 1, 1, 1).map_err(|_| CrossScheduleError::Arithmetic)?,
        // BoundaryCoverage consumes the issuer's reported GJ per day.
        required: BTreeSet::from([CerCoverageQuantity::Energy]),
        schema: input.spec.schema.fingerprint(),
        read: CerCoverageRead::LatestAtCut,
    };
    let head = anchor.contexts.get(&fpline_ledger::ContextId::CellSrc)
        .ok_or(CerError::NoSourceCard)?;
    let pin = crate::harvest_store::decision_catalog_pin(
        ledger, &snapshot.decision.world, head, snapshot.cut.at(),
    )?.ok_or(CerError::NoSourceCard)?;
    let read = CerSliceRead::Decision { catalog, expected_catalog: pin };
    match history.project_validated_slice(&request, read, &snapshot.cut, sender, context)? {
        Projected::Visible(Ok(slice)) => {
            let selected = slice.coverage().current();
            if selected.source_sha256 != series.capture().source_sha256
                || selected.revision != series.capture().revision
                || slice.coverage().cut() != series.cut()
            {
                return Err(FuelCerError::Invalid("CER decision and comparison selected different vintages"));
            }
            Ok(Projected::Visible(slice))
        }
        Projected::Visible(Err(error)) => Err(error.into()),
        _ => Ok(Projected::NotFound),
    }
}
