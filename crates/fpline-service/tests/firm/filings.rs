//! Design-only issuer handoffs. The p.313 file is a normalized mapping
//! fixture. No assertion here depends on a live FERC or CER admission.
use super::*;
use fpline_claim::*;
use fpline_core::ClauseId;
use fpline_filing::etariff::decode_etariff;
use fpline_firm::{
    Agreement, Authority, Filed, FilingScope, IndexLine, Joins, Notice, Rate, Raw, Revenue313,
    Route, Schedule,
};
use fpline_money::{Ccy, Money};
use fpline_service::{firm::IndexEdition, harvest_store::CapturedBytes};
use fpline_time::{AvailabilityTime, CivilDate, Instant, LegalTime, SupportedTime, TimeInterval};

pub fn filing(
    scope: &FilingScope,
    issuer: Issuer,
    raw: Raw,
    admission: &FilingAdmission,
    publication: fpline_time::Instant,
    name: &str,
) -> LegalFact {
    LegalFact::from_admitted_act(
        source_spec(scope, issuer, raw, admission, publication, name),
        &Label::public(),
    )
    .unwrap()
}

fn source_spec(
    scope: &FilingScope,
    issuer: Issuer,
    raw: Raw,
    admission: &FilingAdmission,
    publication: Instant,
    name: &str,
) -> LegalFactSpec {
    let act = RecordedIssuerAct::from_admitted(
        IssuerAct {
            actor: id(name),
            role: id("design-issuer"),
            world: scope.world().clone(),
            at: publication,
            receipt: raw.run,
            origin: IssuerActOrigin::Ingested,
        },
        SupportedTime::at(publication),
    )
    .unwrap();
    let mut provenance = RecordProvenance::default();
    provenance.sources.insert(raw.sha256);
    let jurisdiction = if matches!(issuer, Issuer::Cer) {
        Jurisdiction::Ica
    } else {
        Jurisdiction::Nga4
    };
    LegalFactSpec {
        kind: LegalKind::FilingAct,
        issuer,
        instrument: LegalInstrument {
            identity: id(name),
            version: id("v1"),
            locator: "DESIGN".into(),
        },
        act,
        payload: LegalPayload::clause("design source".into(), raw.sha256).unwrap(),
        time: LegalTime::new(
            SupportedTime::at(publication),
            scope.period(),
            AvailabilityTime::at(publication),
            TimeEvidence::new(TimeSource::Filing, publication, Some(0)).unwrap(),
        ),
        status: LegalStatus::Filed,
        retroactivity: Retroactivity::None,
        jurisdiction,
        record_support: None,
        conditions: BTreeSet::new(),
        refund_conditions: BTreeSet::new(),
        provenance,
        input_restrictions: BTreeMap::from([(
            RecordInputId::Source(raw.sha256),
            admission.restrictions.clone(),
        )]),
        confidentiality: Label::public(),
        rights: RightsManifest::default(),
        existence: Existence::ContentOnly,
    }
}

struct Document<'a> {
    input: &'a CapturedBytes,
    edition: &'a IndexEdition,
    raw: Raw,
    act: LegalFact,
    route: Route,
}
impl<'a> Document<'a> {
    fn new(
        input: &'a CapturedBytes,
        edition: &'a IndexEdition,
        issuer: Issuer,
        route: Route,
    ) -> Self {
        let handle = input.receipt().raw.as_ref().unwrap();
        assert_eq!(handle.source_sha256, proof::sha(input.bytes()));
        let raw = Raw {
            root: handle.cas_root,
            sha256: handle.source_sha256,
            run: input.receipt().committed.digest,
        };
        let act = filing(
            edition.scope(),
            issuer,
            raw,
            input.admission(),
            at(-15),
            route.name(),
        );
        Self {
            input,
            edition,
            raw,
            act,
            route,
        }
    }
    fn cell(
        &self,
        line: &str,
        column: &str,
        token: &str,
        value: FilingValue,
        view: &ViewContext<'_>,
    ) -> Filed {
        let (page, form) = [
            (Route::Form2Page313, ("313", FilingForm::Form2)),
            (Route::Tariff, ("etariff", FilingForm::Other(id("etariff")))),
        ]
        .into_iter()
        .find_map(|(route, spec)| (self.route == route).then_some(spec))
        .expect("expected a schedule or p.313 issuer");
        let scope = self.edition.scope();
        let cell = FilingCell {
            respondent: scope.respondent().clone(),
            form,
            period: FilingPeriod::Duration(scope.period()),
            locator: FilingLocator::PageLine {
                page: page.into(),
                line: line.into(),
                column: Some(column.into()),
            },
        };
        let admission = self.input.admission();
        let row = FilingFact::from_admitted_act(
            FilingFactSpec {
                key: FilingKey {
                    cell,
                    vintage: FilingVintage::OriginallyFiled,
                },
                world: scope.world().clone(),
                filing_id: id(self.route.name()),
                value,
                publication_time: AvailabilityTime::at(at(-15)),
                raw_token: token.into(),
                source_sha256: self.raw.sha256,
                extraction: FilingExtraction {
                    parser: id("design.normalized"),
                    parser_version: id("v1"),
                },
                confidentiality: Label::public(),
                rights: RightsManifest::default(),
                existence: Existence::ContentOnly,
            },
            &self.act,
            &admission.restrictions,
            &Label::public(),
        )
        .unwrap();
        Filed::from_admitted(
            scope.clone(),
            self.route,
            self.raw,
            &row,
            &self.act,
            admission,
            self.edition.cut(),
            view,
        )
        .unwrap()
    }
}

