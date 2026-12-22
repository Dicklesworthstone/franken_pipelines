//! Exercise real admitted rights as well as the arithmetic at the bounds.
use super::ingest::{array, field, get};
use super::*;
use crate::tests::fixture::*;
use fpline_core::hash::sha256_bytes;

fn n(v: i128) -> Rational {
    Rational::from_integer(v)
}
fn val<'a>(mut v: &'a V, keys: &[&str]) -> &'a V {
    for k in keys {
        v = get(v, k).unwrap();
    }
    v
}
fn ratio_of(v: &V) -> Rational {
    Rational::new(
        field(v, "numerator").unwrap().parse().unwrap(),
        field(v, "denominator").unwrap().parse().unwrap(),
    )
    .unwrap()
}
fn builder(file: &File, digest: Digest) -> Builder {
    Builder::new(
        &world(),
        "C000516",
        file.scope.quarter(),
        &file.known,
        digest,
    )
    .unwrap()
}
fn push(b: &mut Builder, right: &RightView) -> Result<()> {
    b.push(
        right.id().as_str(),
        &right.legal().id().to_string(),
        &right.canonical()?,
    )
}
fn fold(file: &File, digest: Digest, rights: &[RightView]) -> Result<Ladder> {
    let mut b = builder(file, digest);
    for right in rights {
        push(&mut b, right)?;
    }
    b.finish()
}
fn ladder_for(file: &File, r: &Reader, lines: &[IndexLine]) -> Result<Ladder> {
    let mut book = Book::new();
    let digest = book.append(lines, &BTreeMap::new(), &r.view())?;
    fold(file, digest, &book.snapshot(&file.known, None, &r.view())?)
}

#[test]
fn exact_weighted_term_unknown_flags_zero_and_overflow() {
    let mut t = Totals::new();
    assert_eq!(t.warcl(), Err(Error::Unavailable));
    t.add(n(100), n(2), RateBasis::Maximum, Some(true)).unwrap();
    t.add(n(300), n(6), RateBasis::Negotiated, Some(false))
        .unwrap();
    assert_eq!(t.warcl().unwrap(), n(5));
    assert_eq!(
        ratio(t.negotiated.yes, t.mdq).unwrap(),
        Rational::new(3, 4).unwrap()
    );
    assert_eq!(
        ratio(t.affiliate.yes, t.mdq).unwrap(),
        Rational::new(1, 4).unwrap()
    );
    t.add(n(0), n(7), RateBasis::Unknown, None).unwrap();
    assert_eq!(t.warcl().unwrap(), n(5));
    t.add(n(1), n(5), RateBasis::Unknown, None).unwrap();
    for flags in [t.affiliate, t.negotiated] {
        let v = flags.value(t.mdq).unwrap();
        assert_eq!(get(&v, "share").unwrap(), &V::Null);
        assert_eq!(ratio_of(get(&v, "unknown_path_mdq").unwrap()), n(1));
    }
    assert_eq!(
        t.add(n(-1), n(4), RateBasis::Unknown, None),
        Err(Error::Support)
    );
    assert_eq!(
        Totals::new().add(n(i128::MAX), n(2), RateBasis::Unknown, None),
        Err(Error::Support)
    );
    assert_eq!(remaining(d("2026-01-01"), d("2025-12-31")).unwrap(), ZERO);
}

