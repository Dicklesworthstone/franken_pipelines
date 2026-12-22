use super::*;
pub(super) mod fixture;
use fixture::*;
use fpline_claim::FilingValue;
use fpline_money::{Ccy, Money};

fn get<'a>(v: &'a V, keys: &[&str]) -> &'a V {
    keys.iter().fold(v, |p, k| p.get(k).expect(k))
}
fn rows(v: &V) -> &[V] {
    match v {
        V::Array(items) => Some(items.as_slice()),
        _ => None,
    }
    .expect("expected an array of evidence or detail rows")
}
fn one(line: IndexLine, joins: Joins, r: &Reader) -> Result<RightView> {
    let known = line.detail.known.clone();
    let mut book = Book::new();
    let related = BTreeMap::from([(line.detail.id().clone(), joins)]);
    book.append(&[line], &related, &r.view())?;
    book.snapshot(&known, None, &r.view())?
        .pop()
        .ok_or(Error::Unavailable)
}
fn refuses<T>(v: Result<T>, code: u16) {
    assert_eq!(
        v.err().map(Error::code),
        Some(code),
        "expected refusal {code}"
    );
}

#[test]
fn gtn_multi_d_rows_identity() {
    let file = File::index();
    let r = Reader::new(&[&file]);
    let mut lines = vec![
        file.row(&r, 1, "East", "1200"),
        file.row(&r, 2, "East", "1200"),
    ];
    let mut book = Book::new();
    let first = book.append(&lines, &BTreeMap::new(), &r.view()).unwrap();
    lines.reverse();
    assert_eq!(
        book.append(&lines, &BTreeMap::new(), &r.view()).unwrap(),
        first
    );
    let rights = book.snapshot(&cut(1), None, &r.view()).unwrap();
    assert_eq!(rights.len(), 1);
    let right = &rights[0];
    assert_eq!(right.legal().kind(), LegalKind::CapacityRight);
    assert_eq!(right.legal().status(), LegalStatus::Filed);
    assert_eq!(
        right.id().as_str(),
        format!("cr_{}", hash(&right.canonical().unwrap()))
    );
    assert_eq!(
        right.legal().instrument().version.as_str(),
        right.id().as_str()
    );
    assert_eq!(right.events().len(), 1);
    assert_eq!(
        right.events()[0].date,
        DecisionDate::Expiry {
            last_service: d("2029-10-31")
        }
    );
    assert_eq!(right.legal().time().effective().end(), at("2029-11-01"));
    assert_eq!(
        get(right.body(), &["terms", "mdq", "amount", "token"]),
        &text("1200")
    );
    assert_eq!(
        get(right.body(), &["terms", "mdq", "basis"]),
        &text("ContractDay")
    );
    assert_eq!(get(right.body(), &["deliverability_envelope"]), &V::Null);
    let details = rows(get(right.body(), &["details"]));
    assert_eq!(details.len(), 2);
    let ids = details
        .iter()
        .map(|v| get(v, &["ff"]).as_str().unwrap())
        .collect::<BTreeSet<_>>();
    assert_eq!(ids, lines.iter().map(|l| l.detail.id().as_str()).collect());
    let proof = rows(get(right.body(), &["evidence"]));
    assert!(
        proof
            .iter()
            .all(|p| get(p, &["sha256"]) == &text(file.raw.sha256.to_hex())
                && get(p, &["root"]) == &text(file.raw.root)
                && get(p, &["run"]) == &text(file.raw.run))
    );
    lines.push(file.row(&r, 3, "West", "1800"));
    refuses(book.append(&lines, &BTreeMap::new(), &r.view()), 108);
    let mut second = Book::new();
    second.append(&lines, &BTreeMap::new(), &r.view()).unwrap();
    assert_eq!(second.snapshot(&cut(1), None, &r.view()).unwrap().len(), 2);
    lines[2].terms.path = lines[0].terms.path.clone();
    let mut conflict = Book::new();
    conflict
        .append(&lines, &BTreeMap::new(), &r.view())
        .unwrap();
    let group = conflict.snapshot(&cut(1), None, &r.view()).unwrap();
    assert_eq!(group.len(), 1);
    assert_eq!(get(group[0].body(), &["terms", "mdq"]), &unknown());
    assert_eq!(rows(get(group[0].body(), &["details"])).len(), 3);
}

