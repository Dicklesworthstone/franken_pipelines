use super::*;
use fpline_claim::{FilingDimensionValue, FilingForm, FilingLocator, FilingPeriod};
use fpline_units::hash;

struct Encoder(Vec<u8>);
impl Encoder {
    fn new(domain: &[u8]) -> Self { Self(domain.to_vec()) }
    fn tag(&mut self, n: u8) { self.0.push(n); }
    fn u64(&mut self, n: u64) { self.0.extend_from_slice(&n.to_le_bytes()); }
    fn i64(&mut self, n: i64) { self.0.extend_from_slice(&n.to_le_bytes()); }
    fn digest(&mut self, d: Digest) { self.0.extend_from_slice(d.as_bytes()); }
    fn bytes(&mut self, bytes: &[u8]) { self.u64(bytes.len() as u64); self.digest(hash(bytes)); }
    fn text(&mut self, s: &str) { self.bytes(s.as_bytes()); }
    fn ratio(&mut self, r: Rational) {
        self.0.extend_from_slice(&r.numerator().to_le_bytes());
        self.0.extend_from_slice(&r.denominator().to_le_bytes());
    }
    fn respondent(&mut self, r: &FilingRespondent) {
        match r { FilingRespondent::Cid(cid) => { self.tag(0); self.text(cid.as_str()); },
            FilingRespondent::Opid(opid) => { self.tag(1); self.u64(u64::from(*opid)); } }
    }
    fn term(&mut self, term: &ReturnTerm) {
        self.tag(match term {
            ReturnTerm::OperatingIncome => 0, ReturnTerm::IncomeTaxAllowance => 1,
            ReturnTerm::NetUtilityPlant => 2, ReturnTerm::AdIt => 3,
            ReturnTerm::WorkingCapital => 4, ReturnTerm::RegulatoryAssets => 5,
            ReturnTerm::RegulatoryLiabilities => 6, ReturnTerm::Cwip => 7,
            ReturnTerm::WorksheetAdjustment(_) => 8,
        });
        if let ReturnTerm::WorksheetAdjustment(id) = term { self.text(id.as_str()); }
    }
    fn expression(&mut self, terms: &BTreeMap<ReturnTerm, Rational>) {
        self.u64(terms.len() as u64);
        for (term, weight) in terms { self.term(term); self.ratio(*weight); }
    }
    fn binding(&mut self, b: &ReturnCellBinding) {
        self.text(b.id.as_str()); self.term(&b.term); self.tag(b.position as u8);
        self.text(b.part_201_account.as_str()); self.respondent(&b.cell.respondent);
        match &b.cell.form {
            FilingForm::Form2 => self.tag(0), FilingForm::Form2A => self.tag(1),
            FilingForm::Form3Q => self.tag(2), FilingForm::Form6 => self.tag(3),
            FilingForm::Form6Q => self.tag(4),
            FilingForm::Cer(id) => { self.tag(5); self.text(id.as_str()); },
            FilingForm::Other(id) => { self.tag(6); self.text(id.as_str()); },
        }
        match b.cell.period {
            FilingPeriod::Instant(at) => { self.tag(0); self.i64(at.unix_seconds()); },
            FilingPeriod::Duration(span) => {
                self.tag(1); self.i64(span.start().unix_seconds()); self.i64(span.end().unix_seconds());
            },
        }
        match &b.cell.locator {
            FilingLocator::PageLine { page, line, column } => {
                self.tag(0); self.text(page); self.text(line);
                match column { None => self.tag(0), Some(value) => { self.tag(1); self.text(value); } }
            },
            FilingLocator::Xbrl { element, context, dimensions }
            | FilingLocator::XbrlText { element, context, dimensions, .. } => {
                if let FilingLocator::XbrlText { language, .. } = &b.cell.locator {
                    self.tag(2); self.text(language);
                } else { self.tag(1); }
                self.text(&element.namespace); self.text(&element.local_name); self.text(context);
                self.u64(dimensions.len() as u64);
                for (axis, member) in dimensions {
                    self.text(&axis.namespace); self.text(&axis.local_name);
                    match member {
                        FilingDimensionValue::Explicit(name) => {
                            self.tag(0); self.text(&name.namespace); self.text(&name.local_name);
                        },
                        FilingDimensionValue::Typed(value) => { self.tag(1); self.text(value); },
                    }
                }
            },
        }
        self.text(b.extraction.parser.as_str()); self.text(b.extraction.parser_version.as_str());
        self.u64(b.source_sha256s.len() as u64);
        for source in &b.source_sha256s { self.0.extend_from_slice(source.as_bytes()); }
    }
}