#[test]
fn actual_rights_permutation_split_rejection_and_no_double_count_of_points() {
    let file = File::new(
        Route::PostedIndex,
        1,
        b"D 000427 100\nD 000427 300\nD 000427 70\nD 000427 30\nD 000427 90",
    );
    let r = Reader::new(&[&file]);
    let path = |i, qty| {
        let mut row = file.row(&r, i, if i == 2 { "West" } else { "East" }, qty);
        row.terms.negotiated = Some(i == 2);
        row.terms.holder.affiliate = Some(i != 2);
        row.terms.expiry = Some(if i == 2 {
            d("2032-10-01")
        } else {
            d("2028-10-01")
        });
        row
    };
    let a = ladder_for(&file, &r, &[path(1, "100"), path(2, "300")]).unwrap();
    let b = ladder_for(&file, &r, &[path(2, "300"), path(1, "100")]).unwrap();
    assert_eq!(bytes(a.value()).unwrap(), bytes(b.value()).unwrap());
    let mut book = Book::new();
    let digest = book
        .append(
            &[path(3, "70"), path(2, "300"), path(4, "30")],
            &BTreeMap::new(),
            &r.view(),
        )
        .unwrap();
    let mut rights = book.snapshot(&file.known, None, &r.view()).unwrap();
    assert_eq!(rights.len(), 2);
    let split = fold(&file, digest, &rights).unwrap();
    rights.reverse();
    let permuted = fold(&file, digest, &rights).unwrap();
    assert_eq!(pin(split.value()).unwrap(), pin(permuted.value()).unwrap());
    assert_eq!((a.warcl, a.path_mdq), (split.warcl, n(400)));
    assert_eq!(split.path_mdq, n(400));
    let expected = Rational::new((731 + 3 * 2192) * 4, 4 * 1461).unwrap();
    assert_eq!(a.warcl, expected);
    assert_eq!(split.rows, 3);
    let human = split.summary(&split.compare(None).unwrap());
    for value in [
        "400 Dth/d contracted path MDQ",
        "75.00% negotiated",
        "25.00% affiliate",
        "2028  100 Dth/d",
        "2032  300 Dth/d",
        "Parent comparison unavailable",
    ] {
        assert!(human.contains(value), "missing {value} in {human}");
    }
    assert!(!human.to_lowercase().contains("capacity"));
    assert_eq!(val(split.value(), &["totals", "contracts"]), &count(1));
    for (key, expected) in [("negotiated", 3), ("affiliate", 1)] {
        let share = |l: &Ladder| ratio_of(val(l.value(), &["totals", key, "share"]));
        assert_eq!(share(&a), Rational::new(expected, 4).unwrap());
        assert_eq!(share(&a), share(&split));
    }
    let buckets = array(split.value(), "by_expiry").unwrap();
    assert_eq!(buckets.len(), 2);
    for (v, year, mdq, basis, paths) in [
        (&buckets[0], 2028, 100, "non_negotiated_unspecified", 2),
        (&buckets[1], 2032, 300, "negotiated", 1),
    ] {
        assert_eq!(get(v, "year").unwrap(), &count(year));
        assert_eq!(ratio_of(get(v, "path_mdq").unwrap()), n(mdq));
        let rate = &array(v, "rates").unwrap()[0];
        assert_eq!(field(rate, "basis").unwrap(), basis);
        assert_eq!(array(rate, "citations").unwrap().len(), paths);
        assert_eq!(
            array(rate, "citations").unwrap(),
            array(v, "citations").unwrap()
        );
    }
    let mut omitted = path(5, "90");
    omitted.terms.expiry = None;
    let ff = omitted.detail.id().clone();
    let error = Book::new()
        .append(&[omitted], &BTreeMap::new(), &r.view())
        .unwrap_err();
    assert_eq!(error, Error::Orphan);
    let mut partial = builder(&file, digest);
    partial.rejected(&ff, error).unwrap();
    for right in &rights {
        push(&mut partial, right).unwrap();
    }
    let partial = partial.finish().unwrap();
    assert!(!partial.complete);
    assert_eq!(
        (partial.warcl, partial.path_mdq),
        (split.warcl, split.path_mdq)
    );
    let excluded = val(partial.value(), &["unknown_end"]);
    assert_eq!(get(excluded, "count").unwrap(), &count(1));
    let [V::Number(at)] = array(excluded, "citations").unwrap() else {
        panic!("missing excluded row")
    };
    let row = &array(partial.value(), "evidence").unwrap()[at.parse::<usize>().unwrap()];
    assert_eq!(field(row, "ff").unwrap(), ff.as_str());
    assert_eq!(get(row, "refusal").unwrap(), &count(151));
    assert_eq!(field(row, "role").unwrap(), "unknown_end");
    let (doc, selection, pins) = parent("4.5");
    let reference = Disclosure::extract(&doc, &selection, pins).unwrap();
    undecidable(&partial, Some(&reference), "incomplete_ladder");
}