#[test]
fn repeated_detail_joins_preserve_one_right_and_one_notice() {
    let index = File::index();
    let tariff = File::tariff();
    let reader = Reader::new(&[&index, &tariff]);
    let a = index.row(&reader, 1, "East", "1200");
    let b = index.row(&reader, 2, "East", "1200");
    let mut by_detail = BTreeMap::from([
        (
            a.detail.id().clone(),
            tariff.bind(&reader, &a, authority_terms()),
        ),
        (
            b.detail.id().clone(),
            tariff.bind(&reader, &b, authority_terms()),
        ),
    ]);
    let rows = [a, b];
    let mut book = Book::new();
    let digest = book.append(&rows, &by_detail, &reader.view()).unwrap();
    let data = book.snapshot(&cut(1), None, &reader.view()).unwrap();
    assert_eq!(data.len(), 1);
    assert_eq!(data[0].events().len(), 2);
    assert!(matches!(
        data[0].events()[0].date,
        DecisionDate::Expiry { .. }
    ));
    assert!(matches!(
        data[0].events()[1].date,
        DecisionDate::Rofr { .. }
    ));
    assert_eq!(
        get(data[0].body(), &["findings", "agreement", "admission"]),
        &text(tariff.admission.fingerprint().unwrap())
    );
    by_detail.remove(rows[1].detail.id()).unwrap();
    assert_eq!(
        book.append(&rows, &by_detail, &reader.view()).unwrap(),
        digest
    );
    let mut altered = authority_terms();
    altered.window.as_mut().unwrap().opens = d("2028-06-02");
    by_detail.insert(
        rows[1].detail.id().clone(),
        tariff.bind(&reader, &rows[1], altered),
    );
    refuses(book.append(&rows, &by_detail, &reader.view()), 103);
    assert_eq!(
        book.snapshot(&cut(1), None, &reader.view()).unwrap()[0].id(),
        data[0].id()
    );
}

#[test]
fn authority_requires_the_contract_issuer_and_material_admission() {
    let index = File::index();
    let tariff = File::tariff();
    let reader = Reader::new(&[&index, &tariff]);
    let row = index.row(&reader, 1, "East", "1200");
    let schedule = tariff.schedule(&reader);
    let terms = authority_terms();
    let bind = |issuer, admission: &FilingAdmission| {
        let mut spec = tariff.spec();
        spec.kind = LegalKind::ContractTerm;
        spec.issuer = issuer;
        spec.status = LegalStatus::Final {
            judicial_review_pending: false,
        };
        spec.payload = LegalPayload::right(
            key(row.terms.contract.as_str()),
            terms.commitment(&row, &schedule).unwrap(),
        )
        .unwrap();
        let fact = LegalFact::from_admitted_act(spec, &Label::public()).unwrap();
        Authority::bind(
            terms.clone(),
            &row,
            &schedule,
            &fact,
            admission,
            &cut(1),
            &reader.view(),
        )
    };
    refuses(
        bind(Issuer::Transporter(key("C000060")), &tariff.admission),
        222,
    );
    refuses(
        bind(
            Issuer::ContractParties(BTreeSet::from([key("other"), key("party")])),
            &tariff.admission,
        ),
        222,
    );
    refuses(bind(Issuer::Ferc, &index.admission), 344);
    assert!(bind(Issuer::Ferc, &tariff.admission).is_ok());
}

#[test]
fn rofr_without_clause_unknown() {
    let file = File::index();
    let tariff = File::tariff();
    let r = Reader::new(&[&file, &tariff]);
    let line = file.row(&r, 1, "East", "1200");
    let mut terms = authority_terms();
    terms.rofr_clause = None;
    let joins = tariff.bind(&r, &line, terms);
    for selection in [Joins::default(), joins] {
        let right = one(line.clone(), selection, &r).unwrap();
        assert_eq!(get(right.body(), &["findings", "rofr"]), &unknown());
        assert_eq!(get(right.body(), &["terms", "disposition"]), &unknown());
        assert_eq!(right.events().len(), 1);
        assert!(right.notice_authority().is_none());
    }
}

