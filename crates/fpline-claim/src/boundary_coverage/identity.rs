//! Canonical calculation identity, including missing slots and actual selections.
use super::*;
use crate::filing_quarters::{
    FilingQuantityCoordinate, FilingQuarterContract, FilingQuarterInputs,
};
use crate::legal::put_basis_row;
use crate::record::{Canonical, put_availability, put_interval};
use crate::{FilingRespondent, FilingVintage};
use fpline_units::{constants, hash};

pub(super) fn bytes(input: &BoundaryCoverageRequest) -> Result<Vec<u8>, BoundaryError> {
    let mut out = Canonical::new(b"fpline.boundary-coverage/2\0");
    // Bind the implementation as well as the arithmetic inputs. This is a
    // content identity, not a candidate-commit or ledger-admission receipt.
    for source in [
        include_bytes!("../boundary_coverage.rs").as_slice(),
        include_bytes!("calculate.rs").as_slice(),
        include_bytes!("identity.rs").as_slice(),
        include_bytes!("../filing_quarters.rs").as_slice(),
    ] {
        out.digest(hash(source));
    }
    out.text("CONST-BTU-IT-J");
    out.rational(constants::dth_it_gigajoules());
    out.text(input.system.as_str());
    out.text(input.cid.as_str());
    out.text(input.commodity.as_str());
    family(&mut out, input.family);
    match &input.filing_system {
        BoundarySystemScope::LegacyPageLines => out.tag(0),
        BoundarySystemScope::Xbrl {
            system_axis,
            system_member,
        } => {
            out.tag(1);
            name(&mut out, system_axis);
            dimension(&mut out, system_member);
        }
    }
    out.i64(i64::from(input.last_complete_year));
    decision(&mut out, &input.decision);
    cut(&mut out, &input.cut);
    policy(&mut out, &input.policy);
    out.i64(i64::from(input.reporting_utc_offset_seconds));
    put_basis_row(&mut out, &input.energy_basis);
    out.raw(input.mapping_source.as_bytes());
    out.digest(input.admission.fingerprint()?);
    key(&mut out, &input.series_key);
    series(&mut out, &input.series)?;
    out.count(input.annual_receipts.len());
    for (year, source) in &input.annual_receipts {
        out.i64(i64::from(*year));
        filing_source(&mut out, source)?;
    }
    out.count(input.quarterly_receipts.len());
    for ((year, quarter), request) in &input.quarterly_receipts {
        out.i64(i64::from(*year));
        out.tag(*quarter);
        out.tag(request.quarter);
        contract(&mut out, &request.contract)?;
        match &request.inputs {
            FilingQuarterInputs::Direct(source) => {
                out.tag(0);
                filing_source(&mut out, source)?;
            }
            FilingQuarterInputs::YtdDifference { current, previous } => {
                out.tag(1);
                filing_source(&mut out, current)?;
                filing_source(&mut out, previous)?;
            }
            FilingQuarterInputs::AnnualMinusYtd { annual, through_q3 } => {
                out.tag(2);
                filing_source(&mut out, annual)?;
                filing_source(&mut out, through_q3)?;
            }
        }
    }
    out.boolean(input.adverse_heat.is_some());
    if let Some(bound) = &input.adverse_heat {
        key(&mut out, &bound.series_key);
        out.digest(bound.series_selection_digest);
        heat_basis(&mut out, &bound.heat_basis);
        out.i64(i64::from(bound.reporting_utc_offset_seconds));
        put_interval(&mut out, bound.period);
        out.rational(bound.adverse_fraction);
        out.raw(bound.source.as_bytes());
        out.text(&bound.locator);
        out.digest(bound.admission.fingerprint()?);
    }
    out.tag(match input.meter_independence {
        BoundaryMeterIndependence::SameMeter => 0,
        BoundaryMeterIndependence::Independent => 1,
        BoundaryMeterIndependence::Unknown => 2,
    });
    Ok(out.finish()?)
}

