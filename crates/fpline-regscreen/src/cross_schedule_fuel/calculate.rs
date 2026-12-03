use super::*;
use fpline_claim::filing_quarters::{
    FilingQuarterConstruction, FilingQuarterInputs, filing_ytd_period,
};
use fpline_claim::{
    FilingAccuracyDeclaration, FilingLocator, FilingPeriod, FilingRespondent, FilingValueView,
};
use fpline_units::Unit;
use std::{cmp::Ordering, collections::BTreeSet};

pub(super) fn snapshot(
    input: &CrossScheduleSnapshot,
    cer: &BTreeMap<FuelCaseKey, CerComparisonInputs>,
    sender: &Label,
    context: &ViewContext<'_>,
) -> Result<CrossScheduleView, CrossScheduleError> {
    input.admission.fingerprint()?;
    let at = match &input.policy {
        FilingVintagePolicy::LatestAsKnownAt(at) => *at,
        _ => input.cut.at(),
    };
    if at > input.cut.at()
        || input.admission.sequence > input.cut.sequence()
        || !input.admission.available_to_decider.available_by(at)
    {
        return Err(CrossScheduleError::AvailabilityLookahead);
    }
    if input.energy_basis.unit() != Unit::Dth {
        return Err(CrossScheduleError::BasisMismatch);
    }
    for citation in input.citations() {
        if citation.locator.trim().is_empty()
            || citation.locator.len() > 4096
            || citation.locator.chars().any(char::is_control)
        {
            return Err(CrossScheduleError::Invalid("source citation locator"));
        }
    }
    let mut cases = BTreeMap::new();
    let mut seen = Vec::<&CrossScheduleCase>::new();
    let mut population_cells = BTreeSet::new();
    for case in &input.cases {
        let digits = case.key.cid.as_str().strip_prefix('C').unwrap_or("");
        if digits.len() != 6
            || !digits.bytes().all(|byte| byte.is_ascii_digit())
            || case.family == FilingQuarterFamily::OilForm6
        {
            return Err(CrossScheduleError::Invalid("gas filing CID or form family"));
        }
        filing_ytd_period(case.key.year, 4, input.reporting_utc_offset_seconds)?;
        if let FuelSystemScope::Xbrl {
            system_axis,
            station_axis,
            ..
        } = &case.system
            && system_axis == station_axis
        {
            return Err(CrossScheduleError::Invalid("system/station axes alias"));
        }
        if !matches!(case.system, FuelSystemScope::LegacyPageLines)
            && seen.iter().any(|other| {
                other.key.cid == case.key.cid
                    && other.key.year == case.key.year
                    && other.system == case.system
            })
        {
            return Err(CrossScheduleError::Duplicate);
        }
        seen.push(case);
        let mut case_cells = BTreeSet::new();
        if let Some(a) = &case.station_fuel {
            case_cells.insert(a.page520_fuel.binding.cell.clone());
            case_cells.extend(a.stations.iter().map(|row| row.source.binding.cell.clone()));
        }
        case_cells.extend(
            case.annual_quarters
                .iter()
                .map(|line| line.annual.binding.cell.clone()),
        );
        if let Some(peak) = &case.peak_day {
            case_cells.insert(peak.page520_deliveries_including_fuel.binding.cell.clone());
            case_cells.insert(peak.page518_reported_peak_day.binding.cell.clone());
        }
        if case_cells
            .into_iter()
            .any(|cell| !population_cells.insert((case.annual_source, cell)))
        {
            return Err(CrossScheduleError::Duplicate);
        }
        let mut ids = BTreeSet::new();
        let mut cells = BTreeSet::new();
        let mut lines = BTreeMap::new();
        for line in &case.annual_quarters {
            if !ids.insert(line.id.clone()) || !cells.insert(line.annual.binding.cell.clone()) {
                return Err(CrossScheduleError::Duplicate);
            }
            lines.insert(
                line.id.clone(),
                annual_quarters(input, case, line, sender, context),
            );
        }
        let view = CrossScheduleCaseView {
            station_fuel: case
                .station_fuel
                .as_ref()
                .map(|a| station_fuel(input, case, a)),
            annual_quarters: lines,
            peak_day: case
                .peak_day
                .as_ref()
                .map(|peak| peak_day(input, case, peak)),
            cer_comparison: match cer.get(&case.key) {
                Some(sources) => match super::cer::compare(input, case, sources, sender, context) {
                    Ok(view) => CerComparison::Compared(Box::new(view)),
                    Err(CrossScheduleError::DisclosureUnavailable) => {
                        return Err(CrossScheduleError::DisclosureUnavailable);
                    }
                    Err(error) => CerComparison::Refused(error),
                },
                None => CerComparison::NoMatchedSeries,
            },
        };
        if cases.insert(case.key.clone(), view).is_some() {
            return Err(CrossScheduleError::Duplicate);
        }
    }
    let mut snapshot = input.clone();
    snapshot.cases.sort_by(|a, b| a.key.cmp(&b.key));
    for case in &mut snapshot.cases {
        if let Some(a) = &mut case.station_fuel {
            a.stations.sort_by(|a, b| a.id.cmp(&b.id));
        }
        case.annual_quarters.sort_by(|a, b| a.id.cmp(&b.id));
        for line in &mut case.annual_quarters {
            line.quarters.sort_by_key(|quarter| quarter.quarter);
        }
    }
    Ok(CrossScheduleView { snapshot, cases })
}