#[test]
fn negotiated_flag_not_recourse() {
    let f = File::index();
    let t = File::tariff();
    let r = Reader::new(&[&f, &t]);
    let mut row = f.row(&r, 1, "East", "1200");
    row.terms.negotiated = Some(true);
    let right = one(row.clone(), Joins::default(), &r).unwrap();
    let rate = get(right.body(), &["findings", "rate_basis"]);
    assert_eq!(get(rate, &["kind"]), &text("negotiated"));
    assert_eq!(get(rate, &["value_evidence"]), &text("Assumed"));
    assert_eq!(get(rate, &["value"]), &unknown());
    assert_eq!(get(rate, &["flag_ff"]), &text(row.detail.id().as_str()));
    let joins = t.bind(&r, &row, authority_terms());
    refuses(one(row, joins, &r), 103);
}

#[test]
fn missing_expiry_refuses_151() {
    let file = File::index();
    let r = Reader::new(&[&file]);
    let mut row = file.row(&r, 2, "West", "1200");
    row.terms.expiry = None;
    let mut book = Book::new();
    refuses(
        book.append(
            &[file.row(&r, 1, "East", "1200"), row],
            &BTreeMap::new(),
            &r.view(),
        ),
        151,
    );
    refuses(book.snapshot(&cut(1), None, &r.view()), 201);
}
#[test]
fn rofr_eligible_missing_window_refuses_151() {
    let file = File::index();
    let tariff = File::tariff();
    let r = Reader::new(&[&file, &tariff]);
    let row = file.row(&r, 1, "East", "1200");
    let mut terms = authority_terms();
    terms.window = None;
    let missing = tariff.bind(&r, &row, terms.clone());
    refuses(one(row.clone(), missing, &r), 151);
    terms.rate = None;
    let no_price = one(row.clone(), tariff.bind(&r, &row, terms), &r).unwrap();
    assert_eq!(get(no_price.body(), &["findings", "rofr"]), &unknown());
    assert_eq!(no_price.events().len(), 1);
    let right = one(row.clone(), tariff.bind(&r, &row, authority_terms()), &r).unwrap();
    assert_eq!(right.events().len(), 2);
    let event = &right.events()[1];
    assert_eq!(event.legal, right.notice_authority().unwrap().id());
    assert!(event.overlaps(d("2028-08-01"), d("2028-12-01")));
    assert!(!event.overlaps(d("2028-09-01"), d("2029-01-01")));
    assert!(!event.overlaps(d("2028-03-01"), d("2028-06-01")));
    let other = file.row(&r, 3, "West", "1800");
    refuses(
        one(other, tariff.bind(&r, &row, authority_terms()), &r),
        222,
    );
}

#[test]
fn inadmissible_term_refuses_729() {
    let f = File::index();
    let t = File::tariff();
    let r = Reader::new(&[&f, &t]);
    let row = f.row(&r, 1, "East", "1200");
    for bill in [true, false] {
        let mut selection = t.bind(&r, &row, authority_terms());
        let agreement = &mut selection.agreement.as_mut().unwrap().terms;
        if bill {
            agreement.minimum_bill = Some(clause("bill"))
        } else {
            agreement.minimum_take = Some(clause("take"))
        }
        refuses(agreement.grammar(JurisdictionalBasis::Part284), 729);
        refuses(one(row.clone(), selection, &r), 729);
    }
}

