//! Canonical, order-independent identity for the complete source declaration.
use super::*;
use fpline_claim::{
    FilingCell, FilingDimensionValue, FilingForm, FilingLocator, FilingPeriod,
    FilingQName, FilingRespondent, FilingVintage,
    filing_quarters::{FilingQuantityCoordinate, FilingQuarterBinding, FilingQuarterFamily, FilingQuarterRequest},
};
use fpline_core::hash::hash;
use fpline_envelope::json;
use fpline_regscreen::cross_schedule_fuel::{FuelCitation, FuelSystemScope, Page520Line};
use fpline_units::{BasisDefinition, BasisRow, BtuDef, Rational};

struct Encoder(Vec<u8>);
impl Encoder {
    fn tag(&mut self, value: u8) { self.0.push(value); }
    fn unsigned(&mut self, value: u64) { self.0.extend_from_slice(&value.to_le_bytes()); }
    fn integer(&mut self, value: i64) { self.0.extend_from_slice(&value.to_le_bytes()); }
    fn digest(&mut self, value: Digest) { self.0.extend_from_slice(value.as_bytes()); }
    fn bytes(&mut self, value: &[u8]) { self.unsigned(value.len() as u64); self.digest(hash(value)); }
    fn text(&mut self, value: &str) { self.bytes(value.as_bytes()); }
    fn source(&mut self, value: fpline_claim::SourceSha256) { self.0.extend_from_slice(value.as_bytes()); }
    fn ratio(&mut self, value: Rational) {
        self.0.extend_from_slice(&value.numerator().to_le_bytes());
        self.0.extend_from_slice(&value.denominator().to_le_bytes());
    }
    fn scope(&mut self, value: &FilingDecisionScope) {
        self.bytes(&value.world.to_canonical_bytes()); self.text(value.context.as_str());
        self.text(value.principal.as_str()); self.digest(value.observation_policy);
    }
    fn cut(&mut self, value: &QueryCut) {
        self.text(value.anchor().as_str()); self.unsigned(value.sequence()); self.integer(value.at().unix_seconds());
    }
    fn policy(&mut self, value: &FilingVintagePolicy) {
        match value {
            FilingVintagePolicy::AsOriginallyFiled => self.tag(0),
            FilingVintagePolicy::LatestAsKnownAt(at) => { self.tag(1); self.integer(at.unix_seconds()); },
            FilingVintagePolicy::AsUsedBy(order) => { self.tag(2); self.digest(order.digest()); },
        }
    }
    fn respondent(&mut self, value: &FilingRespondent) {
        match value {
            FilingRespondent::Cid(cid) => { self.tag(0); self.text(cid.as_str()); },
            FilingRespondent::Opid(opid) => { self.tag(1); self.unsigned(u64::from(*opid)); },
        }
    }
    fn vintage(&mut self, value: &FilingVintage) {
        match value {
            FilingVintage::OriginallyFiled => self.tag(0),
            FilingVintage::Amended(revision) => { self.tag(1); self.unsigned(u64::from(*revision)); },
            FilingVintage::Resubmitted(revision) => { self.tag(2); self.unsigned(u64::from(*revision)); },
        }
    }
    fn family(&mut self, value: FilingQuarterFamily) {
        self.tag(match value { FilingQuarterFamily::GasForm2 => 0, FilingQuarterFamily::GasForm2A => 1, FilingQuarterFamily::OilForm6 => 2 });
    }
    fn qname(&mut self, value: &FilingQName) { self.text(&value.namespace); self.text(&value.local_name); }
    fn dimension(&mut self, value: &FilingDimensionValue) {
        match value {
            FilingDimensionValue::Explicit(name) => { self.tag(0); self.qname(name); },
            FilingDimensionValue::Typed(value) => { self.tag(1); self.text(value); },
        }
    }
    fn dimensions(&mut self, values: &BTreeMap<FilingQName, FilingDimensionValue>) {
        self.unsigned(values.len() as u64);
        for (axis, member) in values { self.qname(axis); self.dimension(member); }
    }
    fn page_line(&mut self, page: &str, line: &str, column: Option<&str>) {
        self.text(page); self.text(line);
        match column { None => self.tag(0), Some(value) => { self.tag(1); self.text(value); } }
    }
    fn coordinate(&mut self, value: &FilingQuantityCoordinate) {
        match value {
            FilingQuantityCoordinate::PageLine { page, line, column } => {
                self.tag(0); self.page_line(page, line, column.as_deref());
            },
            FilingQuantityCoordinate::Xbrl { element, dimensions } => {
                self.tag(1); self.qname(element); self.dimensions(dimensions);
            },
        }
    }
    fn cell(&mut self, value: &FilingCell) {
        self.respondent(&value.respondent);
        match &value.form {
            FilingForm::Form2 => self.tag(0), FilingForm::Form2A => self.tag(1),
            FilingForm::Form3Q => self.tag(2), FilingForm::Form6 => self.tag(3), FilingForm::Form6Q => self.tag(4),
            FilingForm::Cer(id) => { self.tag(5); self.text(id.as_str()); },
            FilingForm::Other(id) => { self.tag(6); self.text(id.as_str()); },
        }
        match value.period {
            FilingPeriod::Instant(at) => { self.tag(0); self.integer(at.unix_seconds()); },
            FilingPeriod::Duration(period) => {
                self.tag(1); self.integer(period.start().unix_seconds()); self.integer(period.end().unix_seconds());
            },
        }
        match &value.locator {
            FilingLocator::PageLine { page, line, column } => { self.tag(0); self.page_line(page, line, column.as_deref()); },
            FilingLocator::Xbrl { element, context, dimensions } => {
                self.tag(1); self.qname(element); self.text(context); self.dimensions(dimensions);
            },
            FilingLocator::XbrlText { element, context, dimensions, language } => {
                self.tag(2); self.qname(element); self.text(context); self.dimensions(dimensions); self.text(language);
            },
        }
    }
    fn binding(&mut self, value: &FilingQuarterBinding) {
        self.cell(&value.cell); self.text(value.extraction.parser.as_str()); self.text(value.extraction.parser_version.as_str());
        self.unsigned(value.source_sha256s.len() as u64);
        for source in &value.source_sha256s { self.source(*source); }
        match &value.expected_fact { None => self.tag(0), Some(value) => { self.tag(1); self.text(value.as_str()); } }
    }
    fn basis(&mut self, value: &BasisRow) -> Result<(), FuelInputError> {
        self.text(value.id().as_str()); self.text(value.unit().symbol());
        match value.definition() {
            BasisDefinition::Energy { btu, joules_per_btu } => {
                self.tag(0);
                match btu {
                    BtuDef::It => self.tag(0), BtuDef::F59 => self.tag(1),
                    BtuDef::F60 => self.tag(2), BtuDef::Thermochemical => self.tag(3),
                }
                self.ratio(*joules_per_btu);
            },
            _ => return Err(FuelInputError::Invalid("cross-schedule declaration requires an exact Dth energy basis")),
        }
        self.text(value.source().reference()); self.digest(value.source().digest());
        Ok(())
    }
    fn citation(&mut self, value: &FuelCitation) { self.source(value.source); self.text(&value.locator); }
    fn quarter(&mut self, value: &FilingQuarterRequest) -> Result<(), FuelInputError> {
        let contract = &value.contract;
        self.source(contract.mapping_source); self.digest(contract.admission.fingerprint()?);
        self.scope(&contract.scope); self.cut(&contract.cut); self.policy(&contract.policy);
        self.respondent(&contract.respondent); self.integer(i64::from(contract.year));
        self.integer(i64::from(contract.reporting_utc_offset_seconds)); self.family(contract.family);
        self.vintage(&contract.vintage); self.coordinate(&contract.coordinate); self.basis(&contract.basis)?;
        self.tag(value.quarter);
        match &value.inputs {
            FilingQuarterInputs::Direct(source) => { self.tag(0); self.binding(&source.binding); },
            FilingQuarterInputs::YtdDifference { current, previous } => {
                self.tag(1); self.binding(&current.binding); self.binding(&previous.binding);
            },
            FilingQuarterInputs::AnnualMinusYtd { annual, through_q3 } => {
                self.tag(2); self.binding(&annual.binding); self.binding(&through_q3.binding);
            },
        }
        Ok(())
    }
}

