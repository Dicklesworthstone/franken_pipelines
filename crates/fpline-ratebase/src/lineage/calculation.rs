use super::*;
use crate::kahn::{KahnRow, compute_kahn};
use fpline_claim::{
    FilingAccuracyDeclaration, FilingForm, FilingLocator, FilingPeriod, FilingRespondent,
    FilingValueView,
};
use fpline_money::Ccy;
use fpline_units::Unit;

fn authority<'a>(
    spec: &'a LineagePlanSpec,
    id: &ScopeId,
    issues: &mut Vec<LineageIssue>,
) -> Option<&'a SourceAuthority> {
    let Some(source) = spec.sources.get(id) else {
        issues.push(LineageIssue::MissingAuthority(id.clone()));
        return None;
    };
    match source.admission.available_to_decider {
        AvailabilityTime::Unknown => {
            issues.push(LineageIssue::VintageUnspecified(id.clone()));
            return None;
        }
        AvailabilityTime::Supported(value) if !value.available_by(spec.cut.at()) => {
            issues.push(LineageIssue::AvailabilityLookahead(id.clone()));
            return None;
        }
        _ => {}
    }
    if source.admission.sequence > spec.cut.sequence() {
        issues.push(LineageIssue::AvailabilityLookahead(id.clone()));
        return None;
    }
    Some(source)
}
fn period(spec: &LineagePlanSpec, field: Operand) -> TimeInterval {
    if field.is_base() {
        spec.base_period
    } else {
        spec.end_period
    }
}

fn amount(
    selected: &FilingSelection,
    required: &FactRequirement,
    field: Operand,
    spec: &LineagePlanSpec,
    issues: &mut Vec<LineageIssue>,
) -> Option<Rational> {
    let id = &required.fact_id;
    let value = selected.fact().value();
    if value
        .xbrl_accuracy()
        .is_some_and(|accuracy| accuracy.declaration() == FilingAccuracyDeclaration::Precision(0))
    {
        issues.push(LineageIssue::UnknownAccuracy(id.clone()));
        return None;
    }
    if matches!(
        value,
        FilingValueView::Nil { .. } | FilingValueView::Withdrawn { .. }
    ) {
        issues.push(LineageIssue::ValueUnavailable(id.clone()));
        return None;
    }
    let (number, lexical, source, reporting) = if field.is_cost() {
        let Ok((money, _)) = value.exact_money() else {
            issues.push(LineageIssue::UnitMismatch(id.clone()));
            return None;
        };
        if money.ccy() != Ccy::Usd {
            issues.push(LineageIssue::UnitMismatch(id.clone()));
            return None;
        }
        let reporting = if matches!(value, FilingValueView::ReportedMoney { .. }) {
            None
        } else {
            Some(money.reporting_scale())
        };
        (
            Rational::from_decimal(money.minor(), money.ccy().minor_scale()),
            money.wire_scale(),
            money.source_scale(),
            reporting,
        )
    } else {
        match value {
            FilingValueView::Quantity {
                quantity,
                unit,
                basis,
            } => {
                if quantity.validate().is_err()
                    || basis != &spec.barrel_mile_basis
                    || basis.unit() != Unit::BarrelMile
                    || unit != basis.unit().symbol()
                    || quantity.kind != basis.unit().kind().name()
                    || quantity.basis != basis.id().as_str()
                    || quantity.currency.is_some()
                {
                    issues.push(LineageIssue::UnitMismatch(id.clone()));
                    return None;
                }
                (
                    Rational::from_decimal(quantity.mantissa, quantity.scale),
                    quantity.scale,
                    quantity.source_scale,
                    Some(quantity.reporting_scale),
                )
            }
            FilingValueView::ReportedQuantity {
                quantity,
                unit,
                basis,
                ..
            } => {
                if basis != &spec.barrel_mile_basis
                    || basis.unit() != Unit::BarrelMile
                    || unit != basis.unit().symbol()
                {
                    issues.push(LineageIssue::UnitMismatch(id.clone()));
                    return None;
                }
                (
                    Rational::from_decimal(quantity.mantissa, quantity.scale),
                    quantity.scale,
                    quantity.source_scale,
                    None,
                )
            }
            _ => {
                issues.push(LineageIssue::UnitMismatch(id.clone()));
                return None;
            }
        }
    };
    if (lexical, source, reporting)
        != (
            required.lexical_scale,
            required.source_scale,
            required.reporting_scale,
        )
    {
        issues.push(LineageIssue::ScaleMismatch(id.clone()));
        return None;
    }
    match number {
        Ok(value) => Some(value),
        Err(_) => {
            issues.push(LineageIssue::ArithmeticRange(field));
            None
        }
    }
}