// A synthetic signed-off interpretation scoped to the one described
// contract. A title or a flag never supplies an agreement.
fn agreement(
    export: &Document<'_>,
    description: &str,
    row: &IndexLine,
    schedule: &Schedule,
    view: &ViewContext<'_>,
) -> Authority {
    assert_eq!(description, captures::AGREEMENT);
    let fields: [&str; 11] = description
        .split('|')
        .collect::<Vec<_>>()
        .try_into()
        .unwrap();
    let [
        marker,
        contract,
        code,
        start,
        end,
        coverage,
        rate,
        component,
        clause,
        opens,
        closes,
    ] = fields;
    assert_eq!([marker, coverage, rate], ["DESIGN", "annual", "maximum"]);
    assert_eq!(row.terms.contract.as_str(), contract);
    assert_eq!(row.terms.schedule.as_str(), code);
    assert_eq!(row.terms.start.to_string(), start);
    assert_eq!(
        row.terms
            .expiry
            .unwrap()
            .checked_add_days(1)
            .unwrap()
            .to_string(),
        end
    );
    let terms = Agreement {
        rate: Some(Rate::Maximum {
            component: ClauseId::parse(component).unwrap(),
        }),
        service_all_year: Some(true),
        rofr_clause: Some(ClauseId::parse(clause).unwrap()),
        window: Some(Notice {
            opens: opens.parse().unwrap(),
            closes_exclusive: closes.parse().unwrap(),
        }),
        rollover: None,
        minimum_bill: None,
        minimum_take: None,
        path: Vec::new(),
    };
    let scope = export.edition.scope();
    let cid = respondent(scope).expect("agreement requires a CID");
    let parties = BTreeSet::from([cid.clone(), id("design-shipper")]);
    let admission = export.input.admission();
    let mut spec = source_spec(
        scope,
        Issuer::ContractParties(parties),
        export.raw,
        admission,
        at(-15),
        "design-agreement",
    );
    let midnight = |s: &str| Instant::from_utc(s.parse::<CivilDate>().unwrap(), 0, 0, 0).unwrap();
    spec.kind = LegalKind::ContractTerm;
    spec.status = LegalStatus::Final {
        judicial_review_pending: false,
    };
    spec.payload =
        LegalPayload::right(id(contract), terms.commitment(row, schedule).unwrap()).unwrap();
    spec.time = LegalTime::new(
        SupportedTime::at(at(-15)),
        TimeInterval::new(midnight(start), midnight(end)).unwrap(),
        AvailabilityTime::at(at(-15)),
        clock(),
    );
    let legal = LegalFact::from_admitted_act(spec, &Label::public()).unwrap();
    Authority::bind(
        terms,
        row,
        schedule,
        &legal,
        admission,
        export.edition.cut(),
        view,
    )
    .unwrap()
}

fn respondent(scope: &FilingScope) -> Option<&ScopeId> {
    match scope.respondent() {
        FilingRespondent::Cid(cid) => Some(cid),
        _ => None,
    }
}

