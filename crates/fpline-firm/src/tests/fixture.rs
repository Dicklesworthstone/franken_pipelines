//! Synthetic, issuer-bound files. These build real guarded FilingFacts and
//! LegalFacts through the admission APIs, never a stand-in for a live host.
use super::*;
use fpline_claim::*;
use fpline_core::hash::sha256_bytes;
use fpline_time::{AvailabilityTime, SupportedTime, TimeEvidence, TimeSource};

pub fn d(s: &str) -> CivilDate {
    s.parse().unwrap()
}
pub fn at(s: &str) -> Instant {
    date_instant(d(s)).unwrap()
}
pub fn key(s: &str) -> ScopeId {
    id(s).unwrap()
}
pub fn clause(s: &str) -> ClauseId {
    ClauseId::parse(&format!("CLAUSE-{s}")).unwrap()
}
pub fn world() -> WorldId {
    WorldId::parse("shp.firm").unwrap()
}
pub fn cut(n: u64) -> QueryCut {
    let t = at("2026-12-01")
        .checked_add_seconds(i64::try_from(n).unwrap() * 3600)
        .unwrap();
    QueryCut::new(RuntimeId::parse(&format!("anc_{n:016}")).unwrap(), n, t).unwrap()
}
pub fn scope(system: &str) -> FilingScope {
    FilingScope::new(
        world(),
        key(system),
        FilingRespondent::Cid(key("C000516")),
        d("2026-10-01"),
        hash(b"synthetic issuer assignment"),
    )
    .unwrap()
}
pub fn gas() -> FilingScope {
    scope("SYS-GAS-1")
}
pub fn span() -> TimeInterval {
    period(d("2024-01-01"), d("2032-01-01")).unwrap()
}
pub fn path(v: &str) -> PointId {
    PointId::parse(&format!("PT-{v}")).unwrap()
}
pub fn segment() -> Directed {
    Directed {
        segment: SegmentId::parse("SEG-West").unwrap(),
        direction: Direction::Forward,
    }
}
pub fn daily(s: &str) -> Daily {
    Daily {
        amount: Amount::reported(s, PostedUnit::Dth).unwrap(),
        clause: clause("day"),
    }
}
pub fn authority_terms() -> Agreement {
    Agreement {
        rate: Some(Rate::Maximum {
            component: clause("rate"),
        }),
        service_all_year: Some(true),
        rofr_clause: Some(clause("notice")),
        window: Some(Notice {
            opens: d("2028-06-01"),
            closes_exclusive: d("2028-09-01"),
        }),
        rollover: None,
        minimum_bill: None,
        minimum_take: None,
        path: vec![segment()],
    }
}
pub struct Reader {
    viewer: ViewerContext,
    policy: DisclosurePolicy,
    usage: DisclosureUse,
}
impl Reader {
    pub fn new(files: &[&File]) -> Self {
        let principal = key("operator");
        let purpose = key("review");
        let venue = DisclosureVenue::Internal(key("authority"));
        let who = Recipient::Principal(principal.clone());
        let label = Label::new([Restriction::Internal]).unwrap();
        let grant = EntitlementGrant {
            id: key("reviewer"),
            principal,
            world: world(),
            compartments: label,
            purposes: BTreeSet::from([purpose.clone()]),
            access: EntitlementAccess::Content,
            validity: span(),
        };
        let mut usage = DisclosureUse {
            venue: venue.clone(),
            form: DisclosureForm::TypedValue,
            sources: BTreeMap::new(),
        };
        let mut grants = Vec::new();
        for (i, f) in files.iter().enumerate() {
            let source = f.source;
            let field = if f.route == Route::CerOil {
                CER_OIL_FIELD
            } else {
                FIRM_RIGHT_FIELD
            };
            let fields = BTreeSet::from([key(field), key("inventory")]);
            usage.sources.insert(
                source,
                SourceUse {
                    fields: fields.clone(),
                    ..SourceUse::default()
                },
            );
            grants.push(RightsGrant {
                id: key(&format!("authority-{i}")),
                source,
                world: world(),
                recipients: BTreeSet::from([who.clone()]),
                purposes: BTreeSet::from([purpose.clone()]),
                venues: BTreeSet::from([venue.clone()]),
                forms: BTreeSet::from([DisclosureForm::TypedValue, DisclosureForm::FreeText]),
                fields,
                byte_objects: BTreeSet::new(),
                reconstruction_inputs: BTreeSet::new(),
                required_conditions: BTreeSet::new(),
                validity: span(),
            });
        }
        Self {
            viewer: ViewerContext::from_resolved(world(), who, purpose, at("2027-01-01")),
            policy: DisclosurePolicy::new(1, vec![(world(), Label::public())], vec![grant], grants)
                .unwrap(),
            usage,
        }
    }
    pub fn view(&self) -> ViewContext<'_> {
        ViewContext {
            viewer: &self.viewer,
            policy: &self.policy,
            usage: &self.usage,
        }
    }
}