fn read_fact(
    reconstruction: &Reconstruction,
    cid: &str,
    field: Operand,
    required: &FactRequirement,
    allow_contributor: bool,
    counts: &BTreeMap<FilingFactId, usize>,
    ledger: &mut OperandLedger,
) -> Option<Rational> {
    let spec = &reconstruction.plan.spec;
    let start_issues = ledger.issues.len();
    let source = authority(spec, &required.source, &mut ledger.issues);
    let selected = reconstruction.selections.get(&required.fact_id);
    if selected.is_none() {
        ledger
            .issues
            .push(LineageIssue::MissingFact(required.fact_id.clone()));
    }
    let (Some(source), Some(selected)) = (source, selected) else {
        return None;
    };
    // Retain the real observed selection even when its registered key does not
    // match; a same-value wrong-column substitution remains inspectable.
    ledger.facts.push(RawFactWitness {
        selection: selected.clone(),
        requirement: required.clone(),
        source: source.clone(),
    });
    let fact = selected.fact();
    let id = &required.fact_id;
    if fact.id() != id
        || fact.key() != &required.key
        || fact.filing_id() != &required.filing_id
        || fact.publication_time() != required.publication_time
        || fact.extraction() != &required.extraction
        || fact.reporting_scope() != &required.reporting_scope
    {
        ledger
            .issues
            .push(LineageIssue::FactIdentityMismatch(id.clone()));
    }
    if selected.selection_digest() != required.selection_digest
        || selected.policy() != &required.policy
    {
        ledger
            .issues
            .push(LineageIssue::SelectionMismatch(id.clone()));
    }
    if selected.scope() != &spec.scope || fact.world() != &spec.scope.world {
        ledger.issues.push(LineageIssue::ScopeMismatch(id.clone()));
    }
    if selected.cut() != &spec.cut {
        ledger.issues.push(LineageIssue::CutMismatch(id.clone()));
    }
    if selected.require_operational().is_err() {
        ledger
            .issues
            .push(LineageIssue::HistoricalSelection(id.clone()));
    }
    if fact.key().cell.period != FilingPeriod::Duration(period(spec, field)) {
        ledger.issues.push(LineageIssue::WrongPeriod(id.clone()));
    }
    let respondent_valid = match &fact.key().cell.respondent {
        FilingRespondent::Cid(value) => {
            let bytes = value.as_str().as_bytes();
            bytes.len() == 7
                && bytes[0] == b'C'
                && bytes[1..].iter().all(u8::is_ascii_digit)
                && (allow_contributor || value.as_str() == cid)
        }
        FilingRespondent::Opid(_) => false,
    };
    if !respondent_valid {
        ledger
            .issues
            .push(LineageIssue::WrongRespondent(id.clone()));
    }
    if fact.key().cell.form != FilingForm::Form6
        || match &fact.key().cell.locator {
            FilingLocator::PageLine { page, .. } => page != "700",
            FilingLocator::Xbrl { .. } => false,
            FilingLocator::XbrlText { .. } => true,
        }
    {
        ledger
            .issues
            .push(LineageIssue::WrongSourceForm(id.clone()));
    }
    if !matches!(&source.pin, SourcePin::Raw(expected) if *expected == fact.source_sha256()) {
        ledger
            .issues
            .push(LineageIssue::AuthorityPinMismatch(required.source.clone()));
    }
    match fact.publication_time() {
        AvailabilityTime::Unknown => ledger
            .issues
            .push(LineageIssue::VintageUnspecified(required.source.clone())),
        AvailabilityTime::Supported(value) if !value.available_by(spec.cut.at()) => ledger
            .issues
            .push(LineageIssue::AvailabilityLookahead(required.source.clone())),
        _ => {}
    }
    if counts.get(id).is_some_and(|count| *count > 1) {
        ledger.issues.push(LineageIssue::DuplicateFact(id.clone()));
    }
    let value = amount(selected, required, field, spec, &mut ledger.issues);
    if ledger.issues.len() == start_issues {
        value
    } else {
        None
    }
}
fn operand(
    reconstruction: &Reconstruction,
    cid: &str,
    field: Operand,
    plan: &OperandPlan,
    counts: &BTreeMap<FilingFactId, usize>,
) -> OperandLedger {
    let mut ledger = OperandLedger {
        expected: plan.clone(),
        amount: None,
        facts: Vec::new(),
        steps: Vec::new(),
        issues: Vec::new(),
    };
    let mut current = read_fact(
        reconstruction,
        cid,
        field,
        &plan.initial,
        false,
        counts,
        &mut ledger,
    );
    for transform in &plan.transforms {
        let source = authority(
            &reconstruction.plan.spec,
            transform.authority(),
            &mut ledger.issues,
        )
        .cloned();
        let (kind, parameter, additional) = match transform {
            Transform::Scale { factor, .. } => {
                if !factor.is_positive() {
                    ledger
                        .issues
                        .push(LineageIssue::UnsupportedTransform(field));
                }
                (TransformKind::Scale, Some(*factor), None)
            }
            Transform::Correction { delta, .. } => (TransformKind::Correction, Some(*delta), None),
            Transform::FinalRoeAdjustment { delta, .. } => {
                if field != Operand::BaseCost
                    || encoding::period_year(reconstruction.plan.spec.base_period) != Ok(2019)
                {
                    ledger
                        .issues
                        .push(LineageIssue::UnsupportedTransform(field));
                }
                (TransformKind::FinalRoeAdjustment, Some(*delta), None)
            }
            Transform::Consolidate { fact, .. } => {
                let value = read_fact(reconstruction, cid, field, fact, true, counts, &mut ledger);
                (
                    TransformKind::Consolidate,
                    value,
                    Some(fact.fact_id.clone()),
                )
            }
        };
        // Later sources remain inspected/retained, but no fabricated intermediate
        // amount follows a missing or unsupported predecessor.
        if !ledger.issues.is_empty() {
            current = None;
        }
        if let (Some(before), Some(parameter), Some(source)) = (current, parameter, source) {
            let after = if kind == TransformKind::Scale {
                before.checked_mul(parameter)
            } else {
                before.checked_add(parameter)
            };
            match after {
                Ok(after) => {
                    ledger.steps.push(TransformWitness {
                        kind,
                        authority: source,
                        before,
                        after,
                        added_fact: additional,
                        parameter,
                    });
                    current = Some(after);
                }
                Err(_) => {
                    ledger.issues.push(LineageIssue::ArithmeticRange(field));
                    current = None;
                }
            }
        } else {
            current = None;
        }
    }
    ledger.amount = current;
    ledger
}