#[test]
fn grant_exceeded_refuses_344() {
    let f = File::index();
    let t = File::tariff();
    let r = Reader::new(&[&f, &t]);
    let row = f.row(&r, 1, "East", "1200");
    let joins = BTreeMap::from([(row.detail.id().clone(), t.bind(&r, &row, authority_terms()))]);
    let mut book = Book::new();
    book.append(std::slice::from_ref(&row), &joins, &r.view())
        .unwrap();
    let right = book
        .snapshot(&cut(1), None, &r.view())
        .unwrap()
        .pop()
        .unwrap();
    for source in [f.source, t.source] {
        for allowed in [BTreeSet::new(), BTreeSet::from([key("inventory")])] {
            let mut narrow = r.view().usage.clone();
            narrow.sources.get_mut(&source).unwrap().fields = allowed;
            let view = ViewContext {
                usage: &narrow,
                ..r.view()
            };
            refuses(
                Book::new().append(std::slice::from_ref(&row), &joins, &view),
                344,
            );
            refuses(book.snapshot(&cut(1), None, &view), 344);
            refuses(book.right(right.id(), &cut(1), &view), 344);
        }
    }
    let revoked = Reader::new(&[&f]);
    refuses(Book::new().append(&[row], &joins, &revoked.view()), 344);
    refuses(book.snapshot(&cut(1), None, &revoked.view()), 344);
    let alias = QueryCut::new(RuntimeId::parse("anc_other").unwrap(), 1, cut(1).at()).unwrap();
    for (query, expected) in [(cut(0), 208), (alias, 614)] {
        refuses(book.snapshot(&query, None, &r.view()), expected);
        refuses(book.snapshot(&query, None, &revoked.view()), 344);
        refuses(book.right(right.id(), &query, &revoked.view()), 344);
    }
    let err = book
        .right(right.id(), &cut(1), &revoked.view())
        .err()
        .unwrap();
    assert_eq!(err.to_string(), "firm FPLINE-REF-344 (Grant)");
    assert!(!err.to_string().contains(right.id().as_str()));
}

#[test]
fn mdq_as_capacity_refuses_103() {
    let f = File::index();
    let t = File::tariff();
    let design = File::new(Route::Design, 1, b"SEG-West forward 2100 Dth CLAUSE-day");
    let r = Reader::new(&[&f, &t, &design]);
    let limit = DesignLimit {
        segment: segment(),
        day: d("2026-11-01"),
        amount: daily("2100"),
        source: design.text(&r, "SEG-West", "forward.Dth.CLAUSE-day", "2100"),
    };
    let mut book = Book::new();
    for demand in [Measure::SystemCapacity, Measure::Throughput] {
        refuses(book.screen(demand, &limit, &cut(1), None, &r.view()), 103);
    }
    let lines = [
        f.row(&r, 1, "East", "1200"),
        f.row(&r, 2, "East", "1200"),
        f.row(&r, 3, "West", "1800"),
    ];
    let mut joins = BTreeMap::from([(
        lines[0].detail.id().clone(),
        t.bind(&r, &lines[0], authority_terms()),
    )]);
    book.append(&lines, &joins, &r.view()).unwrap();
    let inspect = |b: &Book| {
        b.screen(
            Measure::SegmentEntitlement,
            &limit,
            &cut(1),
            None,
            &r.view(),
        )
        .unwrap()
    };
    let partial = inspect(&book);
    assert_eq!(
        (
            partial.included.len(),
            partial.unresolved.len(),
            partial.exceeds
        ),
        (1, 1, None)
    );
    let mut single = Book::new();
    single.append(&lines[..2], &joins, &r.view()).unwrap();
    assert_eq!(inspect(&single).exceeds, Some(false));
    joins.insert(
        lines[2].detail.id().clone(),
        t.bind(&r, &lines[2], authority_terms()),
    );
    let mut full = Book::new();
    full.append(&lines, &joins, &r.view()).unwrap();
    let result = inspect(&full);
    assert_eq!(
        (
            result.included.len(),
            result.unresolved.len(),
            result.exceeds
        ),
        (2, 0, Some(true))
    );
    let mut altered = limit;
    altered.amount.amount = Amount::reported("2100", PostedUnit::Mcf).unwrap();
    refuses(
        full.screen(
            Measure::SegmentEntitlement,
            &altered,
            &cut(1),
            None,
            &r.view(),
        ),
        103,
    );
}

