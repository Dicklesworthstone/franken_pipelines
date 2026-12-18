//! Read-only, agent-supplied base transport lines. The only price input
//! comes from a freshly authorized, source-backed movement calculation.
use crate::ceiling_inputs::{CeilingInput, ResolvedCeiling};
use fpline_claim::rate_basis::RateBasisKind;
use fpline_core::hash::hash;
use fpline_core::rate_basis::RateBasisInterval;
use fpline_envelope::{JsonValue as J, json};
use fpline_tariff::CeilingComparison;
use std::collections::{BTreeMap, BTreeSet};

mod component;
mod revenue;
mod settlement;
mod tickets;

type Map = BTreeMap<String, J>;
type Result<T> = std::result::Result<T, &'static str>;
const INVALID: &str =
    "Missing, extra or malformed invoice field. See $defs.invoice_batch in tariff.ceiling.run.";
const RANGE: &str = "Invoice quantity, charge or aggregate is outside the supported exact range.";
const SCALE: i128 = 100_000_000; // 1e6 microbarrels per barrel × 100 rate units per cent

fn fields<'a>(value: &'a J, keys: &[&str], extra: Option<&str>) -> Result<&'a Map> {
    let J::Object(map) = value else {
        return Err(INVALID);
    };
    if map.len() != keys.len() + usize::from(extra.is_some())
        || !keys
            .iter()
            .copied()
            .chain(extra)
            .all(|k| map.contains_key(k))
    {
        return Err(INVALID);
    }
    Ok(map)
}

fn string<'a>(row: &'a Map, key: &str) -> Result<&'a str> {
    row.get(key).and_then(J::as_str).ok_or(INVALID)
}

fn id<'a>(row: &'a Map, key: &str) -> Result<&'a str> {
    let s = string(row, key)?;
    if s.is_empty()
        || s.len() > 96
        || !s
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._:/-".contains(&b))
    {
        return Err(INVALID);
    }
    Ok(s)
}

fn seconds(row: &Map, key: &str) -> Result<i64> {
    let Some(J::Number(n)) = row.get(key) else {
        return Err(INVALID);
    };
    n.parse().map_err(|_| INVALID)
}

fn document(row: &Map) -> Result<&str> {
    document_hash(string(row, "document_sha256")?)
}

fn document_hash(sha: &str) -> Result<&str> {
    if sha.len() != 64
        || !sha
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
        || sha.bytes().all(|b| b == b'0')
    {
        return Err(INVALID);
    }
    Ok(sha)
}

fn interval(row: &Map, period: RateBasisInterval) -> Result<(i64, i64)> {
    let start = seconds(row, "from_unix_seconds")?;
    let end = seconds(row, "until_unix_seconds")?;
    if start < period.start_unix_seconds() || end > period.end_unix_seconds() || start >= end {
        return Err(
            "A line falls outside this movement's effective interval. Split at the tariff boundary.",
        );
    }
    Ok((start, end))
}

fn whole(digits: &str) -> Result<i128> {
    if digits.is_empty()
        || (digits.starts_with('0') && digits.len() > 1)
        || !digits.bytes().all(|b| b.is_ascii_digit())
    {
        return Err(INVALID);
    }
    digits.parse().map_err(|_| RANGE)
}

fn microbarrels(raw: &str) -> Result<i128> {
    register_volume(raw).and_then(|v| if v > 0 { Ok(v) } else { Err(RANGE) })
}

fn register_volume(raw: &str) -> Result<i128> {
    let (units, frac) = match raw.split_once('.') {
        Some((u, f)) if (1..=6).contains(&f.len()) && f.bytes().all(|b| b.is_ascii_digit()) => {
            (u, f)
        }
        Some(_) => return Err(INVALID),
        None => (raw, ""),
    };
    let fraction = format!("{frac:0<6}").parse::<i128>().map_err(|_| INVALID)?;
    whole(units)?
        .checked_mul(1_000_000)
        .and_then(|v| v.checked_add(fraction))
        .ok_or(RANGE)
}

#[derive(Default)]
struct Amounts {
    charged: i128,
    floor: i128,
    ceil: i128,
    above: i128,
    below: i128,
}

impl Amounts {
    fn compare(units: i128, quantity: i128, charged: i128) -> Result<Self> {
        // Allow either adjacent cent when the exact extension has a fraction.
        // Never manufacture an exception by rounding an aggregate first.
        let product = units.checked_mul(quantity).ok_or(RANGE)?;
        let floor = product / SCALE;
        let ceil = floor + i128::from(product % SCALE != 0);
        Ok(Self {
            charged,
            floor,
            ceil,
            above: (charged - ceil).max(0),
            below: (floor - charged).max(0),
        })
    }
    fn add(&mut self, line: &Self) -> Result<()> {
        self.charged = self.charged.checked_add(line.charged).ok_or(RANGE)?;
        self.floor = self.floor.checked_add(line.floor).ok_or(RANGE)?;
        self.ceil = self.ceil.checked_add(line.ceil).ok_or(RANGE)?;
        self.above = self.above.checked_add(line.above).ok_or(RANGE)?;
        self.below = self.below.checked_add(line.below).ok_or(RANGE)?;
        Ok(())
    }
    fn output(&self) -> Map {
        Map::from([
            (
                "base_transport_cents".into(),
                J::string(self.charged.to_string()),
            ),
            (
                "ceiling_floor_cents".into(),
                J::string(self.floor.to_string()),
            ),
            (
                "ceiling_ceil_cents".into(),
                J::string(self.ceil.to_string()),
            ),
            ("above_cents".into(), J::string(self.above.to_string())),
            ("below_cents".into(), J::string(self.below.to_string())),
        ])
    }
}

