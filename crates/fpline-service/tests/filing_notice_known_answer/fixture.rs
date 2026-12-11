//! Real source acquisition and legal admission with independent decimal inputs.
use super::*;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Fault { None, PublishedMismatch, MissingMonth, WrongAdjustment, WrongPrecision }

#[derive(Clone, Copy)]
pub(super) struct Case {
    pub name: &'static str,
    pub year: i32,
    pub fault: Fault,
}
impl Case {
    pub fn benchmark(name: &'static str) -> Self { Self { name, year: 2026, fault: Fault::None } }
}

struct Notice {
    case: Case,
    raw: String,
    bls: String,
    witness: String,
    decimal_places: u8,
}
impl Notice {
    fn new(case: Case, ordinal: usize) -> Self {
        assert!((2017..=2026).contains(&case.year));
        let (prior, recent, prior_monthly, recent_monthly, adjustment, published, decimal_places) = if case.year == 2026 {
            let (prior, recent, precision) = if case.fault == Fault::WrongPrecision {
                ("257.70", "262.80", 2)
            } else { ("257.7", "262.8", 1) };
            let (adjustment, published) = match case.fault {
                Fault::WrongAdjustment => ("PPI-FG + 0.55%", "1.025290"),
                Fault::PublishedMismatch => ("PPI-FG - 0.55%", "1.014291"),
                _ => ("PPI-FG - 0.55%", "1.014290"),
            };
            // Distinguish the complete raw monthly means from the explicitly
            // published one-decimal annual figures used in the calculation.
            (prior, recent, "257.74", "262.84", adjustment, published, precision)
        } else {
            ("100.000000", "101.997600", "100.000000", "101.997600", "PPI-FG + 0%", "1.019976", 6)
        };
        let raw = format!("Synthetic selected-notice regression {}, never official authority.\nDocket: RM-SYNTHETIC-{}\nSeries: WPUFD49207\nPrior annual: {prior}\nRecent annual: {recent}\nAdjustment: {adjustment}\nPublished multiplier: {published}\nRounding: nearest ties to even at six decimal places.\n", case.name, case.name);
        let months = ["January", "February", "March", "April", "May", "June",
            "July", "August", "September", "October", "November", "December"];
        let mut rows = Vec::new();
        for (year, value) in [(case.year - 2, prior_monthly), (case.year - 1, recent_monthly)] {
            for (index, month) in months.iter().enumerate() {
                if case.fault == Fault::MissingMonth && year == case.year - 1 && index == 11 { continue; }
                rows.push(object([
                    ("year", JsonValue::string(year.to_string())),
                    ("period", JsonValue::string(format!("M{:02}", index + 1))),
                    ("periodName", JsonValue::string(*month)), ("value", JsonValue::string(value)),
                    ("footnotes", JsonValue::Array(Vec::new())),
                ]));
            }
        }
        let body = object([
            ("status", JsonValue::string("REQUEST_SUCCEEDED")), ("message", JsonValue::Array(Vec::new())),
            ("Results", object([("series", JsonValue::Array(vec![object([
                ("seriesID", JsonValue::string("WPUFD49207")), ("data", JsonValue::Array(rows)),
            ])]))])),
        ]);
        let mut bls = String::from_utf8(json::encode(&body).unwrap()).unwrap();
        // Distinct retained releases can contain the same logical observations.
        bls.push_str(&" ".repeat(ordinal + 1));
        let witness = format!("Synthetic independent issuer witness for {} final ICA notice v1, raw SHA256 {}; explicitly published at fixture second -10. No official or qualification authority.", case.name, sha(raw.as_bytes()).to_hex());
        Self { case, raw, bls, witness, decimal_places }
    }
    fn term(&self, label: &str) -> NoticeTextSpan {
        let start = self.raw.find(label).unwrap() + label.len();
        let end = start + self.raw[start..].find('\n').unwrap();
        NoticeTextSpan { source: sha(self.raw.as_bytes()), start, end }
    }
    fn instrument(&self) -> ScopeId { id(&format!("synthetic-notice-{}", self.case.name)) }
    fn fact(&self, source: &CapturedBytes, witness: &CapturedBytes) -> LegalFact {
        let mut spec = legal_fixture::rate_spec(&[source], witness, 1, 1, year_span(self.case.year),
            LegalStatus::Final { judicial_review_pending: false });
        spec.kind = LegalKind::Notice; spec.issuer = Issuer::Ferc; spec.jurisdiction = Jurisdiction::Ica;
        spec.instrument = LegalInstrument { identity: self.instrument(), version: id("v1"),
            locator: format!("synthetic/notice/{}/whole-document", self.case.name) };
        spec.payload = LegalPayload::clause(format!("synthetic/notice/{}/published-clause", self.case.name),
            sha(self.raw.as_bytes())).unwrap();
        spec.conditions.clear(); spec.refund_conditions.clear(); spec.retroactivity = Retroactivity::None;
        LegalFact::from_admitted_act(spec, &Label::public()).unwrap()
    }
    fn input(&self, scope: &FilingDecisionScope, cut: &QueryCut, fact: &LegalFact,
        mapping: &CapturedBytes, source: &CapturedBytes, bls: &CapturedBytes, available: i64) -> NoticeInput {
        let captured = |source, vintage: &str| NoticeCaptureSpec { source, vintage: vintage.into(),
            publication: AvailabilityTime::at(at(-10)), available_to_decider: AvailabilityTime::at(at(available)) };
        let spec = NoticeSpec {
            id: id(self.case.name), scope: scope.clone(), cut: cut.clone(), instrument: self.instrument(),
            admission: FilingAdmission { sequence: cut.sequence(), ordinal: 0,
                available_to_decider: AvailabilityTime::at(cut.at()), witness: hash(mapping.bytes()),
                restrictions: mapping.admission().restrictions.clone() },
            index_year: self.case.year, effective: year_span(self.case.year), reporting_utc_offset_seconds: 0,
            versions: BTreeMap::from([(fact.id(), NoticeVersionSpec {
                notice_source: sha(self.raw.as_bytes()),
                clause: NoticeTextSpan { source: sha(self.raw.as_bytes()), start: 0, end: self.raw.len() },
                docket: self.term("Docket: "), series: self.term("Series: "), adjustment: self.term("Adjustment: "),
                annual_precision: NoticeAnnualPrecision::PublishedFigures { decimal_places: self.decimal_places,
                    prior: self.term("Prior annual: "), recent: self.term("Recent annual: ") },
                published_multiplier: self.term("Published multiplier: "),
                multiplier_rounding: NoticeRoundingSpec { id: "synthetic-half-even-six".into(),
                    mode: RoundingMode::HalfEven, authority: self.term("Rounding: ") },
                prior_monthly: sha(self.bls.as_bytes()), recent_monthly: sha(self.bls.as_bytes()),
            })]),
        };
        NoticeInput::from_captured(spec, Label::public(), mapping, vec![
            (captured(sha(self.raw.as_bytes()), "v1"), source),
            (captured(sha(self.bls.as_bytes()), "bls-synthetic-release-v1"), bls),
        ]).unwrap()
    }
}

pub(super) struct Setup {
    pub rig: Rig,
    pub scope: FilingDecisionScope,
    pub inputs: Vec<NoticeInput>,
    pub anchor: String,
    pub roots: BTreeMap<SourceSha256, Digest>,
    pub notice_sources: Vec<SourceSha256>,
    pub bls_sources: Vec<SourceSha256>,
    pub witness_sources: Vec<SourceSha256>,
}
impl Setup {
    pub fn new(cases: &[Case]) -> Self {
        assert!(!cases.is_empty() && cases.len() <= 14);
        let notices: Vec<_> = cases.iter().copied().enumerate().map(|(index, case)| Notice::new(case, index)).collect();
        let filing = filing_support::Filing::new(2024, "100.00", "9");
        let mut bytes = vec![MAPPING, filing.raw.as_bytes(), filing.witness.as_bytes()];
        for notice in &notices { bytes.extend([notice.raw.as_bytes(), notice.bls.as_bytes(), notice.witness.as_bytes()]); }
        let mut rig = Rig::new(&bytes);
        for grant in &mut rig.fixture.current_rights { grant.fields.insert(id(NOTICE_TEXT_FIELD)); }
        for permission in &mut rig.fixture.spec.permissions { permission.rights.fields.insert(id(NOTICE_TEXT_FIELD)); }
        for usage in rig.fixture.usage.sources.values_mut() { usage.fields.insert(id(NOTICE_TEXT_FIELD)); }
        rig.fixture.spec.epoch += 1; rig.fixture.refresh_disclosure(rig.fixture.disclosure.epoch() + 1);
        let captures = rig.inputs(&bytes);
        let mut scope = rig.scope.clone(); scope.context = id("CELL-FIL");
        let available = 200.max(bytes.len() as i64 * 10 + 10);
        filing.admit(&mut rig, &scope, &captures[1], &captures[2], available);
        let mut facts = Vec::new(); let mut anchor = String::new();
        for (index, notice) in notices.iter().enumerate() {
            let fact = notice.fact(&captures[3 + 3 * index], &captures[5 + 3 * index]);
            anchor = rig.admit(&fact, vec![&captures[3 + 3 * index]], &captures[5 + 3 * index],
                &format!("notice-{}", notice.case.name), available + 10 + index as i64 * 10).anchor;
            facts.push(fact);
        }
        let last = available + notices.len() as i64 * 10;
        let cut = QueryCut::new(RuntimeId::parse(&anchor).unwrap(),
            rig.node.ledger().head(ContextId::CellFil).seq, at(last)).unwrap();
        let inputs = notices.iter().zip(&facts).enumerate().map(|(index, (notice, fact))|
            notice.input(&scope, &cut, fact, &captures[0], &captures[3 + 3 * index], &captures[4 + 3 * index], available)).collect();
        let roots = captures.iter().map(|capture| (capture.metadata().source_sha256,
            capture.receipt().raw.as_ref().unwrap().cas_root)).collect();
        let notice_sources = notices.iter().map(|notice| sha(notice.raw.as_bytes())).collect();
        let bls_sources = notices.iter().map(|notice| sha(notice.bls.as_bytes())).collect();
        let witness_sources = notices.iter().map(|notice| sha(notice.witness.as_bytes())).collect();
        rig.time(300.max(last + 10));
        Self { rig, scope, inputs, anchor, roots, notice_sources, bls_sources, witness_sources }
    }
    pub fn deployment(&self, inputs: &[NoticeInput]) -> JsonValue {
        let fixture = &self.rig.fixture;
        let mut owner = owner_config::bundle(&world(), fixture.disclosure.epoch(), &Label::public(),
            &fixture.entitlements, &fixture.current_rights, &self.scope, &fixture.usage);
        let fields = owner_config::map(&mut owner);
        fields.insert("schema".into(), JsonValue::string("fpline.filing-deployment/10"));
        for key in ["return_mappings", "cross_schedule_inputs", "keystone_inputs", "pct_inputs",
            "page520_panels", "rev_cos_inputs", "ceiling_inputs", "workpaper_inputs"] {
            fields.insert(key.into(), JsonValue::Array(Vec::new()));
        }
        fields.insert("notice_inputs".into(), JsonValue::Array(inputs.iter().map(|input|
            json::parse(&encode_notice_input(input).unwrap()).unwrap()).collect()));
        owner
    }
    pub fn deploy(self, inputs: &[NoticeInput]) -> Self {
        let owner = FilingDeploymentConfig::parse(&json::encode(&self.deployment(inputs)).unwrap()).unwrap();
        self.open_daemon(|node| node.install_filing_deployment(owner).unwrap())
    }
    // Install owner authority before issuing any session, preserving the real
    // capture clock so later restart and revocation scenarios can advance it.
    pub fn open_daemon(mut self, install: impl FnOnce(&mut ServiceNode)) -> Self {
        let Rig { dir, node, fixture, plan, scope, clock, .. } = self.rig;
        drop(node);
        let mut node = ServiceNode::open_with_clock(ProcessRole::Daemon, &dir, world(), [73; 32],
            None, Box::new(clock.clone())).unwrap();
        install(&mut node);
        let credential = node.sessions_mut().issue("reader", BTreeSet::from([
            ServiceRoleCap::PublicRead, ServiceRoleCap::OperatorRead, ServiceRoleCap::FilingWrite, ServiceRoleCap::Harvester,
        ]), CallerSurface::Service, "fplined", 501);
        self.rig = Rig { dir, node, credential, fixture, plan, scope, clock };
        self
    }
    pub fn call(&mut self, args: Args) -> ServiceReply {
        self.rig.node.dispatch(ServiceRequest { credential: self.rig.credential.clone(), peer_uid: 501,
            audience: "fplined".into(), verb: "ratebase.known_answer".into(), args, idempotency_key: None })
    }
}