#[test]
fn verify_complete_snapshot_and_agree_on_the_quantity_basis() {
    let file = File::index();
    let r = Reader::new(&[&file]);
    let line = || file.row(&r, 1, "East", "1200");
    let other = || file.row(&r, 3, "West", "1800");
    let mut book = Book::new();
    let digest = book
        .append(&[line(), other()], &BTreeMap::new(), &r.view())
        .unwrap();
    let rights = book.snapshot(&file.known, None, &r.view()).unwrap();
    assert_eq!(fold(&file, digest, &rights[..1]).err(), Some(Error::Replay));
    assert_eq!(
        fold(&file, hash(b"substituted snapshot"), &rights).err(),
        Some(Error::Replay)
    );
    let mut b = builder(&file, digest);
    for right in &rights {
        push(&mut b, right).unwrap();
    }
    assert_eq!(push(&mut b, &rights[0]), Err(Error::Replay));
    assert_eq!(b.finish().err(), Some(Error::Replay));
    let mut b = builder(&file, digest);
    let body = rights[1].canonical().unwrap();
    assert_eq!(
        b.push(
            rights[0].id().as_str(),
            &rights[0].legal().id().to_string(),
            &body
        ),
        Err(Error::Replay)
    );
    let mut mixed = other();
    mixed.terms.mdq.as_mut().unwrap().clause = clause("other");
    assert_eq!(
        ladder_for(&file, &r, &[line(), mixed]).err(),
        Some(Error::Support)
    );
    let mut mixed = other();
    mixed.terms.mdq.as_mut().unwrap().amount = Amount::reported("1800", PostedUnit::Mcf).unwrap();
    assert_eq!(
        ladder_for(&file, &r, &[line(), mixed]).err(),
        Some(Error::Support)
    );
    let mut unknown = other();
    unknown.terms.mdq = None;
    let shown = ladder_for(&file, &r, &[line(), unknown]).unwrap();
    assert!(!shown.complete);
    assert_eq!((shown.path_mdq, shown.rows), (n(1200), 1));
    assert!(
        array(shown.value(), "evidence")
            .unwrap()
            .iter()
            .any(|e| field(e, "role") == Ok("unknown_mdq"))
    );
    assert_eq!(
        val(shown.value(), &["totals", "negotiated", "share"]),
        &V::Null
    );
}

#[test]
fn only_the_selected_vintage_contributes() {
    let file = File::index();
    let corrected = File::new(Route::PostedIndex, 2, b"D 000427 1300");
    let r = Reader::new(&[&file, &corrected]);
    let mut book = Book::new();
    let original = book
        .append(
            &[file.row(&r, 1, "East", "1200")],
            &BTreeMap::new(),
            &r.view(),
        )
        .unwrap();
    let newer = book
        .append(
            &[corrected.row(&r, 1, "East", "1300")],
            &BTreeMap::new(),
            &r.view(),
        )
        .unwrap();
    assert_eq!(
        book.snapshot(&cut(2), None, &r.view()).err(),
        Some(Error::Vintage)
    );
    let at = |policy| book.snapshot(&cut(2), Some(policy), &r.view()).unwrap();
    let initial = fold(&file, original, &at(Vintage::OriginallyFiled)).unwrap();
    let amended = fold(&corrected, newer, &at(Vintage::LatestAtCut)).unwrap();
    assert_eq!((initial.path_mdq, amended.path_mdq), (n(1200), n(1300)));
    assert!(initial.original() && !amended.original());
    assert_ne!(pin(initial.value()).unwrap(), pin(amended.value()).unwrap());
    assert_eq!(
        fold(&file, original, &at(Vintage::LatestAtCut)).err(),
        Some(Error::Replay)
    );
}

#[test]
fn segment_guard_counts_roots_on_the_matching_edition() {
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
    let rows = [
        f.row(&r, 1, "East", "1200"),
        f.row(&r, 2, "East", "1200"),
        f.row(&r, 3, "West", "1800"),
    ];
    let mut books = Vec::new();
    for (size, over, mdq) in [(2, false, 2400), (3, true, 4200)] {
        let mut book = Book::new();
        let joins = [0, 2]
            .into_iter()
            .filter(|i| *i < size)
            .map(|i| {
                (
                    rows[i].detail.id().clone(),
                    t.bind(&r, &rows[i], authority_terms()),
                )
            })
            .collect();
        let digest = book.append(&rows[..size], &joins, &r.view()).unwrap();
        let l = fold(
            &f,
            digest,
            &book.snapshot(&f.known, None, &r.view()).unwrap(),
        )
        .unwrap();
        assert_eq!(l.path_mdq, n(mdq));
        let screen = l
            .screen_segment(&book, &limit, &f.known, None, &r.view())
            .unwrap();
        assert_eq!(screen.exceeds, Some(over));
        assert_eq!(screen.included.len(), size - 1);
        assert_eq!(screen.limit_ff, *limit.source.id());
        books.push((book, l));
    }
    assert_eq!(
        books[0]
            .1
            .screen_segment(&books[1].0, &limit, &f.known, None, &r.view()),
        Err(Error::Vintage)
    );
}