pub(super) fn screen(
    input: &CeilingInput,
    resolved: &ResolvedCeiling,
    evidence: &Map,
    batch: &J,
) -> Result<J> {
    let view = &resolved.view;
    let ceiling = view
        .calculation
        .as_ref()
        .and_then(|c| c.single_value().ok())
        .filter(|_| {
            view.basis == RateBasisKind::Index
                && view.comparison == CeilingComparison::WithinCeiling
        })
        .ok_or("A single resolved indexed ceiling is required for invoice screening.")?;
    // A grandfathered rate above the arithmetic ceiling can remain in force.
    // Comparison alone cannot establish which service was billed on that basis.
    if view
        .grandfathered_floor
        .as_ref()
        .is_some_and(|floor| floor.units() > ceiling.units())
    {
        return Err("A higher grandfathered floor needs a separate service review.");
    }
    let (version, reconcile) = match batch.get("schema").and_then(J::as_str) {
        Some("fpline.freight-invoices/1") => (1, false),
        Some("fpline.freight-invoices/2") => (2, true),
        Some("fpline.freight-invoices/3") => (3, batch.get("tickets").is_some()),
        Some("fpline.freight-invoices/4") => (4, true),
        Some("fpline.freight-invoices/5") => (5, true),
        _ => return Err(INVALID),
    };
    let mut keys = vec![
        "schema",
        "calculation_digest",
        "company_id",
        "movement_id",
        "index_year",
        "basis_id",
        "currency",
        "lines",
    ];
    if version >= 3 {
        keys.push("rate_reference");
    }
    if version >= 4 {
        keys.push("registers");
    }
    if version == 5 {
        keys.push("settlement");
    }
    let request = fields(batch, &keys, reconcile.then_some("tickets"))?;
    if string(request, "currency")? != "USD"
        || string(request, "basis_id")? != ceiling.basis().id().as_str()
        || [
            "calculation_digest",
            "company_id",
            "movement_id",
            "index_year",
        ]
        .iter()
        .any(|key| request.get(*key) != evidence.get(*key))
    {
        return Err(
            "Invoice batch does not match the authorized movement, year, carrier, basis, currency or calculation digest.",
        );
    }
    let Some(J::Array(lines)) = request.get("lines") else {
        return Err(INVALID);
    };
    if lines.is_empty() && version != 4 || lines.len() > 256 {
        return Err("Supply 1 to 256 base freight invoice lines.");
    }
    let mut seen = BTreeSet::new();
    let mut documents = BTreeMap::new();
    let mut invoices = BTreeMap::new();
    let mut ranked = Vec::with_capacity(lines.len());
    let mut totals = Amounts::default();
    let mut flagged = 0u64;
    let mut volume = 0i128;
    let period = view.movement.effective;
    let mut manifest = reconcile
        .then(|| tickets::Manifest::new(request, period))
        .transpose()?;
    let mut rate = request
        .get("rate_reference")
        .map(|pin| component::Screen::new(input, resolved, pin, ceiling.units(), reconcile))
        .transpose()?;
    let mut settlement = request
        .get("settlement")
        .map(|snapshot| {
            settlement::Screen::new(
                snapshot,
                request.get("registers").ok_or(INVALID)?,
                lines.len(),
                rate.as_ref().ok_or(INVALID)?.units(),
            )
        })
        .transpose()?;
    for item in lines {
        let row = fields(
            item,
            &[
                "invoice_id",
                "line_id",
                "document_sha256",
                "from_unix_seconds",
                "until_unix_seconds",
                "quantity_bbl",
                "base_transport_cents",
            ],
            reconcile.then_some("ticket_id"),
        )?;
        let invoice = id(row, "invoice_id")?;
        let line = id(row, "line_id")?;
        let sha = document(row)?;
        if !seen.insert((invoice, line))
            || documents.insert(invoice, sha).is_some_and(|s| s != sha)
            || invoices.insert(sha, invoice).is_some_and(|i| i != invoice)
        {
            return Err("Duplicate invoice line or conflicting invoice document identity.");
        }
        let service = interval(row, period)?;
        let quantity = microbarrels(string(row, "quantity_bbl")?)?;
        volume = volume.checked_add(quantity).ok_or(RANGE)?;
        let comparison = Amounts::compare(
            ceiling.units(),
            quantity,
            whole(string(row, "base_transport_cents")?)?,
        )?;
        totals.add(&comparison)?;
        let at_rate = rate
            .as_mut()
            .map(|screen| screen.line(invoice, line, quantity, &comparison))
            .transpose()?;
        if let Some(tickets) = &mut manifest {
            let ticket = id(row, "ticket_id")?;
            if let Some(screen) = &mut settlement {
                screen.line(ticket, (invoice, line), sha, quantity, comparison.charged)?;
            }
            tickets.bill(
                ticket,
                sha,
                service,
                quantity,
                &comparison,
                at_rate.as_ref(),
            )?;
        }
        let status = if comparison.above > 0 {
            flagged += 1;
            "above_ceiling"
        } else if comparison.below > 0 {
            "below_ceiling"
        } else if comparison.floor != comparison.ceil {
            "within_cent_rounding"
        } else {
            "at_ceiling"
        };
        let mut result = row.clone();
        result.extend(comparison.output());
        result.insert("status".into(), J::string(status));
        ranked.push((
            (std::cmp::Reverse(comparison.above), invoice, line),
            J::Object(result),
        ));
    }
    ranked.sort_unstable_by_key(|(order, _)| *order);
    let digest = hash(&json::encode(batch).map_err(|_| INVALID)?);
    let mut output = Map::from([
        (
            "schema".into(),
            J::string(format!("fpline.freight-screen/{version}")),
        ),
        ("batch_digest".into(), J::string(digest.to_hex())),
        (
            "calculation_digest".into(),
            J::string(string(evidence, "calculation_digest")?),
        ),
        ("invoice_source".into(), J::string("caller_unverified")),
        ("recovery_assessed".into(), J::Bool(false)),
        ("currency".into(), J::string("USD")),
        ("basis_id".into(), J::string(ceiling.basis().id().as_str())),
        (
            "ceiling_units_per_bbl".into(),
            J::string(ceiling.units().to_string()),
        ),
        ("line_count".into(), J::unsigned(lines.len() as u64)),
        ("invoice_count".into(), J::unsigned(documents.len() as u64)),
        ("above_count".into(), J::unsigned(flagged)),
        ("quantity_microbbl".into(), J::string(volume.to_string())),
        ("totals".into(), J::Object(totals.output())),
        (
            "lines".into(),
            J::Array(ranked.into_iter().map(|(_, row)| row).collect()),
        ),
    ]);
    let mut revenue = request
        .get("registers")
        .map(|controls| {
            revenue::Screen::new(
                controls,
                period,
                lines.len(),
                volume,
                totals.charged,
                rate.as_ref().ok_or(INVALID)?.units(),
            )
        })
        .transpose()?;
    if let Some(tickets) = manifest {
        output.insert(
            "ticket_screen".into(),
            tickets.finish(
                ceiling.units(),
                rate.as_mut(),
                revenue.as_mut(),
                settlement.as_mut(),
            )?,
        );
    }
    if let Some(screen) = revenue {
        output.insert("revenue_screen".into(), screen.finish()?);
    }
    if let Some(screen) = settlement {
        output.insert("settlement_screen".into(), screen.finish()?);
    }
    if let Some(screen) = rate {
        output.insert("rate_screen".into(), screen.finish());
    }
    Ok(J::Object(output))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fractional_barrels_and_rates_allow_only_the_two_neighboring_cents() {
        for rate in [0, 1, 97, 10_000, 14_184] {
            for qty in [1, 250_000, 1_000_000, 12_345_678, 1_000_000_000_000] {
                let exact = rate * qty;
                let mid = exact / SCALE;
                for paid in [(mid - 1).max(0), mid, mid + 1, mid + 2] {
                    let c = Amounts::compare(rate, qty, paid).unwrap();
                    assert!(c.floor * SCALE <= exact && exact <= c.ceil * SCALE);
                    assert!(c.ceil - c.floor <= 1);
                    assert_eq!(c.above, ((paid * SCALE - exact).max(0)) / SCALE);
                    assert_eq!(c.below, ((exact - paid * SCALE).max(0)) / SCALE);
                }
            }
        }
    }
    #[test]
    fn exact_inputs_and_totals_refuse_ambiguity_and_overflow() {
        assert_eq!(microbarrels("0.000001").unwrap(), 1);
        assert_eq!(microbarrels("2.5").unwrap(), 2_500_000);
        for invalid in [
            "",
            "0",
            "0001",
            "2.",
            ".2",
            "1.0000001",
            "-3",
            "1e2",
            " 5",
            "1,000",
            "3.4.5",
            "+2",
        ] {
            assert!(microbarrels(invalid).is_err(), "{invalid}");
        }
        assert!(Amounts::compare(i128::MAX, 2, 0).is_err());
        let mut totals = Amounts::compare(1, 1, i128::MAX).unwrap();
        assert!(totals.add(&Amounts::compare(1, 1, 1).unwrap()).is_err());
    }
}
