//! Actual synthetic filing selections and independent workbook cells.
//! No capture, qualified identity, sealed oracle or production gate is asserted.
use fpline_claim::*;
use fpline_core::{BasisId, Digest, RuntimeId, hash::hash};
use fpline_money::{Ccy, Money, MoneyPrecision};
use fpline_ratebase::{kahn::QuantileConvention, lineage::*, workpaper::*};
use fpline_time::{
    AvailabilityTime, CivilDate, Instant, LegalTime, SupportedTime, TimeEvidence, TimeInterval,
    TimeSource,
};
use fpline_units::{
    BasisDefinition, BasisRow, ExactQty, LiqBasis, Rational, Registry, Source, Unit,
    VolumeDistance, WorldId,
};
use std::collections::{BTreeMap, BTreeSet};

pub fn digest(value: &str) -> Digest {
    hash(value.as_bytes())
}
pub fn scope(value: &str) -> ScopeId {
    ScopeId::parse(value).unwrap()
}
pub fn date(year: i32, month: u8, day: u8) -> Instant {
    Instant::from_utc(CivilDate::new(year, month, day).unwrap(), 0, 0, 0).unwrap()
}
pub fn annual(year: i32) -> TimeInterval {
    TimeInterval::new(date(year, 1, 1), date(year + 1, 1, 1)).unwrap()
}
pub fn world() -> WorldId {
    WorldId::parse("shp.lineage-adversarial").unwrap()
}
pub fn decision_scope() -> FilingDecisionScope {
    FilingDecisionScope {
        world: world(),
        context: scope("lineage-original-context"),
        principal: scope("original-decider"),
        observation_policy: digest("synthetic lineage observation policy"),
    }
}
pub fn cut() -> QueryCut {
    QueryCut::new(
        RuntimeId::parse("anc_lineage-adversarial").unwrap(),
        100,
        date(2026, 6, 1),
    )
    .unwrap()
}
pub fn sha(byte: &str) -> SourceSha256 {
    SourceSha256::parse_hex(&byte.repeat(32)).unwrap()
}
pub fn rights(source: Digest) -> SourceRights {
    SourceRights {
        source,
        terms: digest("synthetic lineage source terms"),
    }
}
pub fn internal() -> Label {
    Label::new([Restriction::Internal]).unwrap()
}
pub fn private() -> Label {
    Label::new([Restriction::ShipperConfidential(scope(
        "private-lineage-source",
    ))])
    .unwrap()
}
pub fn admission(name: &str, sequence: u64, pins: &[Digest]) -> FilingAdmission {
    FilingAdmission {
        sequence,
        ordinal: 0,
        available_to_decider: AvailabilityTime::at(date(2025, 2, 1)),
        witness: digest(&format!("synthetic original admission {name}")),
        restrictions: SourceRestrictions {
            label: Label::public(),
            rights: RightsManifest::new(pins.iter().copied().map(rights)).unwrap(),
        },
    }
}
pub fn basis() -> BasisRow {
    BasisRow::new(
        BasisId::parse("BASE-LINEAGE-BM").unwrap(),
        Unit::BarrelMile,
        BasisDefinition::VolumeDistance(LiqBasis::Gsv60F),
        Source::new(
            "synthetic filed barrel-mile convention",
            digest("synthetic BM basis"),
        )
        .unwrap(),
    )
    .unwrap()
}
pub fn source_authority(name: &str, pin: SourcePin, locator: &str) -> SourceAuthority {
    SourceAuthority {
        admission: admission(name, 4, &[pin.rights_source()]),
        pin,
        uri: format!("https://example.invalid/synthetic-lineage/{name}"),
        locator: locator.into(),
    }
}
pub fn artifact_authority(name: &str, locator: &str) -> SourceAuthority {
    source_authority(name, SourcePin::Artifact(digest(name)), locator)
}