fn parent(years: &str) -> (Vec<u8>, ParentSelection, ParentProvenance) {
    let prefix = "Design filing, SYS-GAS-1 C000516, 2026Q4 on October 1. MDQ-weighted term ";
    let doc = format!("{prefix}{years} years.\nIncludes evergreen extensions.").into_bytes();
    let end = prefix.len() + years.len();
    let sha256 = SourceSha256::parse_hex(&Digest::from_bytes(sha256_bytes(&doc)).to_hex()).unwrap();
    let review = ParentSelection {
        document: sha256,
        filing: key("design-2026Q4"),
        entities: BTreeSet::from([key("C000516")]),
        system: Some(key("SYS-GAS-1")),
        period_end: d("2026-12-31"),
        measured_at: d("2026-10-01"),
        mdq_weighted: true,
        statement: 0..end + 7,
        years: prefix.len()..end,
        explanation: None,
    };
    let pins = ParentProvenance {
        sha256,
        receipt: hash(b"design receipt"),
        terms: hash(b"design terms"),
        admission: hash(b"design admission"),
    };
    (doc, review, pins)
}
fn undecidable(l: &Ladder, reference: Option<&Disclosure>, reason: &str) {
    let value = l.compare(reference).unwrap();
    assert_eq!(field(&value, "reason").unwrap(), reason);
    assert_eq!(field(&value, "status").unwrap(), "undecidable");
    assert_eq!(get(&value, "denominator").unwrap(), &count(0));
    for k in ["delta_years", "within_1_5", "over_3_unexplained"] {
        assert_eq!(get(&value, k).unwrap(), &V::Null);
    }
}
fn four_years() -> Ladder {
    let file = File::index();
    let r = Reader::new(&[&file]);
    let mut row = file.row(&r, 1, "East", "1200");
    row.terms.expiry = Some(d("2030-10-01"));
    let l = ladder_for(&file, &r, &[row]).unwrap();
    assert_eq!(l.warcl, n(4));
    l
}

#[test]
fn exact_parent_boundaries_and_cited_explanations_are_records_only() {
    let l = four_years();
    for (term, within, unexplained, why) in [
        ("4", true, false, false),
        ("2.50", true, false, false),
        ("5.5001", false, false, false),
        ("1.00", false, false, false),
        ("7.0001", false, true, false),
        ("0.9", false, false, true),
    ] {
        let (doc, mut selection, pins) = parent(term);
        if why {
            selection.explanation = Some((
                Explanation::EvergreenTreatment,
                selection.statement.end + 1..doc.len(),
            ));
        }
        let reviewed = ParentSelection::parse(&selection.canonical().unwrap()).unwrap();
        assert_eq!(reviewed, selection);
        let p = Disclosure::extract(&doc, &reviewed, pins).unwrap();
        let c = l.compare(Some(&p)).unwrap();
        assert_eq!(field(&c, "class").unwrap(), "record");
        assert_eq!(field(&c, "gating_from").unwrap(), "M4");
        assert_eq!(field(&c, "status").unwrap(), "compared");
        assert_eq!(get(&c, "denominator").unwrap(), &count(1));
        let raw = n(4).checked_sub(decimal(term).unwrap()).unwrap();
        let expected = Rational::new(raw.numerator().abs(), raw.denominator()).unwrap();
        assert_eq!(ratio_of(get(&c, "delta_years").unwrap()), expected);
        assert_eq!(get(&c, "within_1_5").unwrap(), &V::Bool(within));
        assert_eq!(
            get(&c, "over_3_unexplained").unwrap(),
            &V::Bool(unexplained)
        );
        assert_eq!(
            val(&c, &["disclosure", "explanation_evidence"]) != &V::Null,
            why
        );
        assert_eq!(
            val(&c, &["disclosure", "review", "document"]),
            &text(pins.sha256.to_hex())
        );
        assert_eq!(
            field(&c, "ladder_digest").unwrap(),
            pin(l.value()).unwrap().to_hex()
        );
        assert_eq!(
            pin(&c).unwrap(),
            pin(&l.compare(Some(&p)).unwrap()).unwrap()
        );
    }
}