pub(super) fn reconstruct(
    reconstruction: &Reconstruction,
) -> Result<ReconstructionView, LineageError> {
    let spec = &reconstruction.plan.spec;
    // The guard has already checked all supplied sources. A malformed admission
    // cannot evade a material raw/artifact source merely by omitting its key.
    for source in spec.sources.values() {
        if !source
            .admission
            .restrictions
            .rights
            .sources()
            .iter()
            .any(|right| right.source == source.pin.rights_source())
        {
            return Err(LineageError::SourceRightsRequired);
        }
    }
    let mut issues = vec![LineageIssue::IdentityResolutionRequired];
    for source in [
        &spec.manifest,
        &spec.basis_source,
        &spec.ppi.authority,
        &spec.quantile_source,
    ] {
        authority(spec, source, &mut issues);
    }
    if spec.sources.get(&spec.basis_source).is_some_and(|source| {
        source.pin != SourcePin::Artifact(spec.barrel_mile_basis.source().digest())
    }) {
        issues.push(LineageIssue::AuthorityPinMismatch(
            spec.basis_source.clone(),
        ));
    }
    let global_complete = issues.len() == 1;
    let mut counts = BTreeMap::new();
    for row in &spec.rows {
        if let PlannedDisposition::Eligible { operands, .. } = &row.disposition {
            for operand in operands.values() {
                *counts
                    .entry(operand.initial.fact_id.clone())
                    .or_insert(0_usize) += 1;
                for transform in &operand.transforms {
                    if let Transform::Consolidate { fact, .. } = transform {
                        *counts.entry(fact.fact_id.clone()).or_insert(0) += 1;
                    }
                }
            }
        }
    }
    let mut rows = Vec::new();
    let mut numerical = Vec::new();
    for planned in &spec.rows {
        let mut row = FilerLedger {
            cid: planned.cid.clone(),
            disposition: FilerDisposition::Incomplete,
            operands: BTreeMap::new(),
            issues: vec![LineageIssue::IdentityResolutionRequired],
            disposition_authority: None,
            exclusion_reason: None,
        };
        match &planned.disposition {
            PlannedDisposition::Excluded {
                authority: source,
                reason,
            } => {
                row.disposition_authority = authority(spec, source, &mut row.issues).cloned();
                row.exclusion_reason = Some(reason.clone());
                if row.issues.len() == 1 && global_complete {
                    row.disposition = FilerDisposition::Excluded;
                }
            }
            PlannedDisposition::Eligible {
                authority: source,
                operands,
            } => {
                row.disposition_authority = authority(spec, source, &mut row.issues).cloned();
                for field in Operand::ALL {
                    if let Some(plan) = operands.get(&field) {
                        let value = operand(reconstruction, &planned.cid, field, plan, &counts);
                        row.issues.extend(value.issues.iter().cloned());
                        row.operands.insert(field, value);
                    } else {
                        row.issues.push(LineageIssue::MissingOperand(field));
                    }
                }
                if global_complete
                    && row.issues.len() == 1
                    && row.operands.values().all(|value| value.amount.is_some())
                {
                    let amount = |field| row.operands[&field].amount.expect("all operands checked");
                    match KahnRow::new(
                        &planned.cid,
                        amount(Operand::BaseCost),
                        amount(Operand::EndCost),
                        amount(Operand::BaseBarrelMiles),
                        amount(Operand::EndBarrelMiles),
                    ) {
                        Ok(value) => {
                            numerical.push(value);
                            row.disposition = FilerDisposition::Eligible;
                        }
                        Err(error) => row.issues.push(LineageIssue::Kahn(error)),
                    }
                }
            }
        }
        // Global provenance failures remain explicit on each affected CID.
        row.issues.extend(issues.iter().skip(1).cloned());
        rows.push(row);
    }
    let mut input = None;
    let mut kahn = None;
    let arithmetic_status = if rows
        .iter()
        .any(|row| row.disposition == FilerDisposition::Incomplete)
    {
        ArithmeticStatus::Incomplete
    } else {
        match KahnInput::new(numerical, spec.ppi.base, spec.ppi.end, spec.quantiles) {
            Err(error) => {
                issues.push(LineageIssue::Kahn(error));
                ArithmeticStatus::Failed
            }
            Ok(value) => {
                let status = match compute_kahn(&value) {
                    Ok(value) => {
                        kahn = Some(value);
                        ArithmeticStatus::Complete
                    }
                    Err(error) => {
                        issues.push(LineageIssue::Kahn(error));
                        ArithmeticStatus::Failed
                    }
                };
                input = Some(value);
                status
            }
        }
    };
    let mut view = ReconstructionView {
        plan_digest: reconstruction.plan.digest,
        rows,
        input,
        kahn,
        arithmetic_status,
        issues,
        digest: Digest::from_bytes([0; 32]),
    };
    view.digest = fingerprint(reconstruction, &view)?;
    Ok(view)
}
fn fingerprint(owner: &Reconstruction, view: &ReconstructionView) -> Result<Digest, LineageError> {
    let mut out = Encoder::new(b"fpline.ratebase.filing-reconstruction/1\0");
    out.digest(function_digest());
    out.digest(view.plan_digest);
    out.u64(owner.selections.len() as u64);
    for (key, value) in &owner.selections {
        out.text(key.as_str());
        out.digest(value.selection_digest());
    }
    out.byte(match view.arithmetic_status {
        ArithmeticStatus::Complete => 0,
        ArithmeticStatus::Incomplete => 1,
        ArithmeticStatus::Failed => 2,
    });
    encoding::issues(&mut out, &view.issues);
    out.u64(view.rows.len() as u64);
    for row in &view.rows {
        out.text(&row.cid);
        out.byte(match row.disposition {
            FilerDisposition::Eligible => 0,
            FilerDisposition::Excluded => 1,
            FilerDisposition::Incomplete => 2,
        });
        encoding::issues(&mut out, &row.issues);
        out.u64(row.operands.len() as u64);
        for (field, value) in &row.operands {
            out.byte(field.tag());
            match value.amount {
                None => out.byte(0),
                Some(value) => {
                    out.byte(1);
                    out.rational(value);
                }
            }
            encoding::issues(&mut out, &value.issues);
            out.u64(value.facts.len() as u64);
            for fact in &value.facts {
                out.digest(fact.selection.selection_digest());
                encoding::authority(&mut out, &fact.source)?;
            }
            out.u64(value.steps.len() as u64);
            for step in &value.steps {
                out.byte(match step.kind {
                    TransformKind::Scale => 0,
                    TransformKind::Correction => 1,
                    TransformKind::FinalRoeAdjustment => 2,
                    TransformKind::Consolidate => 3,
                });
                encoding::authority(&mut out, &step.authority)?;
                out.rational(step.before);
                out.rational(step.after);
                out.rational(step.parameter);
                match &step.added_fact {
                    None => out.byte(0),
                    Some(id) => {
                        out.byte(1);
                        out.text(id.as_str());
                    }
                }
            }
        }
    }
    match &view.input {
        None => out.byte(0),
        Some(value) => {
            out.byte(1);
            out.digest(value.digest());
        }
    }
    match &view.kahn {
        None => out.byte(0),
        Some(value) => {
            out.byte(1);
            out.digest(value.digest());
        }
    }
    Ok(out.finish())
}
