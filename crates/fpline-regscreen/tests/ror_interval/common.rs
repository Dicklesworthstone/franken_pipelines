#![allow(dead_code)]
//! Synthetic source-owner admissions exercising actual filing and disclosure
//! owners. No official concept map, independent BD-285 run or gate is claimed.
#[path = "../../../fpline-cos/tests/common/mod.rs"]
mod base;
pub use base::{cut, decision_scope, interval, parser, scope, source, time, world};
use fpline_claim::*;
use fpline_money::{Ccy, Money};
use fpline_regscreen::ror_interval::*;
use fpline_time::{AvailabilityTime, LegalTime, SupportedTime, TimeEvidence, TimeSource};
use fpline_units::{Digest, Rational, hash};
use std::collections::{BTreeMap, BTreeSet};

pub fn span() -> fpline_time::TimeInterval { fpline_cos::annual_period(2025, 0).unwrap() }
pub fn receipt_source() -> SourceSha256 { SourceSha256::parse_hex(&"e1".repeat(32)).unwrap() }
pub fn card_source() -> SourceSha256 { SourceSha256::parse_hex(&"e2".repeat(32)).unwrap() }
pub fn right(source: SourceSha256) -> SourceRights {
    SourceRights { source: Digest::from_bytes(*source.as_bytes()), terms: hash(b"synthetic ROR terms") }
}
pub fn restrictions(sources: &[SourceSha256], secret: bool) -> SourceRestrictions {
    SourceRestrictions {
        label: if secret { Label::new([Restriction::Restricted(scope("ROR-SECRET"))]).unwrap() } else { Label::public() },
        rights: RightsManifest::new(sources.iter().copied().map(right)).unwrap(),
    }
}
pub fn admission(sources: &[SourceSha256]) -> FilingAdmission {
    FilingAdmission { restrictions: restrictions(sources, false), ..base::admission(2, 0) }
}
pub struct Reader { pub viewer: ViewerContext, pub policy: DisclosurePolicy, pub usage: DisclosureUse }
impl Reader {
    pub fn context(&self) -> ViewContext<'_> { ViewContext { viewer: &self.viewer, policy: &self.policy, usage: &self.usage } }
}
pub fn reader(allow_sources: &[SourceSha256], secret: bool) -> Reader {
    reader_with_text(allow_sources, secret, false)
}
pub fn reader_with_text(allow_sources: &[SourceSha256], secret: bool, free_text: bool) -> Reader {
    let principal = scope("ror-reviewer");
    let purpose = scope("ror-review");
    let viewer = ViewerContext::from_resolved(world(), Recipient::Principal(principal.clone()), purpose.clone(), cut().at());
    let venue = DisclosureVenue::Internal(scope("ror-internal"));
    let validity = interval(0, 4_000_000_000);
    let rights: Vec<_> = allow_sources.iter().copied().map(right).collect();
    let grants = rights.iter().enumerate().map(|(i, right)| RightsGrant {
        id: scope(&format!("ror-right-{i}")), source: *right, world: world(),
        recipients: [viewer.recipient().clone()].into(), purposes: [purpose.clone()].into(),
        venues: [venue.clone()].into(), forms: if free_text {
            [DisclosureForm::TypedValue, DisclosureForm::FreeText].into()
        } else { [DisclosureForm::TypedValue].into() },
        fields: BTreeSet::new(), byte_objects: BTreeSet::new(), reconstruction_inputs: BTreeSet::new(),
        required_conditions: BTreeSet::new(), validity,
    }).collect();
    let mut labels = vec![Restriction::Internal];
    if secret { labels.push(Restriction::Restricted(scope("ROR-SECRET"))); }
    let policy = DisclosurePolicy::new(1, vec![(world(), Label::public())], vec![EntitlementGrant {
        id: scope("ror-internal-grant"), principal, world: world(), compartments: Label::new(labels).unwrap(),
        purposes: [purpose].into(), access: EntitlementAccess::Content, validity,
    }], grants).unwrap();
    Reader { viewer, policy, usage: DisclosureUse { venue, form: DisclosureForm::TypedValue,
        sources: rights.into_iter().map(|right| (right, SourceUse::default())).collect() } }
}
pub fn all_reader() -> Reader { reader_with_text(&[source(), receipt_source(), card_source()], true, true) }
pub fn visible<T, E>(p: Projected<Result<T, E>>) -> Result<T, E> {
    match p { Projected::Visible(value) => value, _ => panic!("expected admitted synthetic view") }
}