#[test]
fn revenue_is_population_evidence_not_a_contract_price() {
    let f = File::index();
    let filing = File::new(
        Route::Form2Page313,
        1,
        b"313 negotiated 300 discounted 100 total 1000",
    );
    let r = Reader::new(&[&f, &filing]);
    let input = |line: &str, cents: i128| {
        filing.cell(
            &r,
            line,
            "USD",
            &cents.to_string(),
            FilingValue::money(Money::new(Ccy::Usd, cents)),
        )
    };
    let revenue = Revenue313 {
        negotiated: input("negotiated", 300),
        discounted: input("discounted", 100),
        total: input("total", 1000),
    };
    let attach = |v: Revenue313| {
        one(
            f.row(&r, 1, "East", "1200"),
            Joins {
                revenue: Some(v),
                ..Joins::default()
            },
            &r,
        )
    };
    let row = attach(revenue.clone()).unwrap();
    let findings = get(row.body(), &["findings"]);
    assert_eq!(
        get(findings, &["page313", "negotiated", "share", "denominator"]),
        &text("10")
    );
    assert_eq!(
        get(findings, &["page313", "negotiated", "share", "numerator"]),
        &text("3")
    );
    assert_eq!(get(findings, &["rate_basis"]), &unknown());
    let mut mixed = revenue.clone();
    mixed.total = mixed.negotiated.clone();
    refuses(attach(mixed), 103);
    refuses(
        attach(Revenue313 {
            discounted: input("discounted", 701),
            ..revenue
        }),
        103,
    );
}

#[test]
fn keystone_cer_committed_seed() {
    let f = File::new(
        Route::CerOil,
        1,
        b"Committed,\"1.2300e1\",80\nUncommitted,3.25,15",
    );
    let r = Reader::new(&[&f]);
    let series = hash(b"synthetic series");
    let value = |series: Digest, row: &str, service: &str, field: &str, q: &str| {
        let line = OilVolume::locator(series, row).unwrap();
        OilVolume::reported(
            series,
            Month::new(2026, 10).unwrap(),
            row,
            f.text(&r, &line, "Service", service),
            f.text(&r, &line, field, q),
            &r.view(),
        )
    };
    let committed = value(series, "one", "Committed", CER_THROUGHPUT, "\"1.2300e1\"").unwrap();
    assert_eq!(committed.value(), Rational::new(123, 10).unwrap());
    let spot = value(series, "two", "Uncommitted", CER_THROUGHPUT, "3.25").unwrap();
    let tranche = CommittedTranche::new(committed.clone(), Some(spot), &r.view()).unwrap();
    let body = tranche.project(&cut(1), &r.view()).unwrap();
    assert_eq!(
        get(&body, &["jurisdictional_basis"]),
        &text("CrossBorderLiquids")
    );
    assert_eq!(
        get(&body, &["spot", "reported_daily_rate", "numerator"]),
        &text("13")
    );
    for field in [
        "term",
        "holder",
        "contract",
        "rate_basis",
        "rofr",
        "disposition",
    ] {
        assert_eq!(get(&body, &[field]), &unknown())
    }
    let missing = CommittedTranche::new(committed.clone(), None, &r.view())
        .unwrap()
        .project(&cut(1), &r.view())
        .unwrap();
    assert_eq!(get(&missing, &["spot"]), &unknown());
    refuses(tranche.project(&cut(1), &Reader::new(&[]).view()), 344);
    refuses(
        value(
            series,
            "one",
            "Committed",
            "Committed Capacity (1000 m3/d)",
            "80",
        ),
        103,
    );
    let other = value(hash(b"another point"), "three", "Spot", CER_THROUGHPUT, "5").unwrap();
    refuses(
        CommittedTranche::new(committed, Some(other), &r.view()),
        103,
    );
}

