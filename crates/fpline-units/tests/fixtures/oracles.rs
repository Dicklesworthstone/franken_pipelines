//! Tests read both the expected numbers and their citation from the pinned Fraction oracle.
use std::{collections::BTreeMap, str::FromStr, sync::LazyLock};

use fpline_core::hash::sha256_bytes;
use fpline_units::{Digest, ExactQty, Kind, Rational, formats::json};

pub const BYTES: &[u8] = include_bytes!("independent-oracles.json");
const SHA256: &str = "af44c0130f399668c6ffc5fe9918be20e9cd36aced242efeaaa69f2a5860bcdb";

#[derive(Debug)]
pub struct Oracle {
    pub exact: Rational,
    pub mantissa: i128,
    pub scale: u8,
}

impl Oracle {
    pub fn assert_quantity<K: Kind>(&self, actual: &ExactQty<K>) {
        assert_eq!(
            (actual.mantissa(), actual.scale()),
            (self.mantissa, self.scale),
        );
    }
}

static CASES: LazyLock<BTreeMap<String, Oracle>> = LazyLock::new(|| {
    check_pin(BYTES).expect("independent oracle pin");
    parse(BYTES).expect("independent oracle cases")
});

#[track_caller]
pub fn oracle(id: &str) -> &'static Oracle {
    CASES.get(id).expect("independent oracle case")
}

pub fn source_digest() -> Digest {
    static DIGEST: LazyLock<Digest> = LazyLock::new(|| {
        LazyLock::force(&CASES);
        fpline_core::hash::hash(BYTES)
    });
    *DIGEST
}

pub fn check_pin(bytes: &[u8]) -> Result<(), String> {
    let digest = Digest::from_bytes(sha256_bytes(bytes)).to_hex();
    if digest != SHA256 {
        return Err(format!(
            "independent oracle SHA-256: expected {SHA256}, got {digest}"
        ));
    }
    Ok(())
}

pub fn parse(bytes: &[u8]) -> Result<BTreeMap<String, Oracle>, String> {
    let doc = json::parse(bytes).map_err(|error| error.to_string())?;
    if doc.get("schema") != Some(&json::Value::unsigned(1))
        || doc.get("bead").and_then(json::Value::as_str) != Some("BD-014")
    {
        return Err("expected BD-014 independent oracle schema 1".into());
    }
    let Some(json::Value::Array(rows)) = doc.get("cases") else {
        return Err("missing independent oracle cases".into());
    };
    let mut cases = BTreeMap::new();
    for row in rows {
        let id = required_string(row, "id")?;
        let exact = row
            .get("exact")
            .ok_or_else(|| format!("{id}: missing exact result"))?;
        let rounded = row
            .get("rounded")
            .ok_or_else(|| format!("{id}: missing rounded result"))?;
        let Some(json::Value::Number(scale)) = rounded.get("scale") else {
            return Err(format!("{id}: missing numeric rounding scale"));
        };
        if required_string(rounded, "mode")? != "HalfEven" {
            return Err(format!("{id}: expected HalfEven rounding"));
        }
        let oracle = Oracle {
            exact: Rational::new(integer(exact, "numerator")?, integer(exact, "denominator")?)
                .map_err(|error| format!("{id}: {error}"))?,
            mantissa: integer(rounded, "mantissa")?,
            scale: scale
                .parse()
                .map_err(|_| format!("{id}: invalid rounding scale"))?,
        };
        if cases.insert(id.to_owned(), oracle).is_some() {
            return Err(format!("duplicate independent oracle {id}"));
        }
    }
    Ok(cases)
}

fn required_string<'a>(row: &'a json::Value, field: &str) -> Result<&'a str, String> {
    row.get(field)
        .and_then(json::Value::as_str)
        .ok_or_else(|| format!("missing oracle string field {field}"))
}

fn integer<T: FromStr>(row: &json::Value, field: &str) -> Result<T, String> {
    required_string(row, field)?
        .parse()
        .map_err(|_| format!("invalid oracle integer {field}"))
}
