//! Synthetic filing act and independent identity handoffs. Never use
//! these narrowly scoped fixtures as evidence about any real shipper.
use super::*;
use fpline_claim::*;
use fpline_harvest::pudl::*;
use fpline_service::ebb_ioc::{CidEvidence, FilerEvidence, assignment_bytes};
use fpline_time::{AvailabilityTime, LegalTime, SupportedTime, TimeInterval};

pub const EXPORT: &str =
    include_str!("../../../fpline-filing/fuzz/corpus/etariff_xml/synthetic_export.xml");
pub const REGISTRY: &str = include_str!("../../../../registries/injection_patterns.toml");

pub fn sha(bytes: &[u8]) -> SourceSha256 {
    SourceSha256::parse_hex(&Digest::from_bytes(sha256_bytes(bytes)).to_hex()).unwrap()
}
pub fn filing(
    p: Pilot,
    bytes: &[u8],
    raw: &SourceRestrictions,
    resubmission: Option<Digest>,
) -> LegalFact {
    let cid = id(p.scope().cid());
    let source = sha(bytes);
    let (version, filed, available, recorded, receipt) = match resubmission {
        None => ("v1", -20, -15, -10, digest("[DESIGN] index filing")),
        Some(request) => (
            "v2",
            -9,
            -7,
            -6,
            digest(&format!("[DESIGN] resubmitted index for {request}")),
        ),
    };
    let act = RecordedIssuerAct::from_admitted(
        IssuerAct {
            actor: cid.clone(),
            role: id("synthetic-filer"),
            world: world(),
            at: at(filed),
            receipt,
            origin: IssuerActOrigin::Ingested,
        },
        SupportedTime::at(at(filed)),
    )
    .unwrap();
    let mut provenance = RecordProvenance::default();
    provenance.sources.insert(source);
    LegalFact::from_admitted_act(
        LegalFactSpec {
            kind: LegalKind::FilingAct,
            issuer: Issuer::Transporter(cid),
            instrument: LegalInstrument {
                identity: id("synthetic-ioc"),
                version: id(version),
                locator: "284.13.c".into(),
            },
            act,
            payload: LegalPayload::clause("synthetic index".into(), source).unwrap(),
            time: LegalTime::new(
                SupportedTime::at(at(filed)),
                p.scope().period(),
                AvailabilityTime::at(at(available)),
                TimeEvidence::new(TimeSource::Filing, at(recorded), Some(0)).unwrap(),
            ),
            status: LegalStatus::Filed,
            retroactivity: Retroactivity::None,
            jurisdiction: Jurisdiction::Nga4,
            record_support: None,
            conditions: BTreeSet::new(),
            refund_conditions: BTreeSet::new(),
            provenance,
            input_restrictions: BTreeMap::from([(RecordInputId::Source(source), raw.clone())]),
            confidentiality: Label::public(),
            rights: RightsManifest::default(),
            existence: Existence::ContentOnly,
        },
        &Label::public(),
    )
    .unwrap()
}

fn permit(f: &mut Fixture, bytes: &[u8], role: &str) -> FilingAdmission {
    let right = SourceRights {
        source: Digest::from_bytes(sha256_bytes(bytes)),
        terms: digest("synthetic crosswalk terms"),
    };
    let mut grant = f.current_rights[0].clone();
    grant.id = id(role);
    grant.source = right;
    grant.byte_objects = BTreeSet::from([right.source, hash(bytes)]);
    let mut usage = f.usage.sources[&f.sources[0].rights()].clone();
    usage.byte_objects = grant.byte_objects.clone();
    f.current_rights.push(grant);
    f.usage.sources.insert(right, usage);
    FilingAdmission {
        sequence: 1,
        ordinal: 0,
        witness: digest(role),
        available_to_decider: AvailabilityTime::at(at(-5)),
        restrictions: SourceRestrictions {
            label: Label::public(),
            rights: RightsManifest::new([right]).unwrap(),
        },
    }
}

