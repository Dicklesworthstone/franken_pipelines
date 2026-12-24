use super::*;
use fpline_service::pct_inputs::{PctInput, PctSpec, PCT_RATE_FIELD};
use notice::Notice;
use tariff::Tariff;

#[derive(Clone)]
pub(super) struct Case {
    pub prior_ceiling: i128,
    pub prior_rate: i128,
    pub proposed: Option<i128>,
    pub recent: &'static str,
    pub published: &'static str,
}
impl Default for Case {
    fn default() -> Self {
        Self { prior_ceiling: 13_906, prior_rate: 3_200, proposed: Some(14_184),
            recent: "101.997600", published: "1.019976" }
    }
}

pub(super) struct Setup {
    pub rig: Rig,
    pub scope: FilingDecisionScope,
    pub input: CeilingInput,
    pub anchor: String,
    pub source_roots: Vec<Digest>,
    pub notice_source: SourceSha256,
    pub rate_source: SourceSha256,
}
impl Setup {
    pub fn compute(&self, input: &CeilingInput, anchor: &str) -> Result<Projected<ResolvedCeiling>, CeilingInputError> {
        self.rig.node.resolve_ceiling_input(&self.rig.credential, 501, &self.scope, input, anchor,
            &registry(), &self.rig.fixture.context())
    }
    pub fn selected(&self) -> ResolvedCeiling { visible(self.compute(&self.input, &self.anchor).unwrap()) }
    pub fn reopen(self) -> Self { Self { rig: self.rig.reopen(), ..self } }
}

// The movement question needs the *same* admitted tariff records on both
// sides. Add the preceding Form 6 only for this joint fixture.
pub(super) fn with_pct(case: Case) -> (Setup, PctInput) {
    let (setup, pct) = paired(case, Some(filing_support::Filing::new(2023, "100.00", "9")));
    (setup, pct.unwrap())
}

pub(super) fn paired(case: Case, earlier: Option<filing_support::Filing>) -> (Setup, Option<PctInput>) {
    with_proposal(case, earlier, false)
}