fn check_slot(
    input: &CrossScheduleSnapshot,
    case: &CrossScheduleCase,
    source: &FilingQuarterSource,
    page: &str,
    station: bool,
) -> Result<(), CrossScheduleError> {
    let cell = &source.binding.cell;
    let period = filing_ytd_period(case.key.year, 4, input.reporting_utc_offset_seconds)?;
    if cell.respondent != FilingRespondent::Cid(case.key.cid.clone())
        || cell.form != case.family.annual_form()
        || cell.period != FilingPeriod::Duration(period)
        || !source.binding.source_sha256s.contains(&case.annual_source)
    {
        return Err(CrossScheduleError::SourceMismatch);
    }
    check_coordinate(&case.system, &cell.locator, page, station)?;
    if let Some(selected) = &source.selected {
        selected
            .require_operational()
            .map_err(FilingQuarterError::from)?;
        let fact = selected.fact();
        if !source.matches_selection(selected)
            || selected.scope() != &input.decision
            || selected.cut() != &input.cut
            || selected.policy() != &input.policy
            || fact.key().vintage != case.vintage
            || fact.filing_id() != &case.annual_filing_id
            || fact.source_sha256() != case.annual_source
        {
            return Err(CrossScheduleError::SourceMismatch);
        }
    }
    Ok(())
}
fn check_coordinate(
    system: &FuelSystemScope,
    locator: &FilingLocator,
    page: &str,
    station: bool,
) -> Result<(), CrossScheduleError> {
    match (system, locator) {
        (FuelSystemScope::LegacyPageLines, FilingLocator::PageLine { page: actual, .. })
            if actual == page =>
        {
            Ok(())
        }
        (
            FuelSystemScope::Xbrl {
                system_axis,
                system_member,
                station_axis,
            },
            FilingLocator::Xbrl { dimensions, .. },
        ) if dimensions.get(system_axis) == Some(system_member)
            && dimensions.len() == (if station { 2 } else { 1 })
            && (!station || dimensions.contains_key(station_axis)) =>
        {
            Ok(())
        }
        _ => Err(CrossScheduleError::SourceMismatch),
    }
}
fn observe(
    input: &CrossScheduleSnapshot,
    source: &FilingQuarterSource,
) -> Result<FuelObservation, CrossScheduleError> {
    let Some(selected) = &source.selected else {
        return Ok(FuelObservation::Absent);
    };
    let (mantissa, scale, unit, basis) = match selected.fact().value() {
        FilingValueView::Quantity {
            quantity,
            unit,
            basis,
        } => (quantity.mantissa, quantity.scale, unit, basis),
        FilingValueView::ReportedQuantity {
            quantity,
            unit,
            basis,
            accuracy,
        } => {
            if accuracy.declaration() == FilingAccuracyDeclaration::Precision(0) {
                return Ok(FuelObservation::UnknownAccuracy);
            }
            (quantity.mantissa, quantity.scale, unit, basis)
        }
        FilingValueView::Nil { reason } => return Ok(FuelObservation::Nil(reason.clone())),
        FilingValueView::Withdrawn { reason } => {
            return Ok(FuelObservation::Withdrawn(reason.clone()));
        }
        _ => return Err(CrossScheduleError::NonNumeric),
    };
    if basis != &input.energy_basis || unit != Unit::Dth.symbol() {
        return Err(CrossScheduleError::BasisMismatch);
    }
    Ok(FuelObservation::Exact(Rational::from_decimal(
        mantissa, scale,
    )?))
}
fn same_annual_act(
    sources: impl IntoIterator<Item = Option<fpline_claim::LegalFactId>>,
) -> Result<(), CrossScheduleError> {
    let acts: BTreeSet<_> = sources.into_iter().flatten().collect();
    if acts.len() > 1 {
        Err(CrossScheduleError::SourceMismatch)
    } else {
        Ok(())
    }
}
fn selected_act(source: &FilingQuarterSource) -> Option<fpline_claim::LegalFactId> {
    source
        .selected
        .as_ref()
        .map(|selection| selection.fact().filing_act())
}

