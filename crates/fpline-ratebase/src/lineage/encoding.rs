use super::*;
use fpline_claim::{
    FilingDimensionValue, FilingForm, FilingLocator, FilingPeriod, FilingQName, FilingRespondent,
    FilingVintage,
};
use fpline_time::{CivilDate, Instant};
use fpline_units::{BasisDefinition, LiqBasis, Unit};
use std::collections::BTreeSet;

fn nonzero(value: Digest) -> Result<(), LineageError> {
    if value.as_bytes() == &[0; 32] {
        Err(LineageError::Invalid("zero lineage source identity"))
    } else {
        Ok(())
    }
}
fn text(value: &str) -> Result<(), LineageError> {
    if value.is_empty() || value.len() > MAX_TEXT || value.chars().any(char::is_control) {
        Err(LineageError::Invalid("lineage locator/text bound"))
    } else {
        Ok(())
    }
}
pub(super) fn period_year(period: TimeInterval) -> Result<i32, LineageError> {
    let year = period
        .start()
        .to_utc()
        .map_err(|_| LineageError::Invalid("lineage calendar period"))?
        .date()
        .year();
    let start_date =
        CivilDate::new(year, 1, 1).map_err(|_| LineageError::Invalid("lineage start year"))?;
    let end_date =
        CivilDate::new(year + 1, 1, 1).map_err(|_| LineageError::Invalid("lineage end year"))?;
    let start = Instant::from_utc(start_date, 0, 0, 0)
        .map_err(|_| LineageError::Invalid("lineage start instant"))?;
    let end = Instant::from_utc(end_date, 0, 0, 0)
        .map_err(|_| LineageError::Invalid("lineage end instant"))?;
    if period.start() != start || period.end() != end {
        return Err(LineageError::Invalid(
            "lineage endpoints require exact calendar-year durations",
        ));
    }
    Ok(year)
}
pub(super) fn validate(spec: &LineagePlanSpec) -> Result<(), LineageError> {
    if spec.rows.is_empty()
        || spec.rows.len() > MAX_KAHN_ROWS
        || spec.sources.len() > MAX_LINEAGE_SOURCES
    {
        return Err(LineageError::Invalid("lineage roster/source bound"));
    }
    nonzero(spec.scope.observation_policy)?;
    let base = period_year(spec.base_period)?;
    if period_year(spec.end_period)? - base != 5 {
        return Err(LineageError::Invalid(
            "lineage endpoints require a five-year interval",
        ));
    }
    if spec.barrel_mile_basis.unit() != Unit::BarrelMile
        || !matches!(
            spec.barrel_mile_basis.definition(),
            BasisDefinition::VolumeDistance(_)
        )
    {
        return Err(LineageError::Invalid(
            "lineage requires a complete barrel-mile basis",
        ));
    }
    nonzero(spec.barrel_mile_basis.source().digest())?;
    if !spec.ppi.base.is_positive() || !spec.ppi.end.is_positive() {
        return Err(LineageError::Invalid(
            "lineage PPI endpoints must be positive",
        ));
    }
    for source in spec.sources.values() {
        nonzero(source.pin.rights_source())?;
        text(&source.uri)?;
        text(&source.locator)?;
        source.admission.fingerprint()?;
    }
    let mut cids = BTreeSet::new();
    let mut facts = 0_usize;
    for row in &spec.rows {
        let cid = row.cid.as_bytes();
        if cid.len() != 7
            || cid[0] != b'C'
            || !cid[1..].iter().all(u8::is_ascii_digit)
            || !cids.insert(&row.cid)
        {
            return Err(LineageError::Invalid(
                "lineage requires a unique canonical complete CID roster",
            ));
        }
        if let PlannedDisposition::Eligible { operands, .. } = &row.disposition {
            // Missing operands are a reportable incompleteness, not a roster deletion.
            for operand in operands.values() {
                validate_requirement(&operand.initial)?;
                facts += 1;
                if operand.transforms.len() > MAX_OPERAND_TRANSFORMS {
                    return Err(LineageError::Invalid("lineage transform bound"));
                }
                for transform in &operand.transforms {
                    if let Transform::Consolidate { fact, .. } = transform {
                        validate_requirement(fact)?;
                        facts += 1;
                    }
                }
            }
        }
    }
    if facts > MAX_LINEAGE_FACTS {
        return Err(LineageError::Invalid("lineage required-fact bound"));
    }
    Ok(())
}
fn validate_requirement(value: &FactRequirement) -> Result<(), LineageError> {
    nonzero(value.selection_digest)?;
    if value.lexical_scale > 38
        || value.source_scale > 38
        || value.reporting_scale.is_some_and(|scale| scale > 38)
    {
        return Err(LineageError::Invalid("lineage source encoding scale"));
    }
    match &value.key.cell.locator {
        FilingLocator::PageLine { page, line, column } => {
            text(page)?;
            text(line)?;
            if let Some(column) = column {
                text(column)?;
            }
        }
        FilingLocator::Xbrl {
            element,
            context,
            dimensions,
        }
        | FilingLocator::XbrlText {
            element,
            context,
            dimensions,
            ..
        } => {
            text(&element.namespace)?;
            text(&element.local_name)?;
            text(context)?;
            if dimensions.len() > 256 {
                return Err(LineageError::Invalid("lineage XBRL dimension bound"));
            }
            for (axis, value) in dimensions {
                text(&axis.namespace)?;
                text(&axis.local_name)?;
                match value {
                    FilingDimensionValue::Explicit(name) => {
                        text(&name.namespace)?;
                        text(&name.local_name)?;
                    }
                    FilingDimensionValue::Typed(value) => text(value)?,
                }
            }
            if let FilingLocator::XbrlText { language, .. } = &value.key.cell.locator {
                text(language)?;
            }
        }
    }
    Ok(())
}
pub(super) fn interval(out: &mut Encoder, value: TimeInterval) {
    out.i64(value.start().unix_seconds());
    out.i64(value.end().unix_seconds());
}
pub(super) fn availability(out: &mut Encoder, value: AvailabilityTime) {
    match value {
        AvailabilityTime::Unknown => out.byte(0),
        AvailabilityTime::Supported(value) => {
            out.byte(1);
            out.i64(value.earliest().unix_seconds());
            out.i64(value.latest().unix_seconds());
        }
    }
}
pub(super) fn authority(out: &mut Encoder, value: &SourceAuthority) -> Result<(), LineageError> {
    match value.pin {
        SourcePin::Raw(value) => {
            out.byte(0);
            out.bytes(value.as_bytes());
        }
        SourcePin::Artifact(value) => {
            out.byte(1);
            out.digest(value);
        }
    }
    out.text(&value.uri);
    out.text(&value.locator);
    out.digest(value.admission.fingerprint()?);
    Ok(())
}
fn basis(out: &mut Encoder, value: &BasisRow) {
    out.text(value.id().as_str());
    out.text(value.unit().symbol());
    if let BasisDefinition::VolumeDistance(value) = value.definition() {
        out.byte(match value {
            LiqBasis::Gsv60F => 0,
            LiqBasis::Nsv60F => 1,
            LiqBasis::Gsv15C => 2,
            LiqBasis::Nsv15C => 3,
            LiqBasis::Observed => 4,
        });
    }
    out.text(value.source().reference());
    out.digest(value.source().digest());
}
fn qname(out: &mut Encoder, value: &FilingQName) {
    out.text(&value.namespace);
    out.text(&value.local_name);
}
fn key(out: &mut Encoder, value: &FilingKey) {
    match &value.cell.respondent {
        FilingRespondent::Cid(value) => {
            out.byte(0);
            out.text(value.as_str());
        }
        FilingRespondent::Opid(value) => {
            out.byte(1);
            out.u64(u64::from(*value));
        }
    }
    match &value.cell.form {
        FilingForm::Form2 => out.byte(0),
        FilingForm::Form2A => out.byte(1),
        FilingForm::Form3Q => out.byte(2),
        FilingForm::Form6 => out.byte(3),
        FilingForm::Form6Q => out.byte(4),
        FilingForm::Cer(value) => {
            out.byte(5);
            out.text(value.as_str());
        }
        FilingForm::Other(value) => {
            out.byte(6);
            out.text(value.as_str());
        }
    }
    match value.cell.period {
        FilingPeriod::Instant(value) => {
            out.byte(0);
            out.i64(value.unix_seconds());
        }
        FilingPeriod::Duration(value) => {
            out.byte(1);
            interval(out, value);
        }
    }
    match &value.cell.locator {
        FilingLocator::PageLine { page, line, column } => {
            out.byte(0);
            out.text(page);
            out.text(line);
            match column {
                None => out.byte(0),
                Some(value) => {
                    out.byte(1);
                    out.text(value);
                }
            }
        }
        FilingLocator::Xbrl {
            element,
            context,
            dimensions,
        }
        | FilingLocator::XbrlText {
            element,
            context,
            dimensions,
            ..
        } => {
            if let FilingLocator::XbrlText { language, .. } = &value.cell.locator {
                out.byte(2);
                out.text(language);
            } else {
                out.byte(1);
            }
            qname(out, element);
            out.text(context);
            out.u64(dimensions.len() as u64);
            for (axis, value) in dimensions {
                qname(out, axis);
                match value {
                    FilingDimensionValue::Explicit(value) => {
                        out.byte(0);
                        qname(out, value);
                    }
                    FilingDimensionValue::Typed(value) => {
                        out.byte(1);
                        out.text(value);
                    }
                }
            }
        }
    }
    match value.vintage {
        FilingVintage::OriginallyFiled => out.byte(0),
        FilingVintage::Amended(value) => {
            out.byte(1);
            out.u64(u64::from(value));
        }
        FilingVintage::Resubmitted(value) => {
            out.byte(2);
            out.u64(u64::from(value));
        }
    }
}
fn requirement(out: &mut Encoder, value: &FactRequirement) {
    out.text(value.fact_id.as_str());
    out.digest(value.selection_digest);
    key(out, &value.key);
    out.text(value.filing_id.as_str());
    availability(out, value.publication_time);
    out.text(value.source.as_str());
    out.text(value.extraction.parser.as_str());
    out.text(value.extraction.parser_version.as_str());
    match value.policy {
        FilingVintagePolicy::AsOriginallyFiled => out.byte(0),
        FilingVintagePolicy::LatestAsKnownAt(value) => {
            out.byte(1);
            out.i64(value.unix_seconds());
        }
        FilingVintagePolicy::AsUsedBy(value) => {
            out.byte(2);
            out.digest(value.digest());
        }
    }
    out.text(value.reporting_scope.as_str());
    out.byte(value.lexical_scale);
    out.byte(value.source_scale);
    match value.reporting_scale {
        None => out.byte(0),
        Some(value) => {
            out.byte(1);
            out.byte(value);
        }
    }
}
pub(super) fn plan_digest(spec: &LineagePlanSpec) -> Result<Digest, LineageError> {
    let mut out = Encoder::new(b"fpline.ratebase.lineage-plan/1\0");
    out.bytes(&spec.scope.world.to_canonical_bytes());
    out.text(spec.scope.context.as_str());
    out.text(spec.scope.principal.as_str());
    out.digest(spec.scope.observation_policy);
    out.text(spec.cut.anchor().as_str());
    out.u64(spec.cut.sequence());
    out.i64(spec.cut.at().unix_seconds());
    out.text(spec.manifest.as_str());
    interval(&mut out, spec.base_period);
    interval(&mut out, spec.end_period);
    basis(&mut out, &spec.barrel_mile_basis);
    out.text(spec.basis_source.as_str());
    out.text(spec.ppi.series.as_str());
    out.rational(spec.ppi.base);
    out.rational(spec.ppi.end);
    out.text(spec.ppi.authority.as_str());
    out.byte(match spec.quantiles {
        QuantileConvention::Type7 => 0,
        QuantileConvention::Type6 => 1,
    });
    out.text(spec.quantile_source.as_str());
    let mut rows: Vec<_> = spec.rows.iter().collect();
    rows.sort_by(|a, b| a.cid.cmp(&b.cid));
    out.u64(rows.len() as u64);
    for row in rows {
        out.text(&row.cid);
        match &row.disposition {
            PlannedDisposition::Excluded { authority, reason } => {
                out.byte(0);
                out.text(authority.as_str());
                out.text(reason.as_str());
            }
            PlannedDisposition::Eligible {
                authority,
                operands,
            } => {
                out.byte(1);
                out.text(authority.as_str());
                out.u64(operands.len() as u64);
                for (field, operand) in operands {
                    out.byte(field.tag());
                    requirement(&mut out, &operand.initial);
                    out.u64(operand.transforms.len() as u64);
                    for transform in &operand.transforms {
                        match transform {
                            Transform::Scale { factor, .. } => {
                                out.byte(0);
                                out.rational(*factor);
                            }
                            Transform::Correction { delta, .. } => {
                                out.byte(1);
                                out.rational(*delta);
                            }
                            Transform::FinalRoeAdjustment { delta, .. } => {
                                out.byte(2);
                                out.rational(*delta);
                            }
                            Transform::Consolidate { fact, .. } => {
                                out.byte(3);
                                requirement(&mut out, fact);
                            }
                        }
                        out.text(transform.authority().as_str());
                    }
                }
            }
        }
    }
    out.u64(spec.sources.len() as u64);
    for (id, value) in &spec.sources {
        out.text(id.as_str());
        authority(&mut out, value)?;
    }
    Ok(out.finish())
}
pub(super) fn issue(out: &mut Encoder, value: &LineageIssue) {
    match value {
        LineageIssue::IdentityResolutionRequired => out.byte(0),
        LineageIssue::MissingAuthority(id) => {
            out.byte(1);
            out.text(id.as_str());
        }
        LineageIssue::VintageUnspecified(id) => {
            out.byte(2);
            out.text(id.as_str());
        }
        LineageIssue::AvailabilityLookahead(id) => {
            out.byte(3);
            out.text(id.as_str());
        }
        LineageIssue::AuthorityPinMismatch(id) => {
            out.byte(4);
            out.text(id.as_str());
        }
        LineageIssue::MissingFact(id) => {
            out.byte(5);
            out.text(id.as_str());
        }
        LineageIssue::FactIdentityMismatch(id) => {
            out.byte(6);
            out.text(id.as_str());
        }
        LineageIssue::SelectionMismatch(id) => {
            out.byte(7);
            out.text(id.as_str());
        }
        LineageIssue::ScopeMismatch(id) => {
            out.byte(8);
            out.text(id.as_str());
        }
        LineageIssue::CutMismatch(id) => {
            out.byte(9);
            out.text(id.as_str());
        }
        LineageIssue::HistoricalSelection(id) => {
            out.byte(22);
            out.text(id.as_str());
        }
        LineageIssue::WrongPeriod(id) => {
            out.byte(10);
            out.text(id.as_str());
        }
        LineageIssue::WrongRespondent(id) => {
            out.byte(11);
            out.text(id.as_str());
        }
        LineageIssue::WrongSourceForm(id) => {
            out.byte(12);
            out.text(id.as_str());
        }
        LineageIssue::ValueUnavailable(id) => {
            out.byte(13);
            out.text(id.as_str());
        }
        LineageIssue::UnknownAccuracy(id) => {
            out.byte(14);
            out.text(id.as_str());
        }
        LineageIssue::UnitMismatch(id) => {
            out.byte(15);
            out.text(id.as_str());
        }
        LineageIssue::ScaleMismatch(id) => {
            out.byte(16);
            out.text(id.as_str());
        }
        LineageIssue::DuplicateFact(id) => {
            out.byte(17);
            out.text(id.as_str());
        }
        LineageIssue::MissingOperand(field) => {
            out.byte(18);
            out.byte(field.tag());
        }
        LineageIssue::UnsupportedTransform(field) => {
            out.byte(19);
            out.byte(field.tag());
        }
        LineageIssue::ArithmeticRange(field) => {
            out.byte(20);
            out.byte(field.tag());
        }
        LineageIssue::Kahn(error) => {
            out.byte(21);
            out.byte(match error {
                KahnError::EmptyCohort => 0,
                KahnError::TooManyRows => 1,
                KahnError::InvalidCid => 2,
                KahnError::DuplicateCid => 3,
                KahnError::NonPositiveBaseCost => 4,
                KahnError::NegativeEndCost => 5,
                KahnError::NonPositiveBarrelMiles => 6,
                KahnError::NonPositivePpi => 7,
                KahnError::UnsupportedQuantile => 8,
                KahnError::ArithmeticOverflow => 9,
                KahnError::NonFiniteResult => 10,
                KahnError::EmptyTrim => 11,
                KahnError::InvalidAnnualization => 12,
            });
        }
    }
}
pub(super) fn issues(out: &mut Encoder, values: &[LineageIssue]) {
    out.u64(values.len() as u64);
    for value in values {
        issue(out, value);
    }
}
