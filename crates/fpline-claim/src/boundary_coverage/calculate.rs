use super::*;
use crate::calibration::compare;
use crate::filing_quarters::{FilingQuantityCoordinate, FilingQuarterInputs};
use crate::{
    FilingAccuracyDeclaration, FilingLocator, FilingPeriod, FilingRespondent, FilingValueView,
};
use fpline_units::{BasisDefinition, BtuDef, Unit, constants, hash};

pub(super) fn run(
    input: &BoundaryCoverageRequest,
    sender: &Label,
    context: &ViewContext<'_>,
) -> Result<BoundaryCoverageView, BoundaryError> {
    validate(input)?;
    let conversion = BoundaryConversion {
        registry_id: "CONST-BTU-IT-J",
        gigajoules_per_dth: constants::dth_it_gigajoules(),
        basis: input.energy_basis.clone(),
    };
    let mut indexed = BTreeMap::<CivilDate, Vec<&BoundaryEnergyDay>>::new();
    for day in &input.series.days {
        indexed.entry(day.date).or_default().push(day);
    }
    let mut windows = BTreeMap::new();
    for year in (input.last_complete_year - 2)..=input.last_complete_year {
        let keys = std::iter::once(BoundaryWindowKey::Annual(year))
            .chain((1..=4).map(|quarter| BoundaryWindowKey::Quarter { year, quarter }));
        for key in keys {
            let mut view = daily_window(
                key,
                input.reporting_utc_offset_seconds,
                &indexed,
                conversion.gigajoules_per_dth,
            )?;
            let receipts = match key {
                BoundaryWindowKey::Annual(year) => annual(input, year).map(|value| (value, None)),
                BoundaryWindowKey::Quarter { year, quarter } => {
                    quarter_value(input, year, quarter, sender, context)
                        .map(|view| (view.value(), Some(view)))
                }
            };
            match receipts {
                Err(error) => view.refusal = Some(error),
                Ok((receipts, quarter)) => {
                    view.receipts_dth = Some(receipts);
                    view.quarter = quarter;
                    if !receipts.is_positive() {
                        view.refusal = Some(BoundaryError::NonpositiveReceipts);
                    } else if let Some(numerator) = view.numerator_dth {
                        // Arithmetic faults refuse the individual window without shrinking the roster.
                        match ratios(input, numerator, receipts) {
                            Ok((share, lower, break_even)) => {
                                view.share = Some(share);
                                view.lower_share = lower;
                                view.break_even_gigajoules_per_thousand_cubic_metres = break_even;
                            }
                            Err(error) => view.refusal = Some(error),
                        }
                    }
                }
            }
            view.state = window_state(key, &view);
            windows.insert(key, view);
        }
    }
    let state = if windows.values().any(|v| v.state == BoundaryState::Failed) {
        BoundaryState::Failed
    } else if windows
        .values()
        .any(|v| v.state == BoundaryState::Provisional)
    {
        BoundaryState::Provisional
    } else {
        BoundaryState::Qualified
    };
    let minimum = windows
        .iter()
        .filter(|(key, _)| matches!(key, BoundaryWindowKey::Quarter { .. }))
        .map(|(_, view)| view.share)
        .collect::<Option<Vec<_>>>()
        .and_then(|shares| shares.into_iter().min_by(|a, b| compare(*a, *b)));
    let heat_margin = match minimum.filter(|share| share.is_positive()) {
        Some(minimum_quarter_share) => {
            let relative = floor().checked_div(minimum_quarter_share)?;
            Some(BoundaryHeatMargin {
                minimum_quarter_share,
                break_even_gigajoules_per_thousand_cubic_metres: fixed_factor(
                    &input.series.heat_basis,
                )
                .map(|factor| factor.checked_mul(relative))
                .transpose()?,
                maximum_adverse_fraction: Rational::ONE.checked_sub(relative)?,
            })
        }
        None => None,
    };
    let mut request = input.clone();
    request.series.days.sort_by(|a, b| {
        a.date
            .cmp(&b.date)
            .then(a.source.cmp(&b.source))
            .then(a.locator.cmp(&b.locator))
            .then_with(|| match (a.energy_gj, b.energy_gj) {
                (None, None) => std::cmp::Ordering::Equal,
                (None, Some(_)) => std::cmp::Ordering::Less,
                (Some(_), None) => std::cmp::Ordering::Greater,
                (Some(a), Some(b)) => compare(a, b),
            })
    });
    let fingerprint = hash(&identity::bytes(&request)?);
    Ok(BoundaryCoverageView {
        request,
        windows,
        state,
        heat_margin,
        conversion,
        fingerprint,
    })
}