fn station_fuel(
    input: &CrossScheduleSnapshot,
    case: &CrossScheduleCase,
    sources: &StationFuelInputs,
) -> Result<StationFuelView, CrossScheduleError> {
    check_slot(input, case, &sources.page520_fuel, "520", false)?;
    same_annual_act(
        std::iter::once(selected_act(&sources.page520_fuel))
            .chain(sources.stations.iter().map(|row| selected_act(&row.source))),
    )?;
    let page520_fuel = observe(input, &sources.page520_fuel)?;
    let mut stations = Vec::new();
    let mut ids = BTreeSet::new();
    let mut cells = BTreeSet::from([sources.page520_fuel.binding.cell.clone()]);
    let mut station_members = BTreeSet::new();
    for row in &sources.stations {
        if !ids.insert(row.id.clone()) || !cells.insert(row.source.binding.cell.clone()) {
            return Err(CrossScheduleError::Duplicate);
        }
        check_slot(input, case, &row.source, "508", true)?;
        if !matches!(row.role, StationRowRole::NonFuel(_))
            && let (
                FuelSystemScope::Xbrl { station_axis, .. },
                FilingLocator::Xbrl { dimensions, .. },
            ) = (&case.system, &row.source.binding.cell.locator)
            && !station_members.insert(dimensions.get(station_axis).cloned())
        {
            return Err(CrossScheduleError::Duplicate);
        }
        let observation = if matches!(row.role, StationRowRole::NonFuel(_)) {
            if row.source.selected.is_some() {
                FuelObservation::NonFuel
            } else {
                FuelObservation::Absent
            }
        } else {
            observe(input, &row.source)?
        };
        stations.push(StationFuelObservation {
            id: row.id.clone(),
            role: row.role.clone(),
            observation,
        });
    }
    stations.sort_by(|a, b| a.id.cmp(&b.id));
    let tolerance_dth = page520_fuel.value().map(tolerance).transpose()?;
    let mut view = StationFuelView {
        page520_fuel,
        stations,
        raw_station_sum: None,
        adjusted_station_sum: None,
        raw_delta: None,
        adjusted_delta: None,
        raw_relative_delta: None,
        adjusted_relative_delta: None,
        tolerance_dth,
        subtotal_candidates: Vec::new(),
        excluded_subtotal: None,
        class: FuelScreenClass::MissingInputs,
    };
    let fuel_rows: Vec<_> = view
        .stations
        .iter()
        .filter(|row| !matches!(row.role, StationRowRole::NonFuel(_)))
        .collect();
    if fuel_rows.is_empty()
        || !fuel_rows
            .iter()
            .any(|row| matches!(row.role, StationRowRole::Fuel))
    {
        view.class = FuelScreenClass::Unsupported(FuelUnsupported::EmptyStationRoster);
        return Ok(view);
    }
    let Some(values) = fuel_rows
        .iter()
        .map(|row| row.observation.value())
        .collect::<Option<Vec<_>>>()
    else {
        return Ok(view);
    };
    let sum = values
        .iter()
        .try_fold(Rational::ZERO, |sum, value| sum.checked_add(*value))?;
    view.raw_station_sum = Some(sum);
    let Some(reference) = view.page520_fuel.value() else {
        return Ok(view);
    };
    let tolerance = tolerance_dth.ok_or(CrossScheduleError::Arithmetic)?;
    let delta = sum.checked_sub(reference)?;
    view.raw_delta = Some(delta);
    view.raw_relative_delta = relative(delta, reference)?;
    if reference.numerator() < 0 || values.iter().any(|value| value.numerator() < 0) {
        view.class = FuelScreenClass::Unsupported(FuelUnsupported::NegativeFuel);
        return Ok(view);
    }
    for (row, value) in fuel_rows.iter().zip(&values) {
        if value.is_positive() && within(value.checked_sub(sum.checked_sub(*value)?)?, tolerance)? {
            view.subtotal_candidates.push(row.id.clone());
        }
    }
    let declared: Vec<_> = fuel_rows
        .iter()
        .filter(|row| matches!(row.role, StationRowRole::DeclaredSubtotal(_)))
        .collect();
    let adjusted = if declared.is_empty() {
        sum
    } else if declared.len() == 1
        && ((view.subtotal_candidates.len() == 1 && view.subtotal_candidates[0] == declared[0].id)
            || (sum == Rational::ZERO && declared[0].observation.value() == Some(Rational::ZERO)))
    {
        view.excluded_subtotal = Some(declared[0].id.clone());
        sum.checked_sub(
            declared[0]
                .observation
                .value()
                .ok_or(CrossScheduleError::Arithmetic)?,
        )?
    } else {
        view.class = FuelScreenClass::Unsupported(
            if declared.len() > 1 || view.subtotal_candidates.len() > 1 {
                FuelUnsupported::AmbiguousSubtotal
            } else {
                FuelUnsupported::SubtotalNotEstablished
            },
        );
        return Ok(view);
    };
    let adjusted_delta = adjusted.checked_sub(reference)?;
    view.adjusted_station_sum = Some(adjusted);
    view.adjusted_delta = Some(adjusted_delta);
    view.adjusted_relative_delta = relative(adjusted_delta, reference)?;
    view.class = if within(adjusted_delta, tolerance)? {
        if view.excluded_subtotal.is_some() && !within(delta, tolerance)? {
            FuelScreenClass::ExplainedSubtotal
        } else {
            FuelScreenClass::Consistent
        }
    } else if view.excluded_subtotal.is_none() && !view.subtotal_candidates.is_empty() {
        FuelScreenClass::Unsupported(FuelUnsupported::AmbiguousSubtotal)
    } else {
        FuelScreenClass::IssuerDiscrepancy
    };
    Ok(view)
}