pub struct Reader {
    viewer: ViewerContext,
    policy: DisclosurePolicy,
    usage: DisclosureUse,
}
impl Reader {
    pub fn context(&self) -> ViewContext<'_> {
        ViewContext {
            viewer: &self.viewer,
            policy: &self.policy,
            usage: &self.usage,
        }
    }
}
pub fn reader(
    sources: BTreeSet<SourceRights>,
    omitted: Option<SourceRights>,
    compartments: Label,
) -> Reader {
    let viewer = ViewerContext::from_resolved(
        world(),
        Recipient::Principal(scope("reviewer")),
        scope("lineage-review"),
        date(2026, 7, 1),
    );
    let venue = DisclosureVenue::Internal(scope("private-lineage-review"));
    let validity = TimeInterval::new(date(2010, 1, 1), date(2030, 1, 1)).unwrap();
    let grants = sources
        .iter()
        .filter(|source| Some(**source) != omitted)
        .enumerate()
        .map(|(index, source)| RightsGrant {
            id: scope(&format!("grant-{index}")),
            source: *source,
            world: world(),
            recipients: BTreeSet::from([viewer.recipient().clone()]),
            purposes: BTreeSet::from([viewer.purpose().clone()]),
            venues: BTreeSet::from([venue.clone()]),
            forms: BTreeSet::from([DisclosureForm::TypedValue]),
            fields: BTreeSet::new(),
            byte_objects: BTreeSet::new(),
            reconstruction_inputs: BTreeSet::new(),
            required_conditions: BTreeSet::new(),
            validity,
        })
        .collect();
    let entitlement = EntitlementGrant {
        id: scope("lineage-content"),
        principal: scope("reviewer"),
        world: world(),
        compartments,
        purposes: BTreeSet::from([viewer.purpose().clone()]),
        access: EntitlementAccess::Content,
        validity,
    };
    Reader {
        viewer,
        policy: DisclosurePolicy::new(
            1,
            vec![(world(), Label::public())],
            vec![entitlement],
            grants,
        )
        .unwrap(),
        usage: DisclosureUse {
            venue,
            form: DisclosureForm::TypedValue,
            sources: sources
                .into_iter()
                .map(|s| (s, SourceUse::default()))
                .collect(),
        },
    }
}