fn floor() -> Rational {
    Rational::new(4, 5).expect("nonzero constant denominator")
}
fn fixed_factor(basis: &BoundaryHeatBasis) -> Option<Rational> {
    match basis {
        BoundaryHeatBasis::Fixed {
            gigajoules_per_thousand_cubic_metres,
            ..
        } => Some(*gigajoules_per_thousand_cubic_metres),
        BoundaryHeatBasis::Daily { .. } => None,
    }
}
fn ratios(
    input: &BoundaryCoverageRequest,
    numerator: Rational,
    receipts: Rational,
) -> Result<(Rational, Option<Rational>, Option<Rational>), BoundaryError> {
    let share = numerator.checked_div(receipts)?;
    let lower = input
        .adverse_heat
        .as_ref()
        .map(|bound| {
            Rational::ONE
                .checked_sub(bound.adverse_fraction)
                .and_then(|factor| share.checked_mul(factor))
        })
        .transpose()?;
    let break_even = if share.is_positive() {
        fixed_factor(&input.series.heat_basis)
            .map(|factor| factor.checked_mul(floor())?.checked_div(share))
            .transpose()?
    } else {
        None
    };
    Ok((share, lower, break_even))
}
fn window_state(key: BoundaryWindowKey, view: &BoundaryWindowView) -> BoundaryState {
    if view.refusal.is_some()
        || view
            .share
            .is_none_or(|share| compare(share, floor()).is_lt())
    {
        return BoundaryState::Failed;
    }
    if view.lower_share.is_none_or(|lower| match key {
        BoundaryWindowKey::Annual(_) => compare(lower, floor()).is_lt(),
        BoundaryWindowKey::Quarter { .. } => compare(lower, floor()).is_le(),
    }) {
        BoundaryState::Provisional
    } else {
        BoundaryState::Qualified
    }
}