fn annual_quarters(
    input: &CrossScheduleSnapshot,
    case: &CrossScheduleCase,
    sources: &AnnualQuarterLine,
    sender: &Label,
    context: &ViewContext<'_>,
) -> Result<AnnualQuarterView, CrossScheduleError> {
    check_slot(input, case, &sources.annual, "520", false)?;
    let printed_line = match sources.line {
        Page520Line::Receipts => Some("16"),
        Page520Line::DeliveriesIncludingFuel => Some("30"),
        Page520Line::Lauf => Some("32"),
        Page520Line::FiledTotal => Some("34"),
        Page520Line::Fuel => None,
    };
    if let (Some(expected), FilingLocator::PageLine { line, .. }) =
        (printed_line, &sources.annual.binding.cell.locator)
        && line != expected
    {
        return Err(CrossScheduleError::SourceMismatch);
    }
    let annual = observe(input, &sources.annual)?;
    let mut quarters = BTreeMap::new();
    let mut annual_dependent = false;
    for request in &sources.quarters {
        let c = &request.contract;
        if c.scope != input.decision
            || c.cut != input.cut
            || c.policy != input.policy
            || c.year != case.key.year
            || c.respondent != FilingRespondent::Cid(case.key.cid.clone())
            || c.family != case.family
            || c.vintage != case.vintage
            || c.basis != input.energy_basis
            || c.reporting_utc_offset_seconds != input.reporting_utc_offset_seconds
            || !c.coordinate.matches(&sources.annual.binding.cell.locator)
        {
            return Err(CrossScheduleError::SourceMismatch);
        }
        for source in request.inputs.sources() {
            check_coordinate(&case.system, &source.binding.cell.locator, "520", false)?;
        }
        if let FilingQuarterInputs::AnnualMinusYtd { annual: used, .. } = &request.inputs {
            // A remainder using another annual vintage is not this comparison.
            if used.binding != sources.annual.binding || used.selected != sources.annual.selected {
                return Err(CrossScheduleError::SourceMismatch);
            }
        }
        if let FilingQuarterInputs::Direct(source) = &request.inputs
            && request.quarter == 4
        {
            if let Some(selected) = &source.selected {
                if selected.fact().filing_id() != &case.annual_filing_id
                    || selected.fact().source_sha256() != case.annual_source
                {
                    return Err(CrossScheduleError::SourceMismatch);
                }
                same_annual_act([selected_act(source), selected_act(&sources.annual)])?;
            }
        }
        let Projected::Visible(result) = request
            .project(sender, context)
            .map_err(|error| CrossScheduleError::Record(RecordError::from(error)))?
        else {
            return Err(CrossScheduleError::Invalid(
                "quarter disclosure not available after aggregate guard",
            ));
        };
        if let Ok(view) = &result {
            annual_dependent |= view.construction() == FilingQuarterConstruction::AnnualMinusYtd;
        }
        if quarters.insert(request.quarter, result).is_some() {
            return Err(CrossScheduleError::Duplicate);
        }
    }
    if quarters.keys().copied().collect::<Vec<_>>() != vec![1, 2, 3, 4] {
        return Err(CrossScheduleError::Invalid("complete four-quarter roster"));
    }
    if let Some(error) = quarters
        .values()
        .filter_map(|value| value.as_ref().err())
        .find(|error| !matches!(error, FilingQuarterError::Unavailable { .. }))
    {
        return Err(CrossScheduleError::Quarter(error.clone()));
    }
    let tolerance_dth = annual.value().map(tolerance).transpose()?;
    let values = quarters
        .values()
        .map(|quarter| quarter.as_ref().ok().map(FilingQuarterView::value))
        .collect::<Option<Vec<_>>>();
    let quarter_sum = values
        .map(|values| {
            values
                .into_iter()
                .try_fold(Rational::ZERO, Rational::checked_add)
        })
        .transpose()?;
    let delta = match (annual.value(), quarter_sum) {
        (Some(annual), Some(sum)) => Some(annual.checked_sub(sum)?),
        _ => None,
    };
    let class = match (delta, tolerance_dth) {
        (Some(_), Some(_)) if annual_dependent => {
            FuelScreenClass::Unsupported(FuelUnsupported::ConstructionIdentity)
        }
        (Some(delta), Some(tolerance)) => {
            if within(delta, tolerance)? {
                FuelScreenClass::Consistent
            } else {
                FuelScreenClass::IssuerDiscrepancy
            }
        }
        _ => FuelScreenClass::MissingInputs,
    };
    Ok(AnnualQuarterView {
        line: sources.line,
        annual,
        quarters,
        quarter_sum,
        delta,
        tolerance_dth,
        class,
    })
}

