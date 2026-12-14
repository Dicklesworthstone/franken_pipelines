use super::*;
use fpline_claim::{FilingDimensionValue, ScopeId};
use fpline_core::hash::hash;
use fpline_ratebase::census::{CensusPins, FiledDth, Page520Filing, run_page520};
use fpline_time::Instant;

#[test]
fn exact_term_selection_pages_cases_without_shrinking_the_complete_population() {
    let cut = Instant::from_unix_seconds(100);
    let source = |name: &str| SourceSha256::parse_hex(&hash(name.as_bytes()).to_hex()).unwrap();
    let filings: Vec<_> = ["C000118", "C000626"]
        .into_iter()
        .map(|cid| {
            let cell = |n, role| FiledDth::Value {
                dth: Rational::from_integer(n),
                fact: hash(format!("{cid}-{role}").as_bytes()),
            };
            Page520Filing {
                key: CensusKey {
                    cid: ScopeId::parse(cid).unwrap(),
                    year: 2025,
                    system: FilingDimensionValue::Typed("main".into()),
                },
                filing_id: ScopeId::parse(&format!("filing-{cid}")).unwrap(),
                published: Instant::from_unix_seconds(90),
                source: source(cid),
                total_or_default_member: false,
                receipts_16: cell(1, "receipts"),
                deliveries_30: cell(1, "deliveries"),
                lauf_32: cell(0, "lauf"),
                filed_total_34: cell(1, "total"),
            }
        })
        .collect();
    let census = run_page520(
        &filings,
        cut,
        CensusPins {
            snapshot: source("snapshot"),
            linkbase: source("linkbase"),
            tolerance_row: source("tolerance"),
        },
    )
    .unwrap();
    let complete = retention::ledger(&census, &BTreeMap::new()).unwrap();
    let mut selected_term = complete.clone();
    selected_term
        .rows
        .retain(|key, _| key.cid.as_str() == "C000626");
    let page = Page {
        cid: None,
        year: None,
        offset: 0,
        limit: 1,
        snapshot: None,
        older: false,
    };
    let data = page
        .data_from_population(&selected_term, &complete, &Supplements::default())
        .unwrap();
    let retained_used = &data["retained_used"];
    let population = retained_used.get("population").unwrap();
    assert_eq!(population.get("complete"), Some(&count(2)));
    assert_eq!(population.get("filers"), Some(&count(2)));
    assert_eq!(population.get("unsupported"), Some(&count(2)));
    let JsonValue::Array(annual) = retained_used.get("annual_population").unwrap() else {
        panic!("annual population");
    };
    assert_eq!(annual.len(), 1);
    assert_eq!(annual[0].get("counts"), Some(population));
    let JsonValue::Array(cases) = retained_used.get("cases_in_page").unwrap() else {
        panic!("case page");
    };
    assert_eq!(cases.len(), 1);
    assert_eq!(
        cases[0].get("key").unwrap().get("cid"),
        Some(&text("C000626"))
    );
    assert_eq!(
        retained_used.get("known_answer_qualified"),
        Some(&JsonValue::Bool(false))
    );
    assert_eq!(retained_used.get("stage_witness"), Some(&text("withheld")));
    let whole = page.data(&complete, &Supplements::default()).unwrap();
    assert_eq!(whole["retained_used"].get("population"), Some(population));
    assert_eq!(
        whole["retained_used"].get("annual_population"),
        retained_used.get("annual_population")
    );
}