fn admission(value: &FilingAdmission, cut: &QueryCut, at: Instant) -> Result<(), BoundaryError> {
    value.fingerprint()?;
    if value.sequence > cut.sequence() || !value.available_to_decider.available_by(at) {
        return Err(BoundaryError::AvailabilityLookahead);
    }
    Ok(())
}
fn key_valid(key: &BoundarySeriesKey) -> bool {
    // Published CER names may contain CRLF; exact text remains a source identity.
    let label = |text: &str| !text.trim().is_empty() && text.len() <= 4096 && !text.contains('\0');
    [
        &key.company,
        &key.pipeline,
        &key.point,
        &key.direction,
        &key.trade_type,
    ]
    .into_iter()
    .all(|value| label(value))
        && key.commodity.as_deref().is_none_or(label)
        && key.product.as_deref().is_none_or(label)
}
fn locator_valid(text: &str) -> bool {
    !text.trim().is_empty() && text.len() <= 4096 && !text.chars().any(char::is_control)
}
fn validate(input: &BoundaryCoverageRequest) -> Result<(), BoundaryError> {
    if !(3..=9998).contains(&input.last_complete_year)
        || input.family == FilingQuarterFamily::OilForm6
        || input.commodity.as_str() != "natural_gas"
        || !key_valid(&input.series_key)
    {
        return Err(BoundaryError::Invalid(
            "gas three-year panel or series identity",
        ));
    }
    let cid = input.cid.as_str().strip_prefix('C').unwrap_or("");
    if cid.len() != 6 || !cid.bytes().all(|c| c.is_ascii_digit()) {
        return Err(BoundaryError::Invalid("six-digit gas respondent CID"));
    }
    let at = match input.policy {
        FilingVintagePolicy::LatestAsKnownAt(at) => at,
        _ => input.cut.at(),
    };
    let first = BoundaryWindowKey::Annual(input.last_complete_year - 2)
        .period(input.reporting_utc_offset_seconds)?;
    let last = BoundaryWindowKey::Annual(input.last_complete_year)
        .period(input.reporting_utc_offset_seconds)?;
    let panel =
        TimeInterval::new(first.start(), last.end()).map_err(|_| BoundaryError::Arithmetic)?;
    if at > input.cut.at() || panel.end() > at {
        return Err(BoundaryError::AvailabilityLookahead);
    }
    admission(&input.admission, &input.cut, at)?;
    admission(&input.series.admission, &input.cut, at)?;
    if input.series.material_sequence > input.cut.sequence()
        || !input.series.material_availability.available_by(at)
    {
        return Err(BoundaryError::AvailabilityLookahead);
    }
    if input.series.selection_digest.as_bytes() == &[0; 32]
        || input.series.material_sequence < input.series.admission.sequence
        || !input
            .series
            .material_witnesses
            .contains(&input.series.admission.witness)
        || input
            .series
            .material_witnesses
            .iter()
            .any(|witness| witness.as_bytes() == &[0; 32])
    {
        return Err(BoundaryError::SourceMismatch);
    }
    if input.series.decision != input.decision
        || input.series.cut != input.cut
        || input.series.key != input.series_key
        || input.series.reporting_utc_offset_seconds != input.reporting_utc_offset_seconds
    {
        return Err(BoundaryError::SourceMismatch);
    }
    if !input.series.publication.available_by(at) || input.series.retrieved_at > at {
        return Err(BoundaryError::AvailabilityLookahead);
    }
    if input.series.kind != BoundarySeriesKind::ReportedGasEnergy {
        return Err(BoundaryError::ScheduledAsMeasured);
    }
    if input.energy_basis.unit() != Unit::Dth
        || !matches!(input.energy_basis.definition(),
        BasisDefinition::Energy { btu: BtuDef::It, joules_per_btu } if *joules_per_btu == constants::btu_it_joules())
    {
        return Err(BoundaryError::BasisMismatch);
    }
    let year_valid =
        |year: i32| ((input.last_complete_year - 2)..=input.last_complete_year).contains(&year);
    if input.annual_receipts.keys().any(|year| !year_valid(*year))
        || input
            .quarterly_receipts
            .keys()
            .any(|(year, quarter)| !year_valid(*year) || !(1..=4).contains(quarter))
    {
        return Err(BoundaryError::Invalid("filing outside registered panel"));
    }
    if input
        .series
        .days
        .iter()
        .any(|day| !input.series.sources.contains(&day.source) || !locator_valid(&day.locator))
    {
        return Err(BoundaryError::SourceMismatch);
    }
    if fixed_factor(&input.series.heat_basis).is_some_and(|factor| !factor.is_positive()) {
        return Err(BoundaryError::Invalid("positive fixed heat factor"));
    }
    if let Some(bound) = &input.adverse_heat {
        admission(&bound.admission, &input.cut, at)?;
        if bound.series_key != input.series_key
            || bound.series_selection_digest != input.series.selection_digest
            || bound.heat_basis != input.series.heat_basis
            || bound.reporting_utc_offset_seconds != input.reporting_utc_offset_seconds
            || !bound.period.contains_interval(panel)
            || input.series.sources.contains(&bound.source)
            || bound.source == input.series.heat_basis.source()
            || !locator_valid(&bound.locator)
        {
            return Err(BoundaryError::SourceMismatch);
        }
        if bound.adverse_fraction.numerator() < 0
            || compare(bound.adverse_fraction, Rational::ONE).is_gt()
        {
            return Err(BoundaryError::Invalid(
                "adverse heat fraction outside [0,1]",
            ));
        }
    }
    Ok(())
}