#[derive(Clone)]
pub struct FilingCase {
    pub cid: String,
    pub operand: Operand,
    pub year: i32,
    pub filing_year: i32,
    pub column: String,
    pub source_byte: String,
    pub amount: i128,
    pub vintage: FilingVintage,
    pub currency: Ccy,
    pub label: Label,
    pub mode: FilingReadMode,
}
impl FilingCase {
    pub fn new(operand: Operand) -> Self {
        let base = matches!(operand, Operand::BaseCost | Operand::BaseBarrelMiles);
        Self {
            cid: "C000001".into(),
            operand,
            year: if base { 2019 } else { 2024 },
            filing_year: if base { 2020 } else { 2024 },
            column: if base { "prior" } else { "current" }.into(),
            source_byte: if base { "31" } else { "32" }.into(),
            amount: if operand == Operand::EndCost {
                3200
            } else {
                100
            },
            vintage: FilingVintage::OriginallyFiled,
            currency: Ccy::Usd,
            label: Label::public(),
            mode: FilingReadMode::Operational,
        }
    }
}
pub struct Selected {
    pub selection: FilingSelection,
    pub requirement: FactRequirement,
    pub authority: SourceAuthority,
    pub rights: BTreeSet<SourceRights>,
}
pub fn selected(case: FilingCase, source_key: &str) -> Selected {
    let raw = sha(&case.source_byte);
    let raw_pin = Digest::from_bytes(*raw.as_bytes());
    let row = basis();
    let source_rights = BTreeSet::from([rights(raw_pin), rights(row.source().digest())]);
    let restrictions = SourceRestrictions {
        label: case.label.clone(),
        rights: RightsManifest::new(source_rights.iter().copied()).unwrap(),
    };
    let filing_id = scope(&format!(
        "synthetic-form6-{}-{}",
        case.filing_year, case.source_byte
    ));
    let issuer_act = RecordedIssuerAct::from_admitted(
        IssuerAct {
            actor: scope("synthetic-filer"),
            role: scope("filing-officer"),
            world: world(),
            at: date(2025, 1, 10),
            receipt: digest(&format!("synthetic issuer receipt {}", filing_id.as_str())),
            origin: IssuerActOrigin::Ingested,
        },
        SupportedTime::at(date(2025, 1, 10)),
    )
    .unwrap();
    let legal = LegalFact::from_admitted_act(
        LegalFactSpec {
            kind: LegalKind::FilingAct,
            issuer: Issuer::Transporter(scope(&case.cid)),
            instrument: LegalInstrument {
                identity: filing_id.clone(),
                version: scope("v1"),
                locator: "synthetic Form6 source instrument".into(),
            },
            act: issuer_act,
            payload: LegalPayload::clause("synthetic source filing".into(), raw).unwrap(),
            time: LegalTime::new(
                SupportedTime::at(date(2025, 1, 10)),
                TimeInterval::new(date(2010, 1, 1), date(2030, 1, 1)).unwrap(),
                AvailabilityTime::at(date(2025, 1, 20)),
                TimeEvidence::new(TimeSource::Filing, date(2025, 1, 20), Some(0)).unwrap(),
            ),
            status: LegalStatus::Filed,
            retroactivity: Retroactivity::None,
            jurisdiction: Jurisdiction::Ica,
            record_support: None,
            conditions: BTreeSet::new(),
            refund_conditions: BTreeSet::new(),
            provenance: RecordProvenance {
                sources: BTreeSet::from([raw]),
                ..RecordProvenance::default()
            },
            input_restrictions: BTreeMap::from([(
                RecordInputId::Source(raw),
                restrictions.clone(),
            )]),
            confidentiality: case.label.clone(),
            rights: restrictions.rights.clone(),
            existence: Existence::ContentOnly,
        },
        &Label::public(),
    )
    .unwrap();
    let is_cost = matches!(case.operand, Operand::BaseCost | Operand::EndCost);
    let value = if is_cost {
        FilingValue::money(
            Money::with_precision(
                case.currency,
                case.amount.checked_mul(100).unwrap(),
                MoneyPrecision {
                    scale: 0,
                    source_scale: 0,
                    reporting_scale: 0,
                },
            )
            .unwrap(),
        )
    } else {
        let registry = Registry::new([row.clone()], []).unwrap();
        FilingValue::quantity(
            &ExactQty::<VolumeDistance>::new(case.amount, 0, 0, 0, row.id().clone(), &registry)
                .unwrap(),
        )
        .unwrap()
    };
    let cell = FilingCell {
        respondent: FilingRespondent::Cid(scope(&case.cid)),
        form: FilingForm::Form6,
        period: FilingPeriod::Duration(annual(case.year)),
        locator: FilingLocator::PageLine {
            page: "700".into(),
            line: if is_cost { "9" } else { "12" }.into(),
            column: Some(case.column.clone()),
        },
    };
    let extraction = FilingExtraction {
        parser: scope("synthetic-official-filing-parser"),
        parser_version: scope("v1"),
    };
    let fact = FilingFact::from_admitted_act(
        FilingFactSpec {
            world: world(),
            key: FilingKey {
                cell: cell.clone(),
                vintage: case.vintage,
            },
            filing_id: filing_id.clone(),
            value,
            publication_time: AvailabilityTime::at(date(2025, 1, 20)),
            raw_token: case.amount.to_string(),
            source_sha256: raw,
            extraction: extraction.clone(),
            confidentiality: case.label.clone(),
            rights: restrictions.rights.clone(),
            existence: Existence::ContentOnly,
        },
        &legal,
        &restrictions,
        &Label::public(),
    )
    .unwrap();
    let mut admitted = admission(source_key, 2, &[raw_pin, row.source().digest()]);
    admitted.restrictions = restrictions.clone();
    let public_proof = if case.mode == FilingReadMode::HistoricalPublic {
        // A real later-recovered selection: the independent posting proof
        // predates the cut, but the original decider received the fact later.
        admitted.available_to_decider = AvailabilityTime::at(date(2026, 6, 20));
        Some(FilingPublicationProof {
            public_at: SupportedTime::at(date(2025, 1, 20)),
            source_sha256: raw,
            witness: digest(&format!("synthetic posting proof {source_key}")),
            restrictions: restrictions.clone(),
        })
    } else {
        None
    };
    let history = FilingHistory::from_admitted(
        decision_scope(),
        vec![AdmittedFilingFact {
            fact,
            admission: admitted,
            public_proof,
        }],
        vec![],
        vec![],
    )
    .unwrap();
    let selection_policy = if case.vintage == FilingVintage::OriginallyFiled {
        FilingVintagePolicy::AsOriginallyFiled
    } else {
        FilingVintagePolicy::LatestAsKnownAt(cut().at())
    };
    let query = FilingQuery {
        cell,
        policy: Some(selection_policy),
        cut: cut(),
        parser: extraction,
        mode: case.mode,
        require_fact: None,
    };
    let allowed = reader(
        source_rights.clone(),
        None,
        internal().join(&case.label).unwrap(),
    );
    let selection = match history.project(&query, &allowed.context()).unwrap() {
        Projected::Visible(Ok(selection)) => selection,
        _ => panic!("actual synthetic filing must select under complete source grants"),
    };
    let fact = selection.fact();
    let requirement = FactRequirement {
        fact_id: fact.id().clone(),
        selection_digest: selection.selection_digest(),
        key: fact.key().clone(),
        filing_id: fact.filing_id().clone(),
        publication_time: fact.publication_time(),
        source: scope(source_key),
        extraction: fact.extraction().clone(),
        policy: selection.policy().clone(),
        reporting_scope: fact.reporting_scope().clone(),
        lexical_scale: 0,
        source_scale: 0,
        reporting_scale: Some(0),
    };
    let mut authority = source_authority(
        source_key,
        SourcePin::Raw(raw),
        &format!(
            "Form6 Page700 line{} column{}",
            if is_cost { 9 } else { 12 },
            case.column
        ),
    );
    authority.admission.restrictions = restrictions;
    Selected {
        selection,
        requirement,
        authority,
        rights: source_rights,
    }
}

