//! The source has two heavy service rows and a light distractor. Capacity
//! columns intentionally disagree with throughput. All values are synthetic.
use super::*;
use cer_common as c;
use fpline_claim::{
    DisclosureForm, DisclosurePolicy, EntitlementAccess, EntitlementGrant, FilingRespondent,
    Issuer, Recipient, Restriction, RightsGrant, SourceUse, ViewContext,
};
use fpline_firm::{CER_OIL_FIELD, FilingScope, Raw};
use fpline_harvest::cer::*;
use fpline_object::RawProvenance;
use fpline_service::firm::LiquidsSelection;
use fpline_time::{Month, TimeInterval};
pub const CSV: &[u8] = include_bytes!("../../../../fixtures/wp15/keystone_committed_design.csv");

fn reader(capture: &CerCapture) -> c::Disclosure {
    let mut reader = c::Disclosure::new(&[]);
    let fields = BTreeSet::from([id(CER_OIL_SERIES_FIELD)]);
    let validity = TimeInterval::new(c::at(-1), c::at(200)).unwrap();
    for (idx, source) in capture
        .admission
        .restrictions
        .rights
        .sources()
        .iter()
        .copied()
        .enumerate()
    {
        reader.usage.sources.insert(
            source,
            SourceUse {
                fields: fields.clone(),
                ..SourceUse::default()
            },
        );
        reader.grants.push(RightsGrant {
            id: id(&format!("fixture-grant-{idx}")),
            source,
            world: c::world(),
            recipients: BTreeSet::from([Recipient::Principal(id("reader"))]),
            purposes: BTreeSet::from([id("analysis")]),
            venues: BTreeSet::from([reader.usage.venue.clone()]),
            forms: BTreeSet::from([DisclosureForm::TypedValue, DisclosureForm::FreeText]),
            fields: fields.clone(),
            byte_objects: BTreeSet::new(),
            reconstruction_inputs: BTreeSet::new(),
            required_conditions: BTreeSet::new(),
            validity,
        });
    }
    let grant = EntitlementGrant {
        id: id("internal-review"),
        principal: id("reader"),
        world: c::world(),
        compartments: Label::new([Restriction::Internal]).unwrap(),
        purposes: BTreeSet::from([id("analysis")]),
        access: EntitlementAccess::Content,
        validity,
    };
    reader.policy = DisclosurePolicy::new(
        2,
        vec![(c::world(), Label::public())],
        vec![grant],
        reader.grants.clone(),
    )
    .unwrap();
    reader
}

pub fn run(cas: &mut CasStore) -> Check<Trace> {
    let mut log = Trace::default();
    let start = Timer::now();
    assert_eq!(CER_OIL_SERIES_FIELD, CER_OIL_FIELD);
    let capture = c::capture(CSV, 1, 0);
    let object = cas
        .put_raw_object(
            CSV,
            RawProvenance {
                source_key: capture.source_key.clone(),
                parser_id: CER_OIL_PARSER_ID.into(),
                parser_version: "1".into(),
                locator: "design://s03/monthly".into(),
                retrieved_at_utc: "2027-01-15T08:00:00Z".into(),
            },
        )
        .unwrap();
    let (manifest, data) = cas.get_verified(object.root)?;
    assert_eq!(manifest.provenance.as_ref(), Some(&object.provenance));
    let header = std::str::from_utf8(&data).unwrap().lines().next().unwrap();
    let schema = CerOilSchema::new(
        id("synthetic.oil"),
        c::sha(b"synthetic CER schema evidence"),
        header.split(',').map(str::to_owned).collect(),
        CerMonthlyDateConvention::MonthStart,
    )
    .unwrap();
    let snapshot = CerOilSnapshot::parse(&data, schema, capture.clone()).unwrap();
    assert_eq!(snapshot.rows().len(), 3);
    let keys = snapshot
        .rows()
        .iter()
        .filter(|r| r.key.product.as_deref() == Some("Heavy"))
        .map(|r| r.key.clone())
        .collect::<BTreeSet<_>>();
    assert_eq!(keys.len(), 2);
    let committed = keys
        .iter()
        .find(|k| k.service.as_deref() == Some("Committed"))
        .unwrap();
    let history = CerOilHistory::new(vec![snapshot]).unwrap();
    let cut = c::cut(1, 50);
    let disclosure = reader(&capture);
    let view = disclosure.context();
    let Projected::Visible(series) =
        history.project_series(&keys, &cut, &Label::public(), &view)?
    else {
        return Err("series must be visible at this cut".into());
    };
    let series = series?;
    log.observe("capture", series.rows().len(), start);
    log.snapshot = Some(series.fingerprint());
    let start = Timer::now();
    let scope = FilingScope::new(
        c::world(),
        id("SYS-LIQ-1"),
        FilingRespondent::Opid(99001),
        "2026-10-01".parse().unwrap(),
        digest("design system association"),
    )
    .unwrap();
    let raw = Raw {
        sha256: capture.source_sha256,
        root: object.root,
        run: series.fingerprint(),
    };
    let filing = filings::filing(
        &scope,
        Issuer::Cer,
        raw,
        &capture.admission,
        c::at(0),
        "cer.oil",
    );
    let selection = LiquidsSelection {
        scope,
        series: &series,
        committed_key: committed,
        month: Month::new(2026, 10).unwrap(),
        root: object.root,
        filing: &filing,
        vintage: FilingVintage::OriginallyFiled,
    };
    let tranche = selection.tranche(cas, &view).unwrap();
    let projected = tranche.project(&cut, &view).unwrap();
    for (name, n, d) in [("committed", "123", "10"), ("spot", "13", "4")] {
        let item = projected.get(name).unwrap();
        let rate = item.get("reported_daily_rate").unwrap();
        assert_eq!(rate.get("numerator").unwrap().as_str(), Some(n));
        assert_eq!(rate.get("denominator").unwrap().as_str(), Some(d));
        for field in ["service", "throughput"] {
            log.fact(
                item.get(field)
                    .unwrap()
                    .get("ff")
                    .unwrap()
                    .as_str()
                    .unwrap(),
            );
        }
    }
    for field in [
        "holder",
        "contract",
        "term",
        "disposition",
        "rate_basis",
        "rofr",
    ] {
        assert_eq!(
            projected.get(field).unwrap().get("state").unwrap().as_str(),
            Some("unknown")
        );
    }
    assert_eq!(
        projected.get("jurisdictional_basis").unwrap().as_str(),
        Some("CrossBorderLiquids")
    );
    assert_eq!(log.facts.len(), 4);
    log.observe("join", log.facts.len(), start);
    let start = Timer::now();
    let mut missing = view.usage.clone();
    missing.sources.values_mut().next().unwrap().fields.clear();
    let denied = ViewContext {
        usage: &missing,
        ..view
    };
    let error = tranche.project(&cut, &denied).unwrap_err();
    assert_eq!(error, Error::Grant);
    assert!(matches!(selection.tranche(cas, &denied), Err(Error::Grant)));
    log.observe("field", usize::from(error.code()), start);
    let start = Timer::now();
    let replay = selection
        .tranche(cas, &view)
        .unwrap()
        .project(&cut, &view)
        .unwrap();
    assert_eq!(
        encode_sorted(&replay).unwrap(),
        encode_sorted(&projected).unwrap()
    );
    log.observe("replay", series.rows().len(), start);
    let mut mismatched = selection;
    mismatched.root = cas.put_bytes(b"different").unwrap().0.root;
    assert!(matches!(mismatched.tranche(cas, &view), Err(Error::Replay)));
    Ok(log)
}