fn daily_window(
    key: BoundaryWindowKey,
    offset: i32,
    indexed: &BTreeMap<CivilDate, Vec<&BoundaryEnergyDay>>,
    kappa: Rational,
) -> Result<BoundaryWindowView, BoundaryError> {
    let expected_period = key.period(offset)?;
    let civil = |at: Instant| {
        at.checked_add_seconds(i64::from(offset))
            .and_then(Instant::to_utc)
            .map(|local| local.date())
            .map_err(|_| BoundaryError::Arithmetic)
    };
    let (mut date, end) = (
        civil(expected_period.start())?,
        civil(expected_period.end())?,
    );
    let mut view = BoundaryWindowView {
        expected_period,
        numerator_dth: None,
        receipts_dth: None,
        share: None,
        lower_share: None,
        break_even_gigajoules_per_thousand_cubic_metres: None,
        state: BoundaryState::Failed,
        missing_days: vec![],
        duplicate_days: vec![],
        unavailable_days: vec![],
        refusal: None,
        quarter: None,
    };
    let mut energy = Ok(Rational::ZERO);
    while date < end {
        match indexed.get(&date).map(Vec::as_slice) {
            None => view.missing_days.push(date),
            Some([day]) => match day.energy_gj {
                Some(value) if value.numerator() >= 0 => {
                    energy = energy.and_then(|sum| sum.checked_add(value));
                }
                _ => view.unavailable_days.push(date),
            },
            Some(_) => view.duplicate_days.push(date),
        }
        date = date
            .checked_add_days(1)
            .map_err(|_| BoundaryError::Arithmetic)?;
    }
    if !view.missing_days.is_empty()
        || !view.duplicate_days.is_empty()
        || !view.unavailable_days.is_empty()
    {
        view.refusal = Some(BoundaryError::IncompleteDailySeries);
    } else {
        match energy.and_then(|sum| sum.checked_div(kappa)) {
            Ok(total) => view.numerator_dth = Some(total),
            Err(_) => view.refusal = Some(BoundaryError::Arithmetic),
        }
    }
    Ok(view)
}