pub(super) fn with_proposal(case: Case, earlier: Option<filing_support::Filing>, filed_only: bool) -> (Setup, Option<PctInput>) {
    let notice = Notice::new(case.recent, case.published);
    let filing = filing_support::Filing::new(2024, "100.00", "9");
    let mut tariffs = vec![
        Tariff::basis("prior-basis", previous_span()),
        Tariff::basis("current-basis", current_span()),
        Tariff::rate("prior-ceiling", previous_span(), LegalKind::IndexCeiling, case.prior_ceiling),
        Tariff::rate("prior-rate", previous_span(), LegalKind::RateComponent, case.prior_rate),
    ];
    if let Some(proposed) = case.proposed {
        let mut price = Tariff::rate("proposed-rate", current_span(), LegalKind::TariffRecord, proposed);
        if filed_only { price.mark_filed_only(); }
        tariffs.push(price);
    }
    let mut bytes = vec![MAPPING, NOTICE_MAPPING, notice.raw.as_bytes(), notice.bls.as_bytes(), notice.witness.as_bytes()];
    for tariff in &tariffs { bytes.push(tariff.raw.as_bytes()); bytes.push(tariff.witness.as_bytes()); }
    let filing_source = bytes.len(); bytes.push(filing.raw.as_bytes()); bytes.push(filing.witness.as_bytes());
    if let Some(prior) = &earlier {
        bytes.extend([prior.raw.as_bytes(), prior.witness.as_bytes()]);
    }
    let mut rig = Rig::new(&bytes);
    if earlier.is_some() {
        for grant in &mut rig.fixture.current_rights { grant.fields.insert(id(PCT_RATE_FIELD)); }
        for permission in &mut rig.fixture.spec.permissions { permission.rights.fields.insert(id(PCT_RATE_FIELD)); }
        for usage in rig.fixture.usage.sources.values_mut() { usage.fields.insert(id(PCT_RATE_FIELD)); }
    }
    let validity = span(-86_400, date(2100, 1, 1).unix_seconds());
    for grant in &mut rig.fixture.current_rights {
        grant.validity = validity; grant.fields.extend([id(CEILING_SOURCE_FIELD), id(NOTICE_TEXT_FIELD)]);
    }
    for permission in &mut rig.fixture.spec.permissions {
        permission.rights.validity = validity;
        permission.rights.fields.extend([id(CEILING_SOURCE_FIELD), id(NOTICE_TEXT_FIELD)]);
    }
    for grant in &mut rig.fixture.entitlements { grant.validity = validity; }
    for usage in rig.fixture.usage.sources.values_mut() {
        usage.fields.extend([id(CEILING_SOURCE_FIELD), id(NOTICE_TEXT_FIELD)]);
    }
    rig.fixture.spec.epoch += 1; rig.fixture.refresh_disclosure(rig.fixture.disclosure.epoch() + 1);
    let inputs = rig.inputs(&bytes);
    let mut scope = rig.scope.clone(); scope.context = id("CELL-FIL");
    let first = 400;
    if let Some(prior) = &earlier {
        prior.admit(&mut rig, &scope, &inputs[filing_source + 2], &inputs[filing_source + 3], first - 10);
    }
    filing.admit(&mut rig, &scope, &inputs[filing_source], &inputs[filing_source + 1], first);
    let mut facts = Vec::new();
    for (index, tariff) in tariffs.iter().enumerate() {
        let source = &inputs[5 + 2 * index]; let witness = &inputs[6 + 2 * index];
        let fact = tariff.fact(source, witness, index as u64 + 1);
        rig.admit(&fact, vec![source], witness, &format!("ceiling-{}", tariff.name), first + 10 + index as i64 * 10);
        facts.push(fact);
    }
    let notice_fact = notice.fact(&inputs[2], &inputs[4]);
    let last = first + 10 + tariffs.len() as i64 * 10;
    let anchor = rig.admit(&notice_fact, vec![&inputs[2]], &inputs[4], "ceiling-notice", last).anchor;
    let cut = QueryCut::new(RuntimeId::parse(&anchor).unwrap(),
        rig.node.ledger().head(ContextId::CellFil).seq, at(last)).unwrap();
    let mut restrictions = inputs[0].admission().restrictions.clone();
    for index in 0..tariffs.len() {
        let source = &inputs[5 + 2 * index].admission().restrictions;
        restrictions.label = restrictions.label.join(&source.label).unwrap();
        restrictions.rights = restrictions.rights.join(&source.rights).unwrap();
    }
    let spec = CeilingSpec {
        id: id("synthetic-ceiling-movement"), scope: scope.clone(), cut: cut.clone(),
        policy: FilingVintagePolicy::LatestAsKnownAt(cut.at()),
        admission: FilingAdmission { sequence: cut.sequence(), ordinal: 0,
            available_to_decider: AvailabilityTime::at(cut.at()), witness: hash(MAPPING), restrictions },
        index_year: 2025, reporting_utc_offset_seconds: 0, evaluated_at: cut.at(),
        basis: tariffs[1].basis_binding(&facts[1]),
        seed: CeilingSeedSpec::Indexed {
            previous_basis: tariffs[0].basis_binding(&facts[0]),
            prior_ceiling: Box::new(tariffs[2].rate_binding(&facts[2])),
            prior_rate: tariffs[3].rate_binding(&facts[3]),
        },
        proposed_rate: case.proposed.map(|_| tariffs[4].rate_binding(&facts[4])),
        grandfathered_floor: None,
        notice: Some(notice.input(&scope, &cut, &notice_fact, &inputs[1], &inputs[2], &inputs[3])),
    };
    let input = CeilingInput::from_captured(spec, Label::public(), &inputs[0]).unwrap();
    let pct = earlier.map(|prior| {
        // PCT also reads the two filings, so its declaration must cover them and their witnesses.
        let mut admission = input.spec.admission.clone();
        for filed in &inputs[filing_source..] {
            admission.restrictions = admission.restrictions.join(&filed.admission().restrictions).unwrap();
        }
        let spec = PctSpec {
            id: input.spec.id.clone(), scope: scope.clone(), cut: cut.clone(),
            policy: FilingVintagePolicy::LatestAsKnownAt(cut.at()), admission,
            index_year: input.spec.index_year, reporting_utc_offset_seconds: 0,
            movement: input.spec.basis.movement.clone(),
            earlier_total: prior.slot_at(&rig, &scope, &anchor, last),
            later_total: filing.slot_at(&rig, &scope, &anchor, last),
            prior_rate: Some(tariffs[3].rate_binding(&facts[3])),
            proposed_rate: input.spec.proposed_rate.clone(),
        };
        PctInput::from_captured(spec, Label::public(), &inputs[0]).unwrap()
    });
    let source_roots = inputs.iter().map(|capture| capture.receipt().raw.as_ref().unwrap().cas_root).collect();
    rig.time(last + 10);
    (Setup { rig, scope, input, anchor, source_roots,
        notice_source: sha(notice.raw.as_bytes()), rate_source: sha(tariffs[3].raw.as_bytes()) }, pct)
}