#[test]
fn route_identity_and_vintage_cut_are_explicit() {
    let f = File::index();
    let updated = File::new(Route::PostedIndex, 2, b"D 000427 1300");
    let r = Reader::new(&[&f, &updated]);
    let mut book = Book::new();
    let append = |b: &mut Book, file: &File, q: &str| {
        b.append(&[file.row(&r, 1, "East", q)], &BTreeMap::new(), &r.view())
    };
    Route::PostedIndex.check().unwrap();
    refuses(Route::Dataset34.check(), 342);
    refuses(Route::OperationalArchive.check(), 340);
    assert_eq!(Gap::Unresolved.refusal().code(), 340);
    refuses(book.snapshot(&cut(1), None, &r.view()), 201);
    append(&mut book, &f, "1200").unwrap();
    append(&mut book, &updated, "1300").unwrap();
    refuses(book.snapshot(&cut(2), None, &r.view()), 221);
    let old = book
        .snapshot(&cut(2), Some(Vintage::OriginallyFiled), &r.view())
        .unwrap()
        .pop()
        .unwrap();
    let newer = book
        .snapshot(&cut(2), Some(Vintage::LatestAtCut), &r.view())
        .unwrap()
        .pop()
        .unwrap();
    assert_ne!(old.id(), newer.id());
    assert_eq!(get(newer.body(), &["supersedes"]), &text(old.id().as_str()));
    assert!(
        newer
            .legal()
            .provenance()
            .legal_facts
            .contains(&old.legal().id())
    );
    refuses(book.right(newer.id(), &cut(1), &r.view()), 208);
    // A future source carries no information at the first cut. Its
    // absence from the old reader's grant cannot invalidate that cut.
    let original_only = Reader::new(&[&f]);
    let at_first = book.snapshot(&cut(1), None, &original_only.view()).unwrap();
    assert_eq!(at_first.len(), 1);
    assert_eq!(at_first[0].id(), old.id());
    refuses(book.snapshot(&cut(2), None, &original_only.view()), 344);
    let alias = QueryCut::new(RuntimeId::parse("anc_other").unwrap(), 1, cut(1).at()).unwrap();
    refuses(book.right(old.id(), &alias, &r.view()), 614);
    assert_eq!(
        book.right(old.id(), &cut(2), &r.view())
            .unwrap()
            .canonical()
            .unwrap(),
        old.canonical().unwrap()
    );
}

#[test]
fn randomized_editions_have_expiries_sources_and_immutable_history() {
    let mut state = 0xf17e_0138_0099_abcdu64;
    let mut draw = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    for i in 0..64 {
        let mut data = String::new();
        let mut values = Vec::new();
        for n in 1..=(2 + draw() % 7) {
            let q = (draw() % 10000).to_string();
            data.push_str(&format!("D 000427 {q}\n"));
            values.push((n as u32, (draw() % 3).to_string(), q));
        }
        let f = File::new(Route::PostedIndex, 1, data.as_bytes());
        let next = File::new(
            Route::PostedIndex,
            2,
            format!("revision {i}\n{data}").as_bytes(),
        );
        let r = Reader::new(&[&f, &next]);
        let lines = |src: &File| {
            values
                .iter()
                .map(|(n, p, q)| src.row(&r, *n, p, q))
                .collect::<Vec<_>>()
        };
        let mut batch = lines(&f);
        let mut book = Book::new();
        let empty = BTreeMap::new();
        refuses(book.append(&[], &empty, &r.view()), 201);
        let digest = book.append(&batch, &empty, &r.view()).unwrap();
        let old = book.snapshot(&cut(1), None, &r.view()).unwrap();
        assert_eq!(
            old.len(),
            values
                .iter()
                .map(|(_, p, _)| p)
                .collect::<BTreeSet<_>>()
                .len()
        );
        for row in &old {
            assert!(matches!(
                row.events(),
                [DecisionEvent {
                    date: DecisionDate::Expiry { .. },
                    ..
                }]
            ));
            assert!(
                rows(get(row.body(), &["evidence"]))
                    .iter()
                    .all(|f| get(f, &["ff"]).as_str().unwrap().starts_with("ff_"))
            );
        }
        for n in (1..batch.len()).rev() {
            batch.swap(n, draw() as usize % (n + 1));
        }
        assert_eq!(book.append(&batch, &empty, &r.view()).unwrap(), digest);
        book.append(&lines(&next), &empty, &r.view()).unwrap();
        for row in old {
            assert_eq!(
                row.canonical().unwrap(),
                book.right(row.id(), &cut(2), &r.view())
                    .unwrap()
                    .canonical()
                    .unwrap()
            );
        }
        let mut without_expiry = lines(&next);
        without_expiry[0].terms.expiry = None;
        refuses(Book::new().append(&without_expiry, &empty, &r.view()), 151);
    }
}
