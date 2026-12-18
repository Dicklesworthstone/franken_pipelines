//! Synthetic, nonposting fuel activity. Settle each tracker/boundary separately.
//! A replacement reverses the actual prior rounded legs before revaluation.
use super::{ENTITY, Result, V, obj};
use fpline_books::transport::{FuelDeferral, value_fuel};
use fpline_core::hash::hash;
use fpline_fa_bridge::parse_civil_date_strict;
use fpline_formats::testlog::{MAX_RECORD_BYTES, encode_sorted_json, parse_source_json};
use fpline_units::{
    Rational,
    rational::{format_rational, parse_rational_str},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Read,
};

fn quantity(v: &V) -> Result<Rational> {
    let text = v.as_str().ok_or("expected rational Dth or price")?;
    let q = parse_rational_str(text)?;
    if q.numerator() < 0 || format_rational(q) != text {
        return Err("expected nonnegative reduced quantity".into());
    }
    Ok(q)
}

fn total(v: &V) -> Result<Rational> {
    let V::Array(parts) = v else {
        return Err("expected meter readings".into());
    };
    if parts.is_empty() {
        return Err("missing meter readings".into());
    }
    let mut sum = Rational::ZERO;
    for part in parts {
        sum = sum.checked_add(quantity(part)?)?;
    }
    Ok(sum)
}

fn token(v: &V) -> Result<&str> {
    v.as_str()
        .filter(|s| (1..=48).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric()))
        .ok_or_else(|| "invalid simulation identifier".into())
}

pub(super) fn compile(input: impl Read) -> Result<V> {
    let mut bytes = Vec::new();
    input
        .take(MAX_RECORD_BYTES as u64 + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() > MAX_RECORD_BYTES {
        return Err("oversize fuel inputs".into());
    }
    let V::Array(rows) = parse_source_json(&bytes)? else {
        return Err("expected fuel sources".into());
    };
    if !(1..=512).contains(&rows.len()) {
        return Err("expected 1..512 tracker valuations".into());
    }
    let mut ordered = BTreeMap::new();
    let mut seen = BTreeSet::new();
    for row in &rows {
        if !matches!(row, V::Object(fields) if fields.len() == 8) {
            return Err("wrong fuel fields".into());
        }
        let id = token(row.get("id").ok_or("missing source")?)?;
        let date = row.get("date").and_then(V::as_str).ok_or("missing date")?;
        parse_civil_date_strict(date)?;
        if !seen.insert(id) {
            return Err("repeated source".into());
        }
        ordered.insert((date, id), row);
    }
    let mut positions = BTreeMap::new();
    let mut population = Vec::new();
    let mut legs = Vec::new();
    for ((date, id), row) in ordered {
        let tracker = token(row.get("tracker").ok_or("missing tracker")?)?;
        let boundary = token(row.get("boundary").ok_or("missing boundary")?)?;
        let field = |name: &str| row.get(name).ok_or("missing fuel field");
        let net = total(field("retained")?)?.checked_sub(total(field("eligible")?)?)?;
        let position = value_fuel(net, quantity(field("price")?)?).map_err(|_| "fuel valuation")?;
        let previous = positions.insert((&date[..7], tracker, boundary), (date, id, position));
        let mut post = |entry: &str, value: FuelDeferral, direction: i128| {
            if let Some((dr, cr, amount)) = value.posting() {
                for (account, sign) in [(dr, direction), (cr, -direction)] {
                    legs.push(V::Array(vec![
                        V::string(entry),
                        V::string(date),
                        V::string(account),
                        V::string(ENTITY),
                        V::string("USD"),
                        V::Number((amount.minor() * sign).to_string()),
                        V::string(tracker),
                        V::string(boundary),
                    ]));
                }
            }
        };
        match (previous, field("replaces")?) {
            (None, V::Null) => {}
            (Some((prior_date, prior_id, prior)), V::String(target))
                if prior_date < date && prior_id == target.as_str() =>
            {
                post(&format!("{id}-R"), prior, -1);
            }
            _ => return Err("missing, stale or cross-boundary replacement".into()),
        }
        post(id, position, 1);
        population.push(V::Array(vec![
            V::string(id),
            V::string(date),
            V::string(tracker),
            V::string(boundary),
            V::string(format_rational(net)),
            V::string(hash(&encode_sorted_json(row)?).to_hex()),
        ]));
    }
    Ok(obj([
        ("population", V::Array(population)),
        ("legs", V::Array(legs)),
    ]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aggregate_before_rounding_and_reverse_the_actual_rounded_amount() {
        let first = r#"{"id":"A1","tracker":"A","boundary":"X","date":"2026-03-01","retained":["1/2","1/2"],"eligible":["0"],"price":"1","replaces":null}"#;
        let other = first
            .replace("A1", "A2")
            .replace("\"X\"", "\"Y\"")
            .replace("[\"1/2\",\"1/2\"]", "[\"1/2\"]");
        let change = r#"{"id":"C","tracker":"A","boundary":"X","date":"2026-03-31","retained":["1/2"],"eligible":["2"],"price":"1","replaces":"A1"}"#;
        let run = |rows: &str| compile(rows.as_bytes());
        let packet = run(&format!("[{first},{other},{change}]")).unwrap();
        assert_eq!(packet, run(&format!("[{change},{other},{first}]")).unwrap());
        let Some(V::Array(legs)) = packet.get("legs") else {
            panic!("no legs")
        };
        let signed: Vec<_> = legs
            .iter()
            .map(|leg| {
                let V::Array(row) = leg else {
                    panic!("bad row")
                };
                row[5].clone()
            })
            .collect();
        assert_eq!(
            signed,
            [1, -1, -1, 1, 2, -2].map(|n| V::Number(n.to_string()))
        );
        for bad in [
            format!("[{first},{first}]"),
            format!("[{other},{change}]"),
            format!("[{change}]"),
            format!("[{first},{}]", change.replace("03-31", "04-01")),
            format!("[{}]", first.replace("03-01", "02-29")),
        ] {
            assert!(run(&bad).is_err());
        }
    }
}