fn decision(out: &mut Canonical, scope: &FilingDecisionScope) {
    out.text(&scope.world.to_string());
    out.text(scope.context.as_str());
    out.text(scope.principal.as_str());
    out.digest(scope.observation_policy);
}
fn cut(out: &mut Canonical, cut: &QueryCut) {
    out.text(cut.anchor().as_str());
    out.u64(cut.sequence());
    out.i64(cut.at().unix_seconds());
}
fn policy(out: &mut Canonical, policy: &FilingVintagePolicy) {
    match policy {
        FilingVintagePolicy::AsOriginallyFiled => out.tag(0),
        FilingVintagePolicy::LatestAsKnownAt(at) => {
            out.tag(1);
            out.i64(at.unix_seconds());
        }
        FilingVintagePolicy::AsUsedBy(id) => {
            out.tag(2);
            out.digest(id.digest());
        }
    }
}
fn family(out: &mut Canonical, family: FilingQuarterFamily) {
    out.tag(match family {
        FilingQuarterFamily::GasForm2 => 0,
        FilingQuarterFamily::GasForm2A => 1,
        FilingQuarterFamily::OilForm6 => 2,
    });
}
fn key(out: &mut Canonical, key: &BoundarySeriesKey) {
    out.text(&key.company);
    out.text(&key.pipeline);
    out.text(&key.point);
    out.text(&key.direction);
    out.text(&key.trade_type);
    out.optional_text(key.commodity.as_deref());
    out.optional_text(key.product.as_deref());
}
fn series(out: &mut Canonical, series: &BoundarySeries) -> Result<(), BoundaryError> {
    key(out, &series.key);
    out.tag(match series.kind {
        BoundarySeriesKind::ReportedGasEnergy => 0,
        BoundarySeriesKind::ScheduledGasEnergy => 1,
    });
    decision(out, &series.decision);
    cut(out, &series.cut);
    put_availability(out, series.publication);
    out.i64(series.retrieved_at.unix_seconds());
    out.digest(series.admission.fingerprint()?);
    out.digest(series.selection_digest);
    out.u64(series.material_sequence);
    put_availability(out, series.material_availability);
    out.count(series.material_witnesses.len());
    for witness in &series.material_witnesses {
        out.digest(*witness);
    }
    out.count(series.sources.len());
    for source in &series.sources {
        out.raw(source.as_bytes());
    }
    out.i64(i64::from(series.reporting_utc_offset_seconds));
    heat_basis(out, &series.heat_basis);
    // run() sorts exact duplicate-preserving rows before this encoder. Missing
    // dates remain absent, and their mandatory slots are bound by the panel.
    out.count(series.days.len());
    for day in &series.days {
        out.i64(day.date.unix_days());
        out.boolean(day.energy_gj.is_some());
        if let Some(value) = day.energy_gj {
            out.rational(value);
        }
        out.raw(day.source.as_bytes());
        out.text(&day.locator);
    }
    Ok(())
}
fn heat_basis(out: &mut Canonical, basis: &BoundaryHeatBasis) {
    match basis {
        BoundaryHeatBasis::Fixed {
            gigajoules_per_thousand_cubic_metres,
            source,
        } => {
            out.tag(0);
            out.rational(*gigajoules_per_thousand_cubic_metres);
            out.raw(source.as_bytes());
        }
        BoundaryHeatBasis::Daily { source } => {
            out.tag(1);
            out.raw(source.as_bytes());
        }
    }
}
fn filing_source(out: &mut Canonical, source: &FilingQuarterSource) -> Result<(), BoundaryError> {
    // Reuse the existing cell owner's wire identity instead of introducing a
    // second representation for periods, legacy coordinates and XBRL contexts.
    out.digest(source.binding.cell.digest()?);
    out.text(source.binding.extraction.parser.as_str());
    out.text(source.binding.extraction.parser_version.as_str());
    out.count(source.binding.source_sha256s.len());
    for source in &source.binding.source_sha256s {
        out.raw(source.as_bytes());
    }
    out.optional_text(source.binding.expected_fact.as_ref().map(|id| id.as_str()));
    out.optional_digest(
        source
            .selected
            .as_ref()
            .map(FilingSelection::selection_digest),
    );
    Ok(())
}
fn contract(out: &mut Canonical, contract: &FilingQuarterContract) -> Result<(), BoundaryError> {
    out.raw(contract.mapping_source.as_bytes());
    out.digest(contract.admission.fingerprint()?);
    decision(out, &contract.scope);
    cut(out, &contract.cut);
    policy(out, &contract.policy);
    match &contract.respondent {
        FilingRespondent::Cid(cid) => {
            out.tag(0);
            out.text(cid.as_str());
        }
        FilingRespondent::Opid(opid) => {
            out.tag(1);
            out.u64(u64::from(*opid));
        }
    }
    out.i64(i64::from(contract.year));
    out.i64(i64::from(contract.reporting_utc_offset_seconds));
    family(out, contract.family);
    match contract.vintage {
        FilingVintage::OriginallyFiled => out.tag(0),
        FilingVintage::Amended(n) => {
            out.tag(1);
            out.u64(u64::from(n));
        }
        FilingVintage::Resubmitted(n) => {
            out.tag(2);
            out.u64(u64::from(n));
        }
    }
    match &contract.coordinate {
        FilingQuantityCoordinate::PageLine { page, line, column } => {
            out.tag(0);
            out.text(page);
            out.text(line);
            out.optional_text(column.as_deref());
        }
        FilingQuantityCoordinate::Xbrl {
            element,
            dimensions,
        } => {
            out.tag(1);
            name(out, element);
            out.count(dimensions.len());
            for (axis, value) in dimensions {
                name(out, axis);
                dimension(out, value);
            }
        }
    }
    put_basis_row(out, &contract.basis);
    Ok(())
}
fn name(out: &mut Canonical, name: &FilingQName) {
    out.text(&name.namespace);
    out.text(&name.local_name);
}
fn dimension(out: &mut Canonical, dimension: &FilingDimensionValue) {
    match dimension {
        FilingDimensionValue::Explicit(value) => {
            out.tag(0);
            name(out, value);
        }
        FilingDimensionValue::Typed(value) => {
            out.tag(1);
            out.text(value);
        }
    }
}