fn text(sheet: &str, a1: &str, raw: &str) -> WorkbookText {
    WorkbookText::new(WorkbookCell::new(sheet, a1).unwrap(), raw).unwrap()
}
fn decimal(sheet: &str, a1: &str, raw: &str) -> WorkbookDecimal {
    WorkbookDecimal::new(WorkbookCell::new(sheet, a1).unwrap(), raw).unwrap()
}
fn workbook_source(source: WorkpaperSourceId, name: &str) -> (WorkpaperSourceId, FilingAdmission) {
    let admitted = admission(name, 5, &[source.rights_source()]);
    (source, admitted)
}
pub fn workbook_spec() -> WorkpaperSpec {
    let basis = basis();
    let raw = sha("91");
    let mapping = digest("independent synthetic workbook cell mapping");
    let excluded = WorkpaperSourceId::Exclusion(digest("independent synthetic workbook exclusion"));
    WorkpaperSpec {
        schema_version: WORKPAPER_SCHEMA,
        world: world(),
        cut: cut(),
        source_sha256: raw,
        accession: "20000101-0001".into(),
        vintage: "synthetic independent workbook".into(),
        publication_time: AvailabilityTime::at(date(2025, 1, 20)),
        admission: admission(
            "workbook extraction",
            6,
            &[digest("independent workbook extraction")],
        ),
        mapping_digest: mapping,
        base_year: 2019,
        end_year: 2024,
        declared_cids: BTreeSet::from(["C000001".into(), "C000002".into()]),
        rows: vec![
            WorkpaperRow {
                cid: text("Inputs", "A2", "C000001"),
                disposition: WorkpaperDisposition::Eligible {
                    base: WorkpaperEndpoint {
                        year: 2019,
                        cost: decimal("Inputs", "B2", "100"),
                        currency: Ccy::Usd,
                        barrel_miles: decimal("Inputs", "D2", "100"),
                        barrel_mile_basis: basis.clone(),
                    },
                    end: WorkpaperEndpoint {
                        year: 2024,
                        cost: decimal("Inputs", "C2", "3200"),
                        currency: Ccy::Usd,
                        barrel_miles: decimal("Inputs", "E2", "100"),
                        barrel_mile_basis: basis.clone(),
                    },
                },
            },
            WorkpaperRow {
                cid: text("Inputs", "A3", "C000002"),
                disposition: WorkpaperDisposition::Excluded {
                    reason: text("Inputs", "G3", "synthetic source owner exclusion"),
                    evidence: BTreeSet::from([excluded.clone()]),
                },
            },
        ],
        ppi: WorkpaperPpi {
            series: text("Index", "A2", "synthetic-ppi-series"),
            base_year: 2019,
            end_year: 2024,
            base: decimal("Index", "B2", "100"),
            end: decimal("Index", "C2", "100"),
        },
        quantiles: WorkpaperQuantiles {
            convention: QuantileConvention::Type7,
            lower_formula: text("Summary", "B10", "=PERCENTILE.INC(Inputs!F2:F2,0.1)"),
            upper_formula: text("Summary", "B11", "=PERCENTILE.INC(Inputs!F2:F2,0.9)"),
        },
        sources: BTreeMap::from([
            workbook_source(WorkpaperSourceId::Workbook(raw), "workbook"),
            workbook_source(WorkpaperSourceId::Mapping(mapping), "workbook mapping"),
            workbook_source(
                WorkpaperSourceId::Basis(basis.source().digest()),
                "workbook BM basis",
            ),
            workbook_source(excluded, "workbook exclusion"),
        ]),
    }
}