fn peak_day(
    input: &CrossScheduleSnapshot,
    case: &CrossScheduleCase,
    sources: &PeakDayInputs,
) -> Result<PeakDayView, CrossScheduleError> {
    check_slot(
        input,
        case,
        &sources.page520_deliveries_including_fuel,
        "520",
        false,
    )?;
    check_slot(
        input,
        case,
        &sources.page518_reported_peak_day,
        "518",
        false,
    )?;
    if let FilingLocator::PageLine { line, .. } = &sources
        .page520_deliveries_including_fuel
        .binding
        .cell
        .locator
        && line != "30"
    {
        return Err(CrossScheduleError::SourceMismatch);
    }
    if sources.page520_deliveries_including_fuel.binding.cell
        == sources.page518_reported_peak_day.binding.cell
    {
        return Err(CrossScheduleError::Duplicate);
    }
    same_annual_act([
        selected_act(&sources.page520_deliveries_including_fuel),
        selected_act(&sources.page518_reported_peak_day),
    ])?;
    let annual_deliveries = observe(input, &sources.page520_deliveries_including_fuel)?;
    let reported_peak_day = observe(input, &sources.page518_reported_peak_day)?;
    let average_daily_deliveries = annual_deliveries
        .value()
        .map(|annual| annual.checked_div(Rational::from_integer(365)))
        .transpose()?;
    let class = match (average_daily_deliveries, reported_peak_day.value()) {
        (Some(average), Some(_)) if average.numerator() < 0 => {
            FuelScreenClass::Unsupported(FuelUnsupported::NegativeDeliveries)
        }
        (Some(average), Some(peak)) => {
            if compare(average, peak) == Ordering::Greater {
                FuelScreenClass::IssuerDiscrepancy
            } else {
                FuelScreenClass::Consistent
            }
        }
        _ => FuelScreenClass::MissingInputs,
    };
    Ok(PeakDayView {
        annual_deliveries,
        reported_peak_day,
        divisor_days: 365,
        average_daily_deliveries,
        class,
        capacity: CapacityInference::UnsupportedReportedNumbersOnly,
    })
}