#[test]
fn disclosure_requires_the_complete_token_correct_document_and_comparable_scope() {
    let l = four_years();
    undecidable(&l, None, "disclosure_unavailable");
    let (doc, review, pins) = parent("14.25");
    assert_eq!(
        Disclosure::extract(&doc[1..], &review, pins).err(),
        Some(Error::Replay)
    );
    let mut changed = review.clone();
    changed.years.start += 1;
    assert_eq!(
        Disclosure::extract(&doc, &changed, pins).err(),
        Some(Error::Support)
    );
    changed = review.clone();
    changed.years.end -= 1;
    assert_eq!(
        Disclosure::extract(&doc, &changed, pins).err(),
        Some(Error::Support)
    );
    changed = review.clone();
    changed.statement.end = changed.years.start;
    assert_eq!(
        Disclosure::extract(&doc, &changed, pins).err(),
        Some(Error::Support)
    );
    changed = review.clone();
    changed.explanation = Some((Explanation::EarlyTermination, changed.years.clone()));
    assert_eq!(
        Disclosure::extract(&doc, &changed, pins).err(),
        Some(Error::Support)
    );
    for (i, reason) in [
        "entity_scope",
        "entity_scope",
        "entity_scope",
        "reporting_period",
        "reporting_period",
        "weighting",
    ]
    .into_iter()
    .enumerate()
    {
        let mut changed = review.clone();
        match i {
            0 => changed.system = None,
            1 => changed.system = Some(key("SYS-GAS-2")),
            2 => {
                changed.entities.insert(key("C000060"));
            }
            3 => changed.period_end = d("2026-09-30"),
            4 => changed.measured_at = d("2026-12-31"),
            _ => changed.mdq_weighted = false,
        }
        let p = Disclosure::extract(&doc, &changed, pins).unwrap();
        undecidable(&l, Some(&p), reason);
    }
}

#[test]
fn ka_cap_02_historical_cells_preserve_the_unrounded_moments() {
    // The local export reader independently checks all original rows. This
    // test runs the retained privacy-preserving sums through the real fold.
    let csv = include_str!("../../../../fixtures/wp15/ka_cap_02_2025q2.csv");
    assert_eq!(
        hash(csv.as_bytes()).to_hex(),
        "8de822151543b33e24ea4fda18234a8d1a29b025613f8386b090c46e56db8b0d"
    );
    let mut totals = Totals::new();
    let mut count = 0_u32;
    let mut years = BTreeMap::<i32, Bucket>::new();
    for (i, line) in csv.lines().skip(1).enumerate() {
        let cells = line.split(',').collect::<Vec<_>>();
        let [end, neg, aff, num, mdq] = cells.as_slice() else {
            panic!("KA-CAP-02 cell width")
        };
        count += num.parse::<u32>().unwrap();
        let rate = match *neg {
            "Y" => RateBasis::Negotiated,
            "N" => RateBasis::NonNegotiated,
            _ => panic!("bad negotiated indicator"),
        };
        assert!(matches!(*aff, "Y" | "N"));
        let amount = decimal(mdq).unwrap();
        years
            .entry(d(end).year())
            .or_default()
            .add(i, rate, amount)
            .unwrap();
        totals
            .add(
                amount,
                remaining(d("2025-04-01"), d(end)).unwrap(),
                rate,
                Some(*aff == "Y"),
            )
            .unwrap();
    }
    assert_eq!(count, 176);
    // Independently grouped by bd141_nbpl.annual_reference on the
    // original export, before the daily-cell projection. No cliff-share
    // estimate participates in this commitment.
    let mut annual = String::new();
    assert_eq!(years.len(), 17);
    for (year, bucket) in years {
        let neg = bucket
            .rates
            .get(&RateBasis::Negotiated)
            .map_or(ZERO, |n| n.mdq);
        annual.push_str(&format!(
            "{year},{},{}\n",
            format_rational(bucket.all.mdq),
            format_rational(neg)
        ));
    }
    assert_eq!(
        hash(annual.as_bytes()).to_hex(),
        "532dd8608cee03e8b6d7b94cbbacf76ea49de49cdf4ef6491cba15511d419dbf"
    );
    assert_eq!(totals.mdq, n(4_851_750));
    assert_eq!(totals.negotiated.yes, n(470_189));
    assert_eq!(totals.affiliate.yes, n(733_121));
    assert_eq!(
        totals.weighted_years,
        Rational::new(7_852_056_630 * 4, 1461).unwrap()
    );
    let rounded = |v: Rational| v.round_scaled(2, RoundingMode::HalfEven).unwrap().value;
    assert_eq!(rounded(totals.warcl().unwrap()), 443);
    assert_eq!(
        rounded(ratio(totals.negotiated.yes, totals.mdq).unwrap()),
        10
    );
    assert_eq!(
        rounded(ratio(totals.affiliate.yes, totals.mdq).unwrap()),
        15
    );
}