pub(super) fn binding(b: &ReturnCellBinding) -> Digest {
    let mut e = Encoder::new(b"fpline.ror-cell-binding/1\0");
    e.binding(b); hash(&e.0)
}
pub(super) fn card(card: &ConstructionCard) -> Result<Digest, ReturnError> {
    let mut e = Encoder::new(b"fpline.ror-construction-card/1\0");
    e.tag(card.construction as u8); e.text(card.method.as_str()); e.tag(card.metric as u8);
    e.tag(card.base_timing as u8); e.tag(card.tax_regime as u8);
    for value in [&card.noi_definition, &card.capital_structure_basis, &card.debt_cost_basis] {
        e.text(value.as_str());
    }
    e.i64(card.effective.start().unix_seconds()); e.i64(card.effective.end().unix_seconds());
    e.expression(&card.rate_base); e.expression(&card.operating_income);
    match &card.worksheet_501g { None => e.tag(0), Some(value) => { e.tag(1); e.text(value.as_str()); } }
    e.0.extend_from_slice(card.source_sha256.as_bytes()); e.digest(card.admission.fingerprint()?);
    Ok(hash(&e.0))
}
pub(super) fn mapping(spec: &ReturnPopulationSpec) -> Result<Digest, ReturnError> {
    let mut e = Encoder::new(b"fpline.ror-population-mapping/1\0");
    e.text(spec.id.as_str()); e.digest(spec.recipe_digest);
    e.bytes(&spec.scope.world.to_canonical_bytes()); e.text(spec.scope.context.as_str());
    e.text(spec.scope.principal.as_str()); e.digest(spec.scope.observation_policy);
    e.text(spec.cut.anchor().as_str()); e.u64(spec.cut.sequence()); e.i64(spec.cut.at().unix_seconds());
    match &spec.vintage_policy {
        FilingVintagePolicy::AsOriginallyFiled => e.tag(0),
        FilingVintagePolicy::LatestAsKnownAt(at) => { e.tag(1); e.i64(at.unix_seconds()); },
        FilingVintagePolicy::AsUsedBy(order) => { e.tag(2); e.digest(order.digest()); },
    }
    e.i64(i64::from(spec.calendar_year)); e.i64(i64::from(spec.reporting_utc_offset_seconds));
    e.u64(spec.cards.len() as u64);
    for item in &spec.cards { e.digest(card(item)?); }
    e.u64(spec.members.len() as u64);
    for member in &spec.members {
        e.respondent(&member.respondent); e.u64(member.cells.len() as u64);
        for b in &member.cells {
            e.binding(b);
            match &b.concept_receipt {
                None => e.tag(0), Some(receipt) => {
                    e.tag(1); e.digest(receipt.concept_contract); e.digest(receipt.binding_digest);
                    e.0.extend_from_slice(receipt.independent_check_sha256.as_bytes());
                },
            }
        }
    }
    e.digest(spec.admission.fingerprint()?);
    Ok(hash(&e.0))
}
pub(super) fn calculation(mapping: &ReturnPopulationMapping, inputs: &[ReturnMemberInputs], sender: &Label) -> Digest {
    let mut e = Encoder::new(b"fpline.ror-population-calculation/1\0");
    e.digest(mapping.fingerprint()); e.bytes(&sender.canonical_bytes());
    e.u64(inputs.len() as u64);
    for member in inputs {
        e.respondent(&member.respondent); e.u64(member.selections.len() as u64);
        for (id, selection) in &member.selections { e.text(id.as_str()); e.digest(selection.selection_digest()); }
    }
    for source in [include_bytes!("../ror_interval.rs").as_slice(), include_bytes!("model.rs").as_slice(),
        include_bytes!("population.rs").as_slice(), include_bytes!("identity.rs").as_slice()] {
        e.digest(hash(source));
    }
    hash(&e.0)
}