pub fn joins(
    edition: &IndexEdition,
    tariff: &CapturedBytes,
    page: &CapturedBytes,
    proof: &Proof,
) -> BTreeMap<FilingFactId, Joins> {
    let view = proof.view();
    let cid = respondent(edition.scope()).expect("p.313 joins require a CID");
    let table = Document::new(
        page,
        edition,
        Issuer::Transporter(cid.clone()),
        Route::Form2Page313,
    );
    let mut columns = BTreeMap::new();
    for row in std::str::from_utf8(page.bytes()).unwrap().lines().skip(1) {
        let fields: [&str; 9] = row.split(',').collect::<Vec<_>>().try_into().unwrap();
        if fields[1] != cid.as_str() {
            continue;
        }
        let [marker, _, from, until, number, line, column, ccy, token] = fields;
        assert_eq!(
            [marker, from, until, number, ccy],
            ["DESIGN", "2026-10-01", "2027-01-01", "313", "USD"]
        );
        assert_eq!(edition.scope().quarter().to_string(), from);
        let value = FilingValue::money(Money::new(Ccy::Usd, token.parse().unwrap()));
        let cell = table.cell(line, column, token, value, &view);
        assert!(columns.insert(column, cell).is_none());
    }
    let revenue = Revenue313 {
        negotiated: columns.remove("negotiated").unwrap(),
        discounted: columns.remove("discounted").unwrap(),
        total: columns.remove("total").unwrap(),
    };
    assert!(columns.is_empty());
    let export = Document::new(tariff, edition, Issuer::Ferc, Route::Tariff);
    let doc = decode_etariff(tariff.bytes()).unwrap();
    assert_eq!(doc.record_count(), 1);
    let t = &doc.tariffs()[0];
    assert_eq!(t.company_id(), Some(proof.token.as_str()));
    let record = &t.records()[0];
    let key = t.record_key(record).unwrap();
    assert_eq!(
        record.field("record_current_status").unwrap().value(),
        Some("Effective")
    );
    let line = format!(
        "r{}-{}-{}-{}",
        key.tariff_id, key.record_id, key.option_code, key.version
    );
    let field = record.field("record_title").unwrap();
    let title = field.value().unwrap();
    let code = title.strip_prefix("Schedule ").unwrap();
    let source = export.cell(
        &line,
        code,
        doc.raw_token(field).unwrap(),
        FilingValue::text(title).unwrap(),
        &view,
    );
    let schedule = Schedule {
        source,
        code: id(code),
        clause: ClauseId::parse("CLAUSE-schedule").unwrap(),
        line: id(&line),
    };
    let description = record
        .field("record_content_desc")
        .unwrap()
        .value()
        .unwrap();
    let joined = edition
        .rows()
        .iter()
        .map(|r| {
            let tariff = (r.terms.schedule == schedule.code).then(|| schedule.clone());
            let agreement = tariff
                .as_ref()
                .filter(|_| description.starts_with("DESIGN|"))
                .map(|selected| agreement(&export, description, r, selected, &view));
            (
                r.detail.id().clone(),
                Joins {
                    tariff,
                    revenue: Some(revenue.clone()),
                    agreement,
                },
            )
        })
        .collect::<BTreeMap<_, _>>();
    assert!(joined.values().any(|j| j.tariff.is_some()));
    assert!(joined.values().any(|j| j.tariff.is_none()));
    assert_eq!(
        joined.values().filter(|j| j.agreement.is_some()).count(),
        usize::from(code == "TF")
    );
    verify_calendar(edition, &joined, &view, code == "TF");
    joined
}

// Present independently valid records from the same issuer to the calendar.
// Neither an unrelated body nor a missing notice authority may leave a partial
// expiry behind, even when the next complete submission is valid.
fn verify_calendar(
    edition: &IndexEdition,
    joins: &BTreeMap<FilingFactId, Joins>,
    view: &ViewContext<'_>,
    expect_notice: bool,
) {
    use fpline_ratebase::position_event::PositionEventCalendar;
    let mut book = fpline_firm::Book::new();
    book.append(edition.rows(), joins, view).unwrap();
    let rights = book.snapshot(edition.cut(), None, view).unwrap();
    assert_eq!(rights.len(), 3);
    let at = edition.cut().at().unix_seconds();
    let mut cal = PositionEventCalendar::new();
    let mut ids = BTreeSet::new();
    for (i, right) in rights.iter().enumerate() {
        let other = &rights[(i + 1) % rights.len()];
        let authority = right.notice_authority();
        let before = cal.latest_events_as_of(at).len();
        let switch = cal
            .append_firm_right(right.legal(), other.body(), authority)
            .unwrap_err();
        assert_eq!(switch.refusal_code(), 201);
        if authority.is_some() {
            let orphan = cal
                .append_firm_right(right.legal(), right.body(), None)
                .unwrap_err();
            assert_eq!(orphan.refusal_code(), 151);
            let extra = cal
                .append_firm_right(other.legal(), other.body(), authority)
                .unwrap_err();
            assert_eq!(extra.refusal_code(), 151);
        }
        assert_eq!(cal.latest_events_as_of(at).len(), before);
        let projected = cal
            .append_firm_right(right.legal(), right.body(), authority)
            .unwrap();
        assert_eq!(projected.len(), 1 + usize::from(authority.is_some()));
        let duplicate = cal
            .append_firm_right(right.legal(), right.body(), authority)
            .unwrap_err();
        assert_eq!(duplicate.refusal_code(), 108);
        assert_eq!(cal.latest_events_as_of(at).len(), before + projected.len());
        assert!(ids.insert(right.id().as_str().to_owned()));
    }
    assert_eq!(
        cal.latest_events_as_of(at).len(),
        3 + usize::from(expect_notice)
    );
    assert_eq!(
        cal.check_inv_trf_04(&ids, at - 1)
            .unwrap_err()
            .refusal_code(),
        151
    );
    cal.check_inv_trf_04(&ids, at).unwrap();
}
