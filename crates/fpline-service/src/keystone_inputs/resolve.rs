//! Guarded recovery and the source adapter for the shared BD-080 engine.
use super::*;
use fpline_claim::{
    Existence, FilingQuery, FilingReadMode, FilingSelection, GuardedOutput,
    Restriction, RightsManifest, guard, project_filing_calculation,
};
use fpline_core::hash::hash;
use fpline_cos::annual_period;
use fpline_harvest::cer::{
    CER_OIL_SERIES_FIELD, CerCapture, CerOilHistory, CerOilPanelRequest, CerOilSnapshot, MAX_CER_BYTES, MAX_CER_HISTORY_ROWS,
};
use fpline_ledger::{Anchor, LedgerStore};
use fpline_object::CasStore;
use fpline_regscreen::{
    keystone::{BorderDirection, CerFlow, FlowUnit, KeystoneYear, Line11Binding, reconcile_year},
    multiplier::{SourcePin, SourcePinSpec},
};
use fpline_units::{Rational, RoundingMode, RuntimeId};
use crate::filing_store::{filing_consumer_state, guard_filing_consumer_scope, operationally_available};
use crate::harvest_store::{
    guard_source_inputs, material_binding_reference, project_source_inputs, source_input_checked_at,
};

const MAX_REFS: usize = 32_768;

fn join(left: &SourceRestrictions, right: &SourceRestrictions) -> Result<SourceRestrictions, KeystoneInputError> {
    Ok(SourceRestrictions { label: left.label.join(&right.label)?, rights: left.rights.join(&right.rights)? })
}

fn source_restrictions(input: &KeystoneInput) -> Result<SourceRestrictions, KeystoneInputError> {
    let mut restrictions = SourceRestrictions {
        label: input.sender_taint.join(&Label::new([Restriction::Internal])?)?
            .join(&input.spec.admission.restrictions.label)?,
        rights: RightsManifest::new([])?,
    };
    for source in input.retained_sources() { restrictions = join(&restrictions, &source.restrictions)?; }
    Ok(restrictions)
}

fn permitted(scope: &FilingDecisionScope, restrictions: &SourceRestrictions, context: &ViewContext<'_>) -> bool {
    matches!(project_filing_calculation(&scope.world, &[], &[restrictions], &Label::public(), context,
        || Ok::<(), RecordError>(())), Ok(Projected::Visible(Ok(()))))
}

/// The full declaration, every raw capture, and the complete filing scope are
/// metadata-guarded before source-dependent diagnostics or any CAS verification.
fn preflight(
    ledger: &LedgerStore, input: &KeystoneInput, scope: &FilingDecisionScope,
    anchor: &Anchor, context: &ViewContext<'_>,
) -> Result<Projected<SourceRestrictions>, KeystoneInputError> {
    if input.captures.is_empty() || input.captures.len().saturating_add(input.supporting.len()).saturating_add(1) > MAX_KEYSTONE_CAPTURES
        || input.spec.years.len() > 6 || context.usage.form != DisclosureForm::TypedValue
        || input.retained_sources().iter().any(|source| source.world != scope.world)
    { return Ok(Projected::NotFound); }
    let Ok(retained) = source_restrictions(input) else { return Ok(Projected::NotFound); };
    let Ok(declared) = join(&retained, &input.spec.admission.restrictions) else { return Ok(Projected::NotFound); };
    let covered = |source: &SourceSha256| source.as_bytes() != &[0; 32]
        && declared.rights.sources().iter().any(|right| right.source.as_bytes() == source.as_bytes());
    if !covered(&input.spec.mapping_source)
        || input.spec.years.values().filter_map(|row| row.filing.as_ref()).any(|source|
            !source.source_pins_are_valid() || !source.binding.source_sha256s.iter().all(covered))
        || !permitted(scope, &declared, context)
    { return Ok(Projected::NotFound); }
    let mut usage = context.usage.clone();
    usage.sources.retain(|source, _| retained.rights.sources().contains(source));
    if retained.rights.sources().iter().any(|source| usage.sources.get(source)
        .is_none_or(|used| !used.fields.iter().any(|field| field.as_str() == CER_OIL_SERIES_FIELD)))
    { return Ok(Projected::NotFound); }
    for form in [DisclosureForm::TypedValue, DisclosureForm::FreeText] {
        usage.form = form;
        let source_context = ViewContext { usage: &usage, ..*context };
        if !matches!(guard(Some(GuardedOutput {
            world: &scope.world, label: &declared.label, rights: &retained.rights,
            existence: &Existence::ContentOnly, digest: hash(b"fpline.keystone-source-preflight/1"),
        }), &source_context, || ()), Ok(Projected::Visible(())))
            || !matches!(guard_source_inputs(ledger, &input.retained_sources(), &source_context)?, Projected::Visible(()))
        { return Ok(Projected::NotFound); }
    }
    if !matches!(guard_filing_consumer_scope(ledger, scope, context, anchor,
        anchor.record_time.observed_at())?, Projected::Visible(()))
    { return Ok(Projected::NotFound); }
    Ok(Projected::Visible(declared))
}