fn relative(delta: Rational, reference: Rational) -> Result<Option<Rational>, CrossScheduleError> {
    if reference.is_positive() {
        Ok(Some(delta.checked_div(reference)?))
    } else {
        Ok(None)
    }
}
fn abs(value: Rational) -> Result<Rational, CrossScheduleError> {
    Ok(if value.numerator() < 0 {
        value.checked_neg()?
    } else {
        value
    })
}
fn tolerance(reference: Rational) -> Result<Rational, CrossScheduleError> {
    let proportional = abs(reference.checked_div(Rational::from_integer(1_000_000))?)?;
    Ok(
        if compare(proportional, Rational::ONE) == Ordering::Greater {
            proportional
        } else {
            Rational::ONE
        },
    )
}
fn within(delta: Rational, tolerance: Rational) -> Result<bool, CrossScheduleError> {
    Ok(compare(delta, tolerance) != Ordering::Greater
        && compare(delta, tolerance.checked_neg()?) != Ordering::Less)
}
/// Continued-fraction comparison avoids overflowing a cross multiplication.
pub(super) fn compare(a: Rational, b: Rational) -> Ordering {
    if (a.numerator() < 0) != (b.numerator() < 0) {
        return a.numerator().cmp(&b.numerator());
    }
    let negative = a.numerator() < 0;
    let (mut n, mut d, mut m, mut e) = (
        a.numerator().unsigned_abs(),
        a.denominator(),
        b.numerator().unsigned_abs(),
        b.denominator(),
    );
    let mut reverse = negative;
    loop {
        let order = (n / d).cmp(&(m / e));
        if order != Ordering::Equal {
            return if reverse { order.reverse() } else { order };
        }
        let (r, s) = (n % d, m % e);
        if r == 0 || s == 0 {
            let order = r.cmp(&s);
            return if reverse { order.reverse() } else { order };
        }
        (n, d, m, e) = (d, r, e, s);
        reverse = !reverse;
    }
}