pub struct Proof {
    pub owner: Fixture,
    pub typed: fpline_claim::DisclosureUse,
    pub raw: SourceRestrictions,
    pub act: LegalFact,
    pub patterns: InjectionPatterns,
    pub assignment: FilingAdmission,
    pub xml: String,
    pub tariff: FilingAdmission,
    other_tariff: FilingAdmission,
    pub row: PudlStagedRow,
    pub pudl: FilingAdmission,
    pub decision: FilingDecisionScope,
    pub operator: ScopeId,
    pub token: String,
    pub validity: TimeInterval,
}
impl Proof {
    pub fn new(p: Pilot, mut f: Fixture, bytes: &[u8]) -> Self {
        let operator = id(p.operator());
        let raw = SourceRestrictions {
            label: Label::public(),
            rights: f.request_spec.material_rights.clone(),
        };
        let act = filing(p, bytes, &raw, None);
        let patterns = InjectionPatterns::load(REGISTRY).unwrap();
        let cid = p.scope().cid().to_owned();
        // A distinct company token prevents passing by comparing raw strings.
        let token = match p {
            West => "C900001",
            North => "C900002",
        }
        .to_owned();
        let xml = EXPORT.replace("C001060", &token);
        let assignment_bytes =
            assignment_bytes(&operator, &cid, &token, p.scope().period()).unwrap();
        let saved = f.usage.clone();
        let assignment = permit(&mut f, &assignment_bytes, "filer-map");
        let tariff = permit(&mut f, xml.as_bytes(), "tariff-export");
        let other = EXPORT.replace("C001060", if p == West { "C900002" } else { "C900001" });
        let other_tariff = permit(&mut f, other.as_bytes(), "second-export");
        let artifact = format!("[DESIGN] PUDL respondent {cid}\n");
        let pudl = permit(&mut f, artifact.as_bytes(), "pudl-extract");
        let row = PudlStagedRow {
            release_tag: "v2026.11.0".into(),
            artifact_sha256: sha(artifact.as_bytes()),
            respondent: PudlRespondentId::Cid(cid.clone()),
            filing_id: format!("{cid}-2025"),
            filing_name: format!("{cid}_form2_2025_Q4.xbrl"),
            pudl_claimed_pub_time: at(-300),
            period: PudlPeriod::Duration {
                start_date: "2025-01-01".into(),
                end_date: "2025-12-31".into(),
            },
            vintage: PudlVintage::Original,
            line_or_concept: "EntityRegistrantName".into(),
            context_id: "ctx_2025_dur".into(),
            dimensions: BTreeMap::new(),
            column: PudlColumnPeriod::Current,
            unit: "text".into(),
            scale: 0,
            raw_token: artifact.trim_end().to_owned(),
            locator: PudlTableLocator::XbrlTable {
                table: "raw_ferc2_xbrl__identification_001".into(),
                row_id: 1,
            },
            attribution: PudlAttribution::new(
                "Catalyst Cooperative PUDL (CC-BY-4.0) synthetic staging example",
                digest("synthetic crosswalk terms"),
            )
            .unwrap(),
        };
        row.validate().unwrap();
        let mut typed = f.usage.clone();
        typed.form = DisclosureForm::TypedValue;
        f.usage = saved;
        f.refresh_disclosure(2);
        let decision = FilingDecisionScope {
            world: world(),
            context: id(fpline_ledger::ContextId::CellSrc.as_str()),
            principal: id("reader"),
            observation_policy: digest(
                "fpline.capture-observation/1\0CELL-SRC-raw-delta;available-at-supported-commit;current-ReplayOpen;retained-source-restrictions",
            ),
        };
        Self {
            owner: f,
            typed,
            raw,
            act,
            patterns,
            assignment,
            xml,
            tariff,
            other_tariff,
            row,
            pudl,
            decision,
            operator,
            token,
            validity: p.scope().period(),
        }
    }
    pub fn rebind_tariff(&mut self) {
        self.tariff = self.other_tariff.clone();
    }
    pub fn view(&self) -> ViewContext<'_> {
        ViewContext {
            viewer: &self.owner.viewer,
            policy: &self.owner.disclosure,
            usage: &self.typed,
        }
    }
    pub fn evidence(&self, p: Pilot) -> FilerEvidence<'_> {
        FilerEvidence {
            decision: &self.decision,
            operator: &self.operator,
            cid: match p {
                West => "C000516",
                North => "C000060",
            },
            company_token: &self.token,
            validity: self.validity,
            assignment: &self.assignment,
            respondent: CidEvidence::Pudl {
                row: &self.row,
                admission: &self.pudl,
            },
            etariff_xml: self.xml.as_bytes(),
            etariff: &self.tariff,
        }
    }
}