fn source_at_cut(
    ledger: &LedgerStore, source: &RetainedSourceInput, anchor: &Anchor, at: Instant,
    ready: &mut BTreeMap<ContextRef, bool>,
) -> Result<bool, KeystoneInputError> {
    if source.committed.seq > anchor.contexts.get(&source.committed.context).map_or(0, |head| head.seq)
        || !operationally_available(ledger, source.committed, at, ready)
    { return Ok(false); }
    if let Some(audit) = &source.material {
        let reference = material_binding_reference(audit)?;
        if reference.seq > anchor.contexts.get(&reference.context).map_or(0, |head| head.seq)
            || !operationally_available(ledger, reference, at, ready)
            || source_input_checked_at(source)?.is_some_and(|checked_at| checked_at > at)
        { return Ok(false); }
    }
    Ok(true)
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn resolve_keystone(
    ledger: &LedgerStore, cas: &CasStore, input: &KeystoneInput,
    scope: &FilingDecisionScope, anchor: &Anchor, registry: &Registry, context: &ViewContext<'_>,
) -> Result<Projected<ResolvedKeystone>, KeystoneInputError> {
    Ok(match resolve_keystone_with_legacy_source(ledger, cas, input, scope, anchor, registry, context)? {
        Projected::Visible((panel, _)) => Projected::Visible(panel),
        Projected::Redacted { digest, lane } => Projected::Redacted { digest, lane },
        Projected::NotFound => Projected::NotFound,
    })
}

/// Preserve the original DBF capture for a caller that independently authorizes raw access.
#[allow(clippy::too_many_arguments)]
pub(crate) fn resolve_keystone_with_legacy_source(
    ledger: &LedgerStore, cas: &CasStore, input: &KeystoneInput,
    scope: &FilingDecisionScope, anchor: &Anchor, registry: &Registry, context: &ViewContext<'_>,
) -> Result<Projected<(ResolvedKeystone, Option<RetainedFilingSource>)>, KeystoneInputError> {
    let Projected::Visible(mut restrictions) = preflight(ledger, input, scope, anchor, context)?
        else { return Ok(Projected::NotFound); };
    input.validate()?;
    if &input.spec.scope != scope { return Err(KeystoneError::SourceMismatch.into()); }
    let at = anchor.record_time.observed_at();
    let sequence = anchor.contexts.get(&ContextId::CellFil).map_or(0, |head| head.seq);
    if at > context.viewer.at() || input.spec.cut.at() > at || input.spec.cut.sequence() > sequence
        || input.spec.admission.sequence > sequence
    { return Err(KeystoneError::Lookahead.into()); }
    if input.spec.admission.available_to_decider == AvailabilityTime::Unknown {
        return Err(KeystoneError::VintageUnspecified.into());
    }
    if !input.spec.admission.available_to_decider.available_by(at) { return Err(KeystoneError::Lookahead.into()); }
    let cut = QueryCut::new(RuntimeId::parse(&anchor.anchor_id)
        .map_err(|_| KeystoneInputError::Invalid("Keystone retained anchor is invalid"))?, sequence, at)?;
    let policy = FilingVintagePolicy::LatestAsKnownAt(at);

    // A new capture must not change a past decision merely by becoming part
    // of today's installed declaration. Guard all metadata above, but open
    // only captures actually acquired, permission-bound and public at this cut.
    let mut ready = BTreeMap::new();
    let mut eligible = Vec::new();
    for capture in &input.captures {
        if source_at_cut(ledger, &capture.source, anchor, at, &mut ready)?
            && capture.publication.available_by(at)
        { eligible.push(capture); }
    }
    if eligible.is_empty() {
        return Err(if input.captures.iter().any(|capture| capture.publication == AvailabilityTime::Unknown) {
            KeystoneError::VintageUnspecified
        } else { KeystoneError::Lookahead }.into());
    }
    for source in std::iter::once(&input.mapping).chain(&input.supporting) {
        if !source_at_cut(ledger, source, anchor, at, &mut ready)? { return Err(KeystoneError::Lookahead.into()); }
    }
    let retained: Vec<_> = eligible.iter().map(|capture| &capture.source)
        .chain([&input.mapping]).chain(&input.supporting).collect();
    let Projected::Visible(verified) = project_source_inputs(ledger, cas, &retained, context)?
        else { return Ok(Projected::NotFound); };
    let mut cer_restrictions = SourceRestrictions {
        label: input.sender_taint.join(&Label::new([Restriction::Internal])?)?
            .join(&input.spec.admission.restrictions.label)?,
        rights: RightsManifest::new([])?,
    };
    let mut refs = BTreeSet::new();
    let mut material_sources = BTreeSet::new();
    for source in &verified {
        if source.metadata.retrieved_at > at { return Err(KeystoneError::Lookahead.into()); }
        cer_restrictions = join(&cer_restrictions, &source.restrictions)?;
        restrictions = join(&restrictions, &source.restrictions)?;
        material_sources.insert(source.metadata.source_sha256);
        for reference in &source.refs {
            if reference.seq > anchor.contexts.get(&reference.context).map_or(0, |head| head.seq)
                || !operationally_available(ledger, *reference, at, &mut ready)
            { return Err(KeystoneError::Lookahead.into()); }
            refs.insert(*reference);
        }
    }
    if !material_sources.contains(&input.spec.schema.source())
        || eligible.iter().any(|capture| !material_sources.contains(&capture.revision_source)
            || !material_sources.contains(&capture.publication_source))
    { return Err(KeystoneError::SourceMismatch.into()); }
    let mut parsed = Vec::new();
    let mut parsed_rows = 0usize;
    let mut captures = Vec::new();
    for (capture, source) in eligible.iter().zip(&verified) {
        if source.metadata.size > MAX_CER_BYTES as u64 { return Err(CerError::Limit.into()); }
        let (_, bytes) = cas.get_verified(capture.source.raw.cas_root).map_err(CaptureError::from)?;
        if hash(&bytes) != capture.source.raw.content_digest { return Err(CerError::DigestMismatch.into()); }
        // This is the original owner's filing interpretation. Its sequence
        // remains a CELL-FIL sequence; original CELL-SRC references stay below.
        let snapshot = CerOilSnapshot::parse(&bytes, input.spec.schema.clone(), CerCapture {
            source_key: source.source_key.clone(), source_sha256: source.metadata.source_sha256,
            revision: capture.revision, revision_source: capture.revision_source,
            publication: capture.publication, publication_source: capture.publication_source,
            retrieved_at: source.metadata.retrieved_at, scope: scope.clone(),
            admission: FilingAdmission { restrictions: cer_restrictions.clone(), ..input.spec.admission.clone() },
        })?;
        parsed_rows = parsed_rows.checked_add(snapshot.rows().len()).ok_or(CerError::Limit)?;
        if parsed_rows > MAX_CER_HISTORY_ROWS { return Err(CerError::Limit.into()); }
        parsed.push(snapshot);
        captures.push(KeystoneCaptureEvidence {
            source_key: source.source_key.clone(), endpoint: source.metadata.endpoint.clone(),
            source_sha256: source.metadata.source_sha256, cas_root: capture.source.raw.cas_root,
            content_digest: capture.source.raw.content_digest, committed: capture.source.committed,
            refs: source.refs.clone(), retrieved_at: source.metadata.retrieved_at,
            revision: capture.revision, revision_source: capture.revision_source,
            publication: capture.publication, publication_source: capture.publication_source,
        });
    }
    let history = CerOilHistory::new(parsed)?;
    let projected = if let Some(catalog) = &input.decision_catalog {
        let mut months = BTreeMap::<CerMonthlySeriesKey, BTreeSet<Month>>::new();
        for (&year, row) in &input.spec.years {
            for key in [&row.heavy_key, &row.light_key] {
                let required = months.entry(key.clone()).or_default();
                for month in 1..=12 {
                    required.insert(Month::new(year, month)
                        .map_err(|_| KeystoneInputError::Invalid("invalid Keystone month"))?);
                }
            }
        }
        let head = anchor.contexts.get(&ContextId::CellSrc).ok_or(CerError::NoSourceCard)?;
        let pin = crate::harvest_store::decision_catalog_pin(ledger, &scope.world, head, at)?
            .ok_or(CerError::NoSourceCard)?;
        let request = CerOilPanelRequest { schema: input.spec.schema.fingerprint(), months };
        history.project_throughput_panel(&request, &catalog.parsed, pin, &cut, &input.sender_taint, context)?
    } else {
        let keys = input.spec.years.values().flat_map(|year| [&year.heavy_key, &year.light_key]).cloned().collect();
        history.project_series(&keys, &cut, &input.sender_taint, context)?
    };
    let series = match projected {
        Projected::Visible(Ok(series)) => series,
        Projected::Visible(Err(error)) => return Err(error.into()),
        _ => return Ok(Projected::NotFound),
    };
    let capture = captures.iter().find(|capture| capture.source_sha256 == series.capture().source_sha256
        && capture.revision == series.capture().revision && capture.retrieved_at == series.capture().retrieved_at)
        .ok_or(KeystoneInputError::Invalid("selected CER oil capture has no retained authority"))?;
    let AvailabilityTime::Supported(publication) = capture.publication
        else { return Err(KeystoneError::VintageUnspecified.into()); };
    // SourcePin's receipt field names the actual retained completion batch;
    // no new receipt, publication proof or qualification is minted here.
    let pin = SourcePin::from_supplied(SourcePinSpec {
        world: scope.world.clone(), receipt: RuntimeId::parse(&format!("rcpt_{}", capture.committed.digest))
            .map_err(|_| KeystoneInputError::Invalid("invalid retained CER receipt reference"))?,
        receipt_digest: capture.committed.digest, source_sha256: *capture.source_sha256.as_bytes(),
        locator: capture.endpoint.clone(), vintage: format!("cer-revision:{}", capture.revision),
        publication_time: publication, available_to_decider: series.material_availability(),
        sequence: series.material_sequence(),
    }).map_err(KeystoneError::from)?;

    let Projected::Visible(state) = filing_consumer_state(ledger, cas, scope, registry, context, anchor, at)?
        else { return Ok(Projected::NotFound); };
    restrictions = join(&restrictions, &state.restrictions)?;
    refs.extend(state.refs.iter().copied());
    if refs.len() > MAX_REFS { return Err(KeystoneInputError::Invalid("Keystone evidence exceeds its reference bound")); }
    if !permitted(scope, &restrictions, context) { return Ok(Projected::NotFound); }
    let retained_cells: BTreeSet<_> = state.facts.values().map(|record| record.fact.key().cell.clone()).collect();
    let mut legacy_source = None;
    let mut selections: BTreeMap<i32, Option<FilingSelection>> = BTreeMap::new();
    let mut sources = BTreeMap::new();
    for (year, row) in &input.spec.years {
        let mut selected = None;
        if let Some(slot) = &row.filing {
            let query = FilingQuery { cell: slot.binding.cell.clone(), parser: slot.binding.extraction.clone(),
                policy: Some(policy.clone()), cut: cut.clone(), mode: FilingReadMode::Operational, require_fact: None };
            match state.history.project(&query, context)? {
                Projected::Visible(Ok(actual)) => {
                    if !slot.matches_selection(&actual) { return Err(KeystoneError::SourceMismatch.into()); }
                    material_sources.extend(actual.material_source_sha256s().iter().copied());
                    let record = state.facts.get(actual.fact().id())
                        .ok_or(KeystoneInputError::Invalid("selected Keystone filing is absent from retained authority"))?;
                    if !source_coordinate_matches(&row.coordinate, &record.provenance) {
                        return Err(KeystoneError::SourceMismatch.into());
                    }
                    if *year == 2020 { legacy_source = Some(record.source.clone()); }
                    sources.insert(actual.fact().id().clone(), KeystoneSource {
                        fact: record.fact.clone(), provenance: record.provenance.clone(), committed: record.committed,
                    });
                    selected = Some(actual);
                },
                Projected::Visible(Err(FilingQueryError::NoFactInDomain)) => {},
                Projected::NotFound if !retained_cells.contains(&slot.binding.cell) => {},
                Projected::Visible(Err(error)) => return Err(error.into()),
                _ => return Ok(Projected::NotFound),
            }
        }
        selections.insert(*year, selected);
    }
    if input.spec.years.values().filter_map(|row| row.filing.as_ref())
        .any(|slot| !slot.binding.source_sha256s.is_subset(&material_sources))
    { return Err(KeystoneError::SourceMismatch.into()); }
    let mut years = BTreeMap::new();
    for (year, row) in &input.spec.years {
        let period = annual_period(*year, input.spec.reporting_utc_offset_seconds)
            .map_err(|_| KeystoneInputError::Invalid("invalid Keystone reporting calendar"))?;
        if period.end() > at { return Err(KeystoneError::Lookahead.into()); }
        let observed: Vec<_> = series.rows().iter().filter(|value| value.month.year() == *year
            && (value.key == row.heavy_key || value.key == row.light_key)).collect();
        let mut missing_months = BTreeSet::new();
        for month in 1..=12 {
            let month = Month::new(*year, month).map_err(|_| KeystoneInputError::Invalid("invalid Keystone month"))?;
            for (key, product) in [(&row.heavy_key, Product::Heavy), (&row.light_key, Product::Light)] {
                if !observed.iter().any(|value| value.month == month && &value.key == key && value.throughput.is_some()) {
                    missing_months.insert((month, product));
                }
            }
        }
        let result = if !missing_months.is_empty() || observed.len() != 24 {
            Err(KeystoneError::Incomplete)
        } else if let Some(filing) = selections.remove(year).flatten() {
            let flows = observed.iter().map(|value| {
                let quantity = value.throughput.as_ref().ok_or(KeystoneError::Incomplete)?;
                Ok(CerFlow {
                    source: pin.fingerprint(), record: value.record, period: value.month,
                    product: if value.key == row.heavy_key { Product::Heavy } else { Product::Light },
                    company: value.key.company.clone(), point: value.key.point.clone(), trade_type: "Export".into(),
                    direction: BorderDirection::IntoUnitedStates, unit: FlowUnit::ThousandCubicMetresPerDay,
                    daily_token: exact_decimal(quantity.value())?,
                })
            }).collect::<Result<Vec<_>, KeystoneError>>()?;
            let binding = Line11Binding {
                raw_mapping_sha256: input.spec.mapping_source, year: *year,
                reporting_utc_offset_seconds: input.spec.reporting_utc_offset_seconds,
                published_company: row.heavy_key.company.clone(), cer_snapshot: pin.fingerprint(),
                selected_fact: filing.fact().id().clone(), selection_digest: filing.selection_digest(),
                filed_source_sha256: filing.fact().source_sha256(), coordinate: row.coordinate.clone(),
                filed_basis: input.spec.filed_basis.clone(),
                admission: FilingAdmission { restrictions: restrictions.clone(), ..input.spec.admission.clone() },
            };
            let admitted = KeystoneYear { binding, snapshot: pin.clone(), observations: flows,
                cer_admission: series.capture().admission.clone(), filing };
            match reconcile_year(&admitted, scope, &cut, &policy, &input.sender_taint, context)? {
                Projected::Visible(result) => result,
                _ => return Ok(Projected::NotFound),
            }
        } else { Err(KeystoneError::Incomplete) };
        years.insert(*year, KeystoneAnnualView { year: *year, period, observed_rows: observed.len(), missing_months, result });
    }
    Ok(Projected::Visible((ResolvedKeystone { cut, years, series, captures, sources, restrictions,
        evidence_refs: refs.into_iter().collect(), input_anchor_digest: anchor.digest() }, legacy_source)))
}

/// Keep the owner's logical binding tied to the actual extractor's source
/// kind, table and printed coordinate. Respondent/row crosswalk interpretation
/// remains explicit owner evidence, not an inference from a matching amount.
fn source_coordinate_matches(expected: &InterstateLine, provenance: &JsonValue) -> bool {
    let Some(address) = provenance.get("address") else { return false; };
    let Some(coordinate) = provenance.get("coordinate") else { return false; };
    if address.get("form").and_then(JsonValue::as_str) != Some("6")
        || address.get("page").and_then(JsonValue::as_str) != Some("700")
        || address.get("line").and_then(JsonValue::as_str) != Some("11")
    { return false; }
    match expected {
        InterstateLine::LegacyDbf { table, column, .. } =>
            coordinate.get("kind").and_then(JsonValue::as_str) == Some("dbf")
                && coordinate.get("table").and_then(JsonValue::as_str) == Some(table.as_str())
                && address.get("column").and_then(JsonValue::as_str) == Some(column.as_str()),
        InterstateLine::Xbrl { .. } => coordinate.get("kind").and_then(JsonValue::as_str) == Some("xbrl"),
    }
}

/// The CSV parser accepts scientific and quoted decimal tokens. The shared
/// arithmetic owner takes a plain decimal, so render the parsed exact value
/// without rounding. The original token and byte span remain in `series`.
fn exact_decimal(value: Rational) -> Result<String, KeystoneError> {
    for scale in 0..=38 {
        let Ok(rounded) = value.round_scaled(scale, RoundingMode::Exact) else { continue; };
        if Rational::from_decimal(rounded.value, scale)? != value { return Err(KeystoneError::SourceMismatch); }
        let negative = rounded.value < 0;
        let digits = rounded.value.unsigned_abs().to_string();
        let magnitude = if scale == 0 { digits } else {
            let width = usize::from(scale);
            if digits.len() <= width {
                format!("0.{}{}", "0".repeat(width - digits.len()), digits)
            } else {
                let point = digits.len() - width;
                format!("{}.{}", &digits[..point], &digits[point..])
            }
        };
        return Ok(if negative { format!("-{magnitude}") } else { magnitude });
    }
    Err(KeystoneError::Invalid("CER reported rate has no bounded exact decimal representation"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parsed_scientific_rate_keeps_the_exact_decimal_value() {
        assert_eq!(exact_decimal(Rational::from_decimal(79_493_647_464, 15).unwrap()).unwrap(), "0.000079493647464");
        assert_eq!(exact_decimal(Rational::from_decimal(-125, 2).unwrap()).unwrap(), "-1.25");
        assert_eq!(exact_decimal(Rational::ZERO).unwrap(), "0");
    }
    #[test]
    fn decimal_adapter_never_rounds_nonterminating_values() {
        assert!(exact_decimal(Rational::new(1, 3).unwrap()).is_err());
        assert_eq!(exact_decimal(Rational::new(1, 8).unwrap()).unwrap(), "0.125");
    }
}