pub struct File {
    pub raw: Raw,
    pub source: SourceRights,
    pub admission: FilingAdmission,
    pub scope: FilingScope,
    pub route: Route,
    pub known: QueryCut,
    pub span: TimeInterval,
}
impl File {
    pub fn new(route: Route, n: u64, bytes: &[u8]) -> Self {
        let source = SourceRights {
            source: Digest::from_bytes(sha256_bytes(bytes)),
            terms: hash(b"test internal grant"),
        };
        let sha256 = SourceSha256::parse_hex(&source.source.to_hex()).unwrap();
        let known = cut(n);
        let run = hash(format!("test-run-{n}-{}", source.source).as_bytes());
        let raw = Raw {
            sha256,
            root: hash(bytes),
            run,
        };
        let restrictions = SourceRestrictions {
            label: Label::public(),
            rights: RightsManifest::new([source]).unwrap(),
        };
        let admission = FilingAdmission {
            sequence: n,
            ordinal: 0,
            witness: run,
            available_to_decider: AvailabilityTime::at(known.at()),
            restrictions,
        };
        let scope = if route == Route::CerOil {
            scope("SYS-LIQ-1")
        } else {
            gas()
        };
        let span = match route {
            Route::Tariff => span(),
            Route::CerOil => period(d("2026-10-01"), d("2026-11-01")).unwrap(),
            _ => scope.period(),
        };
        Self {
            raw,
            source,
            admission,
            scope,
            route,
            known,
            span,
        }
    }
    pub fn index() -> Self {
        Self::new(
            Route::PostedIndex,
            1,
            b"D 000427 1200\nD 000427 1200\nD 000427 1800\n",
        )
    }
    pub fn tariff() -> Self {
        Self::new(Route::Tariff, 1, b"Record-101 FT CLAUSE-day\n")
    }
    pub fn vintage(&self) -> FilingVintage {
        if self.known.sequence() == 1 {
            FilingVintage::OriginallyFiled
        } else {
            FilingVintage::Amended(self.known.sequence() as u32 - 1)
        }
    }
    pub fn spec(&self) -> LegalFactSpec {
        let when = self.known.at().checked_add_seconds(-600).unwrap();
        let cid = key("C000516");
        let issuer = match self.route {
            Route::CerOil => Issuer::Cer,
            Route::Tariff => Issuer::Ferc,
            _ => Issuer::Transporter(cid.clone()),
        };
        let act = RecordedIssuerAct::from_admitted(
            IssuerAct {
                actor: cid,
                role: key("issuer"),
                world: world(),
                at: when,
                receipt: self.raw.run,
                origin: IssuerActOrigin::Ingested,
            },
            SupportedTime::at(when),
        )
        .unwrap();
        let mut provenance = RecordProvenance::default();
        provenance.sources.insert(self.raw.sha256);
        LegalFactSpec {
            kind: LegalKind::FilingAct,
            issuer,
            instrument: LegalInstrument {
                identity: key(self.route.name()),
                version: key(&format!("v{}", self.known.sequence())),
                locator: "design file".into(),
            },
            act,
            payload: LegalPayload::clause("fixture".into(), self.raw.sha256).unwrap(),
            time: LegalTime::new(
                SupportedTime::at(when),
                self.span,
                AvailabilityTime::at(when),
                TimeEvidence::new(TimeSource::Filing, when, Some(0)).unwrap(),
            ),
            status: LegalStatus::Filed,
            retroactivity: Retroactivity::None,
            jurisdiction: if self.route == Route::CerOil {
                Jurisdiction::Ica
            } else {
                Jurisdiction::Nga4
            },
            record_support: None,
            conditions: BTreeSet::new(),
            refund_conditions: BTreeSet::new(),
            provenance,
            input_restrictions: BTreeMap::from([(
                RecordInputId::Source(self.raw.sha256),
                self.admission.restrictions.clone(),
            )]),
            confidentiality: Label::public(),
            rights: RightsManifest::default(),
            existence: Existence::ContentOnly,
        }
    }
    pub fn cell(
        &self,
        reader: &Reader,
        line: &str,
        column: &str,
        token: &str,
        value: FilingValue,
    ) -> Filed {
        let (form, page) = match self.route {
            Route::Tariff => Ok((FilingForm::Other(key("etariff")), "etariff")),
            Route::Form2Page313 => Ok((FilingForm::Form2, "313")),
            Route::CerOil => Ok((FilingForm::Cer(key("cer.oil")), "cer.oil")),
            Route::PostedIndex => Ok((FilingForm::Other(key("form-549b")), "284.13.c")),
            Route::Design => Ok((FilingForm::Other(key("segment-design")), "segment-design")),
            Route::Dataset34 => Err(Error::Wall),
            Route::OperationalArchive => Err(Error::Terms),
        }
        .expect("a forbidden route cannot produce a test fact");
        let legal = self.spec();
        let publication_time = legal.time.publication_time();
        let filing_id = legal.instrument.identity.clone();
        let act = LegalFact::from_admitted_act(legal, &Label::public()).unwrap();
        let key_cell = FilingKey {
            cell: FilingCell {
                respondent: self.scope.respondent().clone(),
                form,
                period: FilingPeriod::Duration(self.span),
                locator: FilingLocator::PageLine {
                    page: page.into(),
                    line: line.into(),
                    column: Some(column.into()),
                },
            },
            vintage: self.vintage(),
        };
        let fact = FilingFact::from_admitted_act(
            FilingFactSpec {
                key: key_cell,
                world: world(),
                filing_id,
                value,
                publication_time,
                raw_token: token.into(),
                source_sha256: self.raw.sha256,
                extraction: FilingExtraction {
                    parser: key("design"),
                    parser_version: key("v1"),
                },
                confidentiality: Label::public(),
                rights: RightsManifest::default(),
                existence: Existence::ContentOnly,
            },
            &act,
            &self.admission.restrictions,
            &Label::public(),
        )
        .unwrap();
        Filed::from_admitted(
            self.scope.clone(),
            self.route,
            self.raw,
            &fact,
            &act,
            &self.admission,
            &self.known,
            &reader.view(),
        )
        .unwrap()
    }
    pub fn text(&self, reader: &Reader, line: &str, column: &str, token: &str) -> Filed {
        self.cell(
            reader,
            line,
            column,
            token,
            FilingValue::text(token.trim_matches('"')).unwrap(),
        )
    }
    pub fn row(&self, reader: &Reader, n: u32, delivery: &str, q: &str) -> IndexLine {
        let detail = self.text(reader, &n.to_string(), "D", &format!("D 000427 {q}"));
        IndexLine {
            detail,
            related: Vec::new(),
            terms: PostedTerms {
                contract: ContractId::parse("CTR-000427").unwrap(),
                schedule: key("FT"),
                service: Service::FirmTransport,
                holder: Holder::default(),
                path: PostedPath {
                    receipts: BTreeSet::from([path("In")]),
                    deliveries: BTreeSet::from([path(delivery)]),
                    ..PostedPath::default()
                },
                start: d("2024-01-01"),
                expiry: Some(d("2029-10-31")),
                mdq: Some(daily(q)),
                msq: None,
                negotiated: None,
                evergreen_days: None,
            },
        }
    }
    pub fn schedule(&self, reader: &Reader) -> Schedule {
        Schedule {
            source: self.text(reader, "Record-101", "FT", "CLAUSE-day"),
            code: key("FT"),
            clause: clause("day"),
            line: key("Record-101"),
        }
    }
    pub fn bind(&self, reader: &Reader, row: &IndexLine, terms: Agreement) -> Joins {
        let schedule = self.schedule(reader);
        let mut spec = self.spec();
        spec.kind = LegalKind::ContractTerm;
        spec.status = LegalStatus::Final {
            judicial_review_pending: false,
        };
        spec.payload = LegalPayload::right(
            key(row.terms.contract.as_str()),
            terms.commitment(row, &schedule).unwrap(),
        )
        .unwrap();
        let legal = LegalFact::from_admitted_act(spec, &Label::public()).unwrap();
        let authorized = Authority::bind(
            terms,
            row,
            &schedule,
            &legal,
            &self.admission,
            &self.known,
            &reader.view(),
        )
        .unwrap();
        Joins {
            agreement: Some(authorized),
            tariff: Some(schedule),
            revenue: None,
        }
    }
}
