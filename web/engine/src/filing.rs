//! `fpline-xbrl`: the lossless filing reader, on one real Form 6 page 700.
use crate::{Answer, Args, Stop, json};
use fpline_units::{Rational, RoundingMode};
use fpline_xbrl::sha256::sha256_bytes;
use fpline_xbrl::taxonomy::{PinnedResource, PinnedTaxonomyPackage, TaxonomyLimits, TaxonomySet, package_manifest_sha256};
use fpline_xbrl::xbrl::{NumericToken, XbrlDocument, XbrlErrorKind, XbrlFact, XbrlPeriod, XbrlValue, decode_xbrl};

const ENTRY: &str = "https://eCollection.ferc.gov/taxonomy/form6/2025-04-01/form/form6/form-6_2025-04-01.xsd";
const SCHEMA: &[u8] = include_bytes!("../taxonomy/form6-page700-2025-04-01.xsd");
/// Page 700's cost-of-service components, lines 1 to 8, and the total the company filed on line 9.
const PARTS: [&str; 6] = [
    "OperatingAndMaintenanceExpenses",
    "DepreciationExpense",
    "AfudcDepreciationExpense",
    "AmortizationOfDeferredEarnings",
    "ReturnOnRateBase",
    "IncomeTaxAllowance",
];
const TOTAL: &str = "CostOfService";

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn amount(fact: &XbrlFact<'_>) -> Option<Rational> {
    let XbrlValue::Numeric(NumericToken::Finite { negative, coefficient, exponent }) = &fact.value else { return None };
    let digits: i128 = coefficient.parse().ok()?;
    let digits = if *negative { -digits } else { digits };
    if *exponent >= 0 {
        Some(Rational::from_integer(digits.checked_mul(10i128.checked_pow(u32::try_from(*exponent).ok()?)?)?))
    } else {
        Rational::from_decimal(digits, u8::try_from(-*exponent).ok()?).ok()
    }
}

/// Adds lines 1 to 8 for the year ending `year`-12-31 and compares them with line 9.
fn check(doc: &XbrlDocument<'_>, year: &str) -> Option<String> {
    let end = format!("{year}-12-31");
    let find = |name: &str| {
        doc.facts.iter().position(|f| {
            f.concept.local == name
                && f.context_index.is_some_and(|c| match &doc.contexts[c].period {
                    XbrlPeriod::Duration { end: e, .. } => e.lexical == end,
                    XbrlPeriod::Instant(at) => at.lexical == end,
                    XbrlPeriod::Forever => false,
                })
        })
    };
    let mut at = Vec::new();
    let mut sum = Rational::ZERO;
    for name in PARTS {
        let i = find(name)?;
        sum = sum.checked_add(amount(&doc.facts[i])?).ok()?;
        at.push(i.to_string());
    }
    let total = find(TOTAL)?;
    let gap = sum.checked_sub(amount(&doc.facts[total])?).ok()?;
    let cents = |v: Rational| v.round_scaled(2, RoundingMode::HalfEven).ok().map(|r| r.value.to_string());
    Some(json::object([
        ("year", json::text(year)),
        ("parts", json::array(at)),
        ("total", total.to_string()),
        ("sum_cents", cents(sum)?),
        ("gap_cents", cents(gap)?),
    ]))
}

/// Argument: the whole document, exactly as the page holds it. A refusal reads "byte offset|reason".
pub fn read(args: Args<'_>) -> Answer {
    let text = args.lines().join("\n");
    let resources = [PinnedResource { uri: ENTRY, bytes: SCHEMA, sha256: sha256_bytes(SCHEMA) }];
    let mut package = PinnedTaxonomyPackage {
        package_id: "ferc-form6-page700",
        version: "2025-04-01",
        entrypoint: ENTRY,
        resources: &resources,
        package_sha256: [0; 32],
    };
    package.package_sha256 = package_manifest_sha256(&package).map_err(|e| Stop::bad(format!("taxonomy: {e:?}")))?;
    let taxonomy = TaxonomySet::load(&[package], TaxonomyLimits::default()).map_err(|e| Stop::bad(format!("taxonomy: {e:?}")))?;
    let doc = decode_xbrl(text.as_bytes(), &taxonomy).map_err(|e| {
        Stop::refused(None, match &e.kind {
            XbrlErrorKind::MalformedXml(xml) => format!("{}|{:?}", e.offset, xml.kind),
            kind => format!("{}|{kind:?}", e.offset),
        })
    })?;
    let facts = doc.facts.iter().map(|f| {
        let period = f.context_index.map_or_else(String::new, |c| match &doc.contexts[c].period {
            XbrlPeriod::Duration { start, end } => format!("{} to {}", start.lexical, end.lexical),
            XbrlPeriod::Instant(at) => at.lexical.to_string(),
            XbrlPeriod::Forever => "forever".into(),
        });
        // The token is a slice of the document, so its address is its byte offset.
        let at = f.raw_lexical_token.as_ptr() as usize - text.as_ptr() as usize;
        json::object([
            ("concept", json::text(&f.concept.local)),
            ("raw", json::text(f.raw_lexical_token)),
            ("period", json::text(&period)),
            ("unit", json::text(f.unit_ref.as_deref().unwrap_or(""))),
            ("path", json::text(&f.locator.element_path)),
            ("from", f.locator.byte_range.start.to_string()),
            ("to", f.locator.byte_range.end.to_string()),
            ("at", at.to_string()),
        ])
    });
    Ok(json::object([
        ("sha256", json::text(&hex(&doc.document_sha256()[..]))),
        ("bytes", text.len().to_string()),
        ("contexts", doc.contexts.len().to_string()),
        ("units", doc.units.len().to_string()),
        ("facts", json::array(facts)),
        ("checks", json::array(["2025", "2024"].iter().filter_map(|y| check(&doc, y)))),
    ]))
}