pub(super) fn fingerprint(input: &CrossScheduleInput) -> Result<Digest, FuelInputError> {
    // Preserve the exact /1 and /2 preimages when there are no documentary
    // explanations. Only a nonempty explanation map selects the new domain.
    let mut out = Encoder(if !input.explanations.is_empty() { b"fpline.cross-schedule-declaration/3\0" }
        else if input.cer.is_empty() { b"fpline.cross-schedule-declaration/1\0" }
        else { b"fpline.cross-schedule-declaration/2\0" }.to_vec());
    let snapshot = &input.snapshot;
    out.text(snapshot.id.as_str()); out.source(snapshot.mapping_source); out.source(snapshot.tolerance_source);
    out.digest(snapshot.admission.fingerprint()?); out.scope(&snapshot.decision);
    out.cut(&snapshot.cut); out.policy(&snapshot.policy); out.integer(i64::from(snapshot.reporting_utc_offset_seconds));
    out.basis(&snapshot.energy_basis)?;
    let mut cases: Vec<_> = snapshot.cases.iter().collect(); cases.sort_by(|left, right| left.key.cmp(&right.key));
    out.unsigned(cases.len() as u64);
    for case in cases {
        out.text(case.key.cid.as_str()); out.integer(i64::from(case.key.year)); out.text(case.key.system.as_str());
        match &case.system {
            FuelSystemScope::LegacyPageLines => out.tag(0),
            FuelSystemScope::Xbrl { system_axis, system_member, station_axis } => {
                out.tag(1); out.qname(system_axis); out.dimension(system_member); out.qname(station_axis);
            },
        }
        out.family(case.family); out.vintage(&case.vintage); out.text(case.annual_filing_id.as_str()); out.source(case.annual_source);
        match &case.station_fuel {
            None => out.tag(0), Some(stations) => {
                out.tag(1); out.binding(&stations.page520_fuel.binding);
                let mut rows: Vec<_> = stations.stations.iter().collect(); rows.sort_by(|left, right| left.id.cmp(&right.id));
                out.unsigned(rows.len() as u64);
                for row in rows {
                    out.text(row.id.as_str());
                    match &row.role {
                        StationRowRole::Fuel => out.tag(0),
                        StationRowRole::DeclaredSubtotal(citation) => { out.tag(1); out.citation(citation); },
                        StationRowRole::NonFuel(citation) => { out.tag(2); out.citation(citation); },
                    }
                    out.binding(&row.source.binding);
                }
            },
        }
        let mut lines: Vec<_> = case.annual_quarters.iter().collect(); lines.sort_by(|left, right| left.id.cmp(&right.id));
        out.unsigned(lines.len() as u64);
        for line in lines {
            out.text(line.id.as_str());
            out.tag(match line.line { Page520Line::Receipts => 0, Page520Line::DeliveriesIncludingFuel => 1,
                Page520Line::Fuel => 2, Page520Line::Lauf => 3, Page520Line::FiledTotal => 4 });
            out.binding(&line.annual.binding);
            let mut quarters: Vec<_> = line.quarters.iter().collect(); quarters.sort_by_key(|quarter| quarter.quarter);
            for quarter in quarters { out.quarter(quarter)?; }
        }
        match &case.peak_day {
            None => out.tag(0), Some(peak) => {
                out.tag(1); out.binding(&peak.page520_deliveries_including_fuel.binding);
                out.binding(&peak.page518_reported_peak_day.binding);
            },
        }
    }
    out.bytes(&input.sender_taint.canonical_bytes());
    let mut evidence: Vec<_> = input.evidence.iter().collect();
    evidence.sort_by_key(|source| (source.raw.source_sha256, source.committed));
    let sources: Vec<_> = [&input.mapping, &input.tolerance].into_iter().chain(evidence).collect();
    out.unsigned(sources.len() as u64);
    for source in sources {
        let value = crate::harvest_store::encode_source_input(source)?;
        out.bytes(&json::encode(&value).map_err(|_| FuelInputError::Invalid("cross-schedule source identity encoding"))?);
    }
    if !input.cer.is_empty() {
        out.bytes(&json::encode(&super::codec::cer_declarations(&input.cer)?)
            .map_err(|_| FuelInputError::Invalid("cross-schedule CER declaration identity encoding"))?);
    }
    if !input.explanations.is_empty() {
        out.bytes(&json::encode(&super::codec::explanation_declarations(&input.explanations)?)
            .map_err(|_| FuelInputError::Invalid("cross-schedule documentary declaration identity encoding"))?);
    }
    Ok(hash(&out.0))
}