pub fn card(kind: Construction) -> ConstructionCard {
    let mut base = BTreeMap::from([(ReturnTerm::NetUtilityPlant, Rational::ONE),
        (ReturnTerm::AdIt, Rational::from_integer(-1))]);
    match kind {
        Construction::C2 => base.extend([(ReturnTerm::WorkingCapital, Rational::ONE),
            (ReturnTerm::RegulatoryAssets, Rational::ONE), (ReturnTerm::RegulatoryLiabilities, Rational::from_integer(-1))]),
        Construction::C3 => {
            // A deliberately synthetic documented worksheet: base = plant/2.
            // It is not an assertion about the official Form 501-G line map.
            base = BTreeMap::from([(ReturnTerm::NetUtilityPlant, Rational::new(1, 2).unwrap())]);
        },
        Construction::C4 => { base.insert(ReturnTerm::Cwip, Rational::ONE); },
        Construction::C5 => { base.remove(&ReturnTerm::AdIt); },
        _ => {},
    }
    ConstructionCard { construction: kind, method: scope(&format!("synthetic-{kind:?}")),
        metric: ReturnMetric::ReturnOnRateBase, base_timing: BaseTiming::Ending,
        tax_regime: if kind == Construction::C5 { TaxAllowanceRegime::PassThroughNoAllowance } else { TaxAllowanceRegime::Corporate },
        noi_definition: scope("synthetic-filed-operating-income"), capital_structure_basis: scope("total-capital"),
        debt_cost_basis: scope("not-subtracted-for-total-capital"), effective: span(), rate_base: base,
        operating_income: BTreeMap::from([(ReturnTerm::OperatingIncome, Rational::ONE)]),
        worksheet_501g: (kind == Construction::C3).then(|| scope("synthetic-worksheet-not-official")),
        source_sha256: card_source(), admission: admission(&[card_source()]) }
}