pub struct Fixture {
    pub spec: LineagePlanSpec,
    pub selections: BTreeMap<FilingFactId, FilingSelection>,
    pub workbook: WorkpaperSpec,
    pub extra_rights: BTreeSet<SourceRights>,
}
impl Fixture {
    pub fn new() -> Self {
        let mut sources = BTreeMap::new();
        let mut selections = BTreeMap::new();
        let mut operands = BTreeMap::new();
        let mut extra_rights = BTreeSet::new();
        for (operand, source_key) in [
            (Operand::BaseCost, "base-cost-source"),
            (Operand::EndCost, "end-cost-source"),
            (Operand::BaseBarrelMiles, "base-bm-source"),
            (Operand::EndBarrelMiles, "end-bm-source"),
        ] {
            let selected = selected(FilingCase::new(operand), source_key);
            extra_rights.extend(selected.rights);
            sources.insert(scope(source_key), selected.authority);
            selections.insert(selected.selection.fact().id().clone(), selected.selection);
            operands.insert(
                operand,
                OperandPlan {
                    initial: selected.requirement,
                    transforms: vec![],
                },
            );
        }
        for (name, locator) in [
            ("lineage-manifest", "independent plan and source-key freeze"),
            (
                "eligibility-cutoff",
                "eligibility and original evidence cutoff",
            ),
            ("excluded-source", "explicit exclusion for C000002"),
            ("ppi-source", "independent synthetic PPI endpoints"),
            (
                "quantile-source",
                "independently declared inclusive type7 convention",
            ),
        ] {
            sources.insert(scope(name), artifact_authority(name, locator));
        }
        let row = basis();
        sources.insert(
            scope("basis-source"),
            source_authority(
                "basis-source",
                SourcePin::Artifact(row.source().digest()),
                "declared barrel-mile basis",
            ),
        );
        Self {
            spec: LineagePlanSpec {
                scope: decision_scope(),
                cut: cut(),
                manifest: scope("lineage-manifest"),
                base_period: annual(2019),
                end_period: annual(2024),
                barrel_mile_basis: row,
                basis_source: scope("basis-source"),
                ppi: LineagePpi {
                    series: scope("synthetic-ppi-series"),
                    base: Rational::from_integer(100),
                    end: Rational::from_integer(100),
                    authority: scope("ppi-source"),
                },
                quantiles: QuantileConvention::Type7,
                quantile_source: scope("quantile-source"),
                rows: vec![
                    FilerPlan {
                        cid: "C000001".into(),
                        disposition: PlannedDisposition::Eligible {
                            authority: scope("eligibility-cutoff"),
                            operands,
                        },
                    },
                    FilerPlan {
                        cid: "C000002".into(),
                        disposition: PlannedDisposition::Excluded {
                            authority: scope("excluded-source"),
                            reason: scope("synthetic-exclusion"),
                        },
                    },
                ],
                sources,
            },
            selections,
            workbook: workbook_spec(),
            extra_rights,
        }
    }
    pub fn operands(&self) -> &BTreeMap<Operand, OperandPlan> {
        match &self.spec.rows[0].disposition {
            PlannedDisposition::Eligible { operands, .. } => operands,
            _ => panic!("fixture eligible row"),
        }
    }
    pub fn operands_mut(&mut self) -> &mut BTreeMap<Operand, OperandPlan> {
        match &mut self.spec.rows[0].disposition {
            PlannedDisposition::Eligible { operands, .. } => operands,
            _ => panic!("fixture eligible row"),
        }
    }
    pub fn replace_filing(&mut self, case: FilingCase, source_key: &str) {
        let operand = case.operand;
        let selected = selected(case, source_key);
        let old = self.operands()[&operand].initial.fact_id.clone();
        self.selections.remove(&old);
        self.extra_rights.extend(selected.rights);
        self.spec
            .sources
            .insert(scope(source_key), selected.authority);
        self.selections
            .insert(selected.selection.fact().id().clone(), selected.selection);
        self.operands_mut().insert(
            operand,
            OperandPlan {
                initial: selected.requirement,
                transforms: vec![],
            },
        );
    }
    pub fn reconstruction(&self) -> Reconstruction {
        let pin = LineagePlan::content_digest(&self.spec).unwrap();
        Reconstruction::new(
            LineagePlan::from_pinned(self.spec.clone(), pin).unwrap(),
            self.selections.clone(),
        )
        .unwrap()
    }
    pub fn workpaper(&self) -> Workpaper {
        Workpaper::from_admitted(self.workbook.clone()).unwrap()
    }
    pub fn rights(&self) -> BTreeSet<SourceRights> {
        self.extra_rights
            .iter()
            .copied()
            .chain(
                self.spec
                    .sources
                    .values()
                    .map(|s| &s.admission)
                    .chain(std::iter::once(&self.workbook.admission))
                    .chain(self.workbook.sources.values())
                    .flat_map(|a| a.restrictions.rights.sources().iter().copied()),
            )
            .collect()
    }
    pub fn reader(&self) -> Reader {
        reader(self.rights(), None, internal())
    }
    pub fn private_reader(&self) -> Reader {
        reader(self.rights(), None, internal().join(&private()).unwrap())
    }
}