fn coordinate_matches(input: &BoundaryCoverageRequest, locator: &FilingLocator) -> bool {
    match (&input.filing_system, locator) {
        (BoundarySystemScope::LegacyPageLines, FilingLocator::PageLine { page, line, .. }) => {
            page == "520" && line == "16"
        }
        (
            BoundarySystemScope::Xbrl {
                system_axis,
                system_member,
            },
            FilingLocator::Xbrl {
                element,
                dimensions,
                ..
            },
        ) => {
            element.local_name == "QuantityOfNaturalGasReceivedByUtility"
                && dimensions.len() == 1
                && dimensions.get(system_axis) == Some(system_member)
        }
        _ => false,
    }
}
fn coordinate(locator: &FilingLocator) -> Option<FilingQuantityCoordinate> {
    match locator {
        FilingLocator::PageLine { page, line, column } => {
            Some(FilingQuantityCoordinate::PageLine {
                page: page.clone(),
                line: line.clone(),
                column: column.clone(),
            })
        }
        FilingLocator::Xbrl {
            element,
            dimensions,
            ..
        } => Some(FilingQuantityCoordinate::Xbrl {
            element: element.clone(),
            dimensions: dimensions.clone(),
        }),
        _ => None,
    }
}
fn annual(input: &BoundaryCoverageRequest, year: i32) -> Result<Rational, BoundaryError> {
    let source = input
        .annual_receipts
        .get(&year)
        .ok_or(BoundaryError::MissingAnnualReceipts)?;
    let expected = BoundaryWindowKey::Annual(year).period(input.reporting_utc_offset_seconds)?;
    if source.binding.cell.respondent != FilingRespondent::Cid(input.cid.clone())
        || source.binding.cell.form != input.family.annual_form()
        || source.binding.cell.period != FilingPeriod::Duration(expected)
        || !coordinate_matches(input, &source.binding.cell.locator)
    {
        return Err(BoundaryError::SourceMismatch);
    }
    let selected = source
        .selected
        .as_ref()
        .ok_or(BoundaryError::UnavailableReceipts)?;
    selected
        .require_operational()
        .map_err(FilingQuarterError::from)?;
    if selected.scope() != &input.decision
        || selected.cut() != &input.cut
        || selected.policy() != &input.policy
        || !source.matches_selection(selected)
    {
        return Err(BoundaryError::SourceMismatch);
    }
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
                return Err(BoundaryError::UnavailableReceipts);
            }
            (quantity.mantissa, quantity.scale, unit, basis)
        }
        FilingValueView::Nil { .. } | FilingValueView::Withdrawn { .. } => {
            return Err(BoundaryError::UnavailableReceipts);
        }
        _ => return Err(BoundaryError::BasisMismatch),
    };
    if basis != &input.energy_basis || unit != Unit::Dth.symbol() {
        return Err(BoundaryError::BasisMismatch);
    }
    Ok(Rational::from_decimal(mantissa, scale)?)
}
fn quarter_value(
    input: &BoundaryCoverageRequest,
    year: i32,
    quarter: u8,
    sender: &Label,
    context: &ViewContext<'_>,
) -> Result<FilingQuarterView, BoundaryError> {
    let request = input
        .quarterly_receipts
        .get(&(year, quarter))
        .ok_or(BoundaryError::MissingQuarterReceipts)?;
    let c = &request.contract;
    if request.quarter != quarter
        || c.year != year
        || c.scope != input.decision
        || c.cut != input.cut
        || c.policy != input.policy
        || c.family != input.family
        || c.respondent != FilingRespondent::Cid(input.cid.clone())
        || c.basis != input.energy_basis
        || c.reporting_utc_offset_seconds != input.reporting_utc_offset_seconds
        || request
            .inputs
            .sources()
            .iter()
            .any(|source| !coordinate_matches(input, &source.binding.cell.locator))
    {
        return Err(BoundaryError::SourceMismatch);
    }
    if let Some(annual) = input.annual_receipts.get(&year) {
        if coordinate(&annual.binding.cell.locator).as_ref() != Some(&c.coordinate)
            || annual
                .selected
                .as_ref()
                .is_some_and(|selection| selection.fact().key().vintage != c.vintage)
        {
            return Err(BoundaryError::SourceMismatch);
        }
        match &request.inputs {
            FilingQuarterInputs::AnnualMinusYtd { annual: used, .. } if used != annual => {
                return Err(BoundaryError::SourceMismatch);
            }
            FilingQuarterInputs::Direct(source) if quarter == 4 => {
                if let (Some(left), Some(right)) = (&source.selected, &annual.selected) {
                    if left.fact().filing_id() != right.fact().filing_id()
                        || left.fact().source_sha256() != right.fact().source_sha256()
                        || left.fact().filing_act() != right.fact().filing_act()
                    {
                        return Err(BoundaryError::SourceMismatch);
                    }
                }
            }
            _ => {}
        }
    }
    match request
        .project(sender, context)
        .map_err(RecordError::from)?
    {
        Projected::Visible(result) => result.map_err(BoundaryError::from),
        _ => Err(BoundaryError::Invalid(
            "quarter disclosure changed after aggregate guard",
        )),
    }
}