pub struct Case { pub mapping: ReturnPopulationMapping, pub inputs: Vec<ReturnMemberInputs>, pub reader: Reader }
impl Case {
    pub fn calculate(&self) -> Result<ReturnPopulationCalculation, ReturnError> {
        visible(screen(&self.mapping, &self.inputs, &Label::public(), &self.reader.context()).unwrap())
    }
    pub fn view(&self) -> ReturnPopulationView {
        visible(self.calculate().unwrap().project(&self.reader.context()).unwrap()).unwrap()
    }
    pub fn remap(&mut self, change: impl FnOnce(&mut ReturnPopulationSpec)) {
        let mut spec = self.mapping.spec().clone(); change(&mut spec);
        self.mapping = ReturnPopulationMapping::from_admitted(spec).unwrap();
    }
}
pub fn scenario(incomes: &[i128]) -> Case { scenario_with(incomes, |_, _, _, _, _| {}) }
pub fn scenario_with(incomes: &[i128],
    mut change: impl FnMut(usize, &ReturnTerm, CellPosition, &mut FilingFactSpec, &mut FilingAdmission)) -> Case {
    let reader = all_reader();
    let mut members = Vec::new(); let mut inputs = Vec::new();
    for (index, income) in incomes.iter().enumerate() {
        let respondent = FilingRespondent::Cid(scope(&format!("C{:06}", index + 1)));
        let FilingRespondent::Cid(cid) = &respondent else { unreachable!() };
        let instrument = scope(&format!("synthetic-ror-{cid}"));
        let published = time(base::PUBLICATION);
        let source_rights = restrictions(&[source()], false);
        let act = LegalFact::from_admitted_act(LegalFactSpec {
            kind: LegalKind::FilingAct, issuer: Issuer::Transporter(cid.clone()),
            instrument: LegalInstrument { identity: instrument.clone(), version: scope("v1"), locator: "synthetic Form2".into() },
            act: RecordedIssuerAct::from_admitted(IssuerAct { actor: scope("synthetic-filer"),
                role: scope("filing-officer"), world: world(), at: published,
                receipt: hash(instrument.as_str().as_bytes()), origin: IssuerActOrigin::Ingested,
            }, SupportedTime::at(published)).unwrap(),
            payload: LegalPayload::clause("synthetic Form2".into(), source()).unwrap(),
            time: LegalTime::new(SupportedTime::at(published), span(), AvailabilityTime::at(published),
                TimeEvidence::new(TimeSource::Filing, published, Some(0)).unwrap()),
            status: LegalStatus::Filed, retroactivity: Retroactivity::None, jurisdiction: Jurisdiction::Nga4,
            record_support: None, conditions: BTreeSet::new(), refund_conditions: BTreeSet::new(),
            provenance: RecordProvenance { sources: [source()].into(), ..RecordProvenance::default() },
            input_restrictions: [(RecordInputId::Source(source()), source_rights.clone())].into(),
            confidentiality: Label::public(), rights: source_rights.rights.clone(), existence: Existence::ContentOnly,
        }, &Label::public()).unwrap();
        let values = [(ReturnTerm::OperatingIncome, *income), (ReturnTerm::IncomeTaxAllowance, 0),
            (ReturnTerm::NetUtilityPlant, 20_000_000_000), (ReturnTerm::AdIt, 10_000_000_000),
            (ReturnTerm::WorkingCapital, 2_000_000_000), (ReturnTerm::RegulatoryAssets, 0),
            (ReturnTerm::RegulatoryLiabilities, 0), (ReturnTerm::Cwip, 5_000_000_000)];
        let mut bindings = Vec::new(); let mut versions = Vec::new(); let mut queries = Vec::new();
        for (term, amount) in values {
            let positions: &[CellPosition] = if matches!(term, ReturnTerm::OperatingIncome | ReturnTerm::IncomeTaxAllowance) {
                &[CellPosition::Annual]
            } else { &[CellPosition::Opening, CellPosition::Closing] };
            for position in positions {
                let id = scope(&format!("{term:?}-{position:?}"));
                let period = match position { CellPosition::Annual => FilingPeriod::Duration(span()),
                    CellPosition::Opening => FilingPeriod::Instant(span().start()),
                    CellPosition::Closing => FilingPeriod::Instant(span().end()) };
                let mut fact = FilingFactSpec {
                    key: FilingKey { cell: FilingCell { respondent: respondent.clone(), form: FilingForm::Form2,
                        period, locator: FilingLocator::PageLine { page: if *position == CellPosition::Annual { "114" } else { "110" }.into(),
                            line: format!("{term:?}"), column: Some("current-year".into()) } },
                        vintage: FilingVintage::OriginallyFiled },
                    world: world(), filing_id: instrument.clone(), value: FilingValue::money(Money::new(Ccy::Usd, amount)),
                    publication_time: AvailabilityTime::at(published), raw_token: amount.to_string(),
                    source_sha256: source(), extraction: parser(), confidentiality: Label::public(),
                    rights: source_rights.rights.clone(), existence: Existence::ContentOnly,
                };
                let mut admitted = FilingAdmission { restrictions: source_rights.clone(), ..base::admission(1, versions.len() as u32) };
                change(index, &term, *position, &mut fact, &mut admitted);
                queries.push((id.clone(), FilingQuery { cell: fact.key.cell.clone(), parser: fact.extraction.clone(),
                    policy: Some(FilingVintagePolicy::LatestAsKnownAt(cut().at())), cut: cut(),
                    mode: FilingReadMode::Operational, require_fact: None }));
                let mut binding = ReturnCellBinding { id, term: term.clone(), position: *position,
                    part_201_account: scope(&format!("synthetic-account-{term:?}")), cell: fact.key.cell.clone(),
                    extraction: fact.extraction.clone(), source_sha256s: [source()].into(), concept_receipt: None };
                binding.concept_receipt = Some(ConceptReceipt { concept_contract: hash(b"synthetic concept contract"),
                    binding_digest: binding.binding_digest(), independent_check_sha256: receipt_source() });
                bindings.push(binding);
                versions.push(AdmittedFilingFact {
                    fact: FilingFact::from_admitted_act(fact, &act, &source_rights, &Label::public()).unwrap(),
                    admission: admitted, public_proof: None });
            }
        }
        let history = FilingHistory::from_admitted(decision_scope(), versions, vec![], vec![]).unwrap();
        let selections = queries.into_iter().map(|(id, query)|
            (id, visible(history.project(&query, &reader.context()).unwrap()).unwrap())).collect();
        members.push(ReturnMemberSpec { respondent: respondent.clone(), cells: bindings });
        inputs.push(ReturnMemberInputs { respondent, selections });
    }
    let mapping = ReturnPopulationMapping::from_admitted(ReturnPopulationSpec {
        id: scope("synthetic-ror-population"), recipe_digest: hash(b"synthetic ROR recipe"), scope: decision_scope(),
        cut: cut(), vintage_policy: FilingVintagePolicy::LatestAsKnownAt(cut().at()),
        calendar_year: 2025, reporting_utc_offset_seconds: 0,
        cards: [Construction::C1, Construction::C2, Construction::C3].into_iter().map(card).collect(),
        members, admission: admission(&[source(), receipt_source()]),
    }).unwrap();
    Case { mapping, inputs, reader }
}
