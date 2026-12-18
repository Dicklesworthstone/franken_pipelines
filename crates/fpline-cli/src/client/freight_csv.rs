//! Turn three explicitly named, SHA-256 pinned exports into the same invoice
//! request the daemon already validates. No path comes from file contents.
use super::{JsonValue as J, json, read_bounded_regular_file};
use fpline_runtime::storage::OsDurableFs;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

type Map = BTreeMap<String, J>;
type Result<T> = std::result::Result<T, &'static str>;
const BAD: &str = "invalid freight CSV controls or column mapping";
const MALFORMED: &str = "invalid freight CSV structure or size";
const AMOUNT: &str = "expected nonnegative decimal USD with at most two places";
const CONTROLS: &str = "--freight-controls-file";
const TICKETS: &str = "--freight-tickets-csv";
const LINES: &str = "--freight-lines-csv";
const PAYABLES: &str = "--freight-payables-csv";
pub(super) const OPTIONS: [&str; 4] = [CONTROLS, TICKETS, LINES, PAYABLES];

const TICKET_FIELDS: &[&str] = &[
    "ticket_id",
    "company_id",
    "movement_id",
    "basis_id",
    "document_sha256",
    "from_unix_seconds",
    "until_unix_seconds",
    "quantity_bbl",
];
const LINE_FIELDS: &[&str] = &[
    "ticket_id",
    "invoice_id",
    "line_id",
    "document_sha256",
    "from_unix_seconds",
    "until_unix_seconds",
    "quantity_bbl",
    "base_transport_cents",
];
const AP_FIELDS: &[&str] = &[
    "allocation_id",
    "invoice_id",
    "line_id",
    "document_sha256",
    "paid_cents",
    "refunded_cents",
    "credited_cents",
    "open_cents",
];

fn object(value: Option<&J>) -> Result<&Map> {
    match value {
        Some(J::Object(m)) => Ok(m),
        _ => Err(BAD),
    }
}

fn exact(row: &Map, keys: &[&str]) -> Result<()> {
    if row.len() != keys.len() || keys.iter().any(|k| !row.contains_key(*k)) {
        return Err(BAD);
    }
    Ok(())
}

// CSV delimiters are structural only outside a quoted cell. An optional BOM
// is consumed here, after hashing. A trailing record terminator adds no row.
fn records(bytes: &[u8]) -> Result<Vec<Vec<String>>> {
    let text = std::str::from_utf8(bytes).map_err(|_| MALFORMED)?;
    if text.contains('\0') {
        return Err(MALFORMED);
    }
    let mut chars = text
        .strip_prefix('\u{feff}')
        .unwrap_or(text)
        .chars()
        .peekable();
    let mut rows = Vec::new();
    while chars.peek().is_some() {
        if rows.len() >= 257 {
            return Err(MALFORMED);
        }
        let mut row = Vec::new();
        loop {
            if row.len() >= 256 {
                return Err(MALFORMED);
            }
            let mut field = String::new();
            if chars.next_if_eq(&'"').is_some() {
                loop {
                    match chars.next().ok_or(MALFORMED)? {
                        '"' if chars.next_if_eq(&'"').is_some() => field.push('"'),
                        '"' => break,
                        c => field.push(c),
                    }
                }
            } else {
                while let Some(c) = chars.next_if(|c| !matches!(c, ',' | '\r' | '\n' | '"')) {
                    field.push(c);
                }
            }
            row.push(field);
            match chars.next() {
                None | Some('\n') => break,
                Some('\r') if chars.next_if_eq(&'\n').is_some() => break,
                Some(',') => (),
                _ => return Err(MALFORMED),
            }
        }
        rows.push(row);
    }
    Ok(rows)
}

fn cents(raw: &str) -> Result<String> {
    let (major, minor) = match raw.split_once('.') {
        None => (raw, ""),
        Some((m, f)) if (1..=2).contains(&f.len()) && f.bytes().all(|c| c.is_ascii_digit()) => {
            (m, f)
        }
        _ => return Err(AMOUNT),
    };
    let mut digits = String::new();
    for (i, part) in major.split(',').enumerate() {
        if part.is_empty()
            || !part.bytes().all(|c| c.is_ascii_digit())
            || (i == 0 && major.contains(',') && part.len() > 3)
            || (i > 0 && part.len() != 3)
        {
            return Err(AMOUNT);
        }
        digits.push_str(part);
    }
    // Monetary leading zeroes are harmless. IDs are never parsed as numbers.
    let value = format!("{digits}{minor:0<2}")
        .parse::<i128>()
        .map_err(|_| AMOUNT)?;
    Ok(value.to_string())
}

fn project(bytes: &[u8], mapping: &Map, fields: &[&str]) -> Result<Vec<J>> {
    let rows = records(bytes)?;
    let (header, rows) = rows.split_first().ok_or(MALFORMED)?;
    let mut names = BTreeMap::new();
    for (index, name) in header.iter().enumerate() {
        if name.is_empty()
            || name.trim() != name
            || name.chars().any(char::is_control)
            || names.insert(name.as_str(), index).is_some()
        {
            return Err(MALFORMED);
        }
    }
    if mapping.len() != fields.len() {
        return Err(BAD);
    }
    let mut projection = Vec::new();
    let mut used = BTreeSet::new();
    for &key in fields {
        let (label, dollars) = if let Some(value) = mapping.get(key) {
            (value, false)
        } else {
            let name = key.strip_suffix("_cents").ok_or(BAD)?;
            (mapping.get(&format!("{name}_usd")).ok_or(BAD)?, true)
        };
        let index = *names.get(label.as_str().ok_or(BAD)?).ok_or(BAD)?;
        if !used.insert(index) {
            return Err(BAD);
        }
        projection.push((key, index, dollars));
    }
    rows.iter()
        .map(|row| {
            if row.len() != header.len() {
                return Err(MALFORMED);
            }
            let mut out = Map::new();
            for &(key, index, dollars) in &projection {
                let raw = &row[index];
                if raw.is_empty() || raw.trim() != raw || raw.chars().any(char::is_control) {
                    return Err(MALFORMED);
                }
                let value = if dollars {
                    J::string(cents(raw)?)
                } else if key.ends_with("_unix_seconds") {
                    let n = raw.parse::<i64>().map_err(|_| MALFORMED)?;
                    if n.to_string() != *raw {
                        return Err(MALFORMED);
                    }
                    J::Number(raw.clone())
                } else {
                    J::string(raw)
                };
                out.insert(key.into(), value);
            }
            Ok(J::Object(out))
        })
        .collect()
}

pub(super) fn load(paths: &BTreeMap<&str, &str>) -> Result<String> {
    let path = |key: &str| paths.get(key).copied().map(Path::new).ok_or(BAD);
    let bytes = read_bounded_regular_file(path(CONTROLS)?, json::MAX_BYTES).map_err(|_| BAD)?;
    let J::Object(mut batch) = json::parse(&bytes).map_err(|_| BAD)? else {
        return Err(BAD);
    };
    let payable = match batch.get("schema").and_then(J::as_str) {
        Some("fpline.freight-invoices/4") => false,
        Some("fpline.freight-invoices/5") => true,
        _ => return Err(BAD),
    };
    if payable != paths.contains_key(PAYABLES) {
        return Err(BAD);
    }
    let mut required = vec![
        "schema",
        "calculation_digest",
        "company_id",
        "movement_id",
        "index_year",
        "currency",
        "basis_id",
        "registers",
        "rate_reference",
        "csv_columns",
    ];
    if payable {
        required.push("settlement");
    }
    exact(&batch, &required)?;
    exact(
        object(batch.get("rate_reference"))?,
        &["selection_digest", "schedule", "component"],
    )?;
    let columns = batch.remove("csv_columns").ok_or(BAD)?;
    let columns = object(Some(&columns))?;
    if columns.len() != if payable { 3 } else { 2 } {
        return Err(BAD);
    }
    let registers = object(batch.get("registers"))?;
    exact(
        registers,
        &[
            "from_unix_seconds",
            "until_unix_seconds",
            "ticket_register_sha256",
            "invoice_register_sha256",
            "ticket_count",
            "ticket_quantity_bbl",
            "line_count",
            "billed_quantity_bbl",
            "base_transport_cents",
        ],
    )?;
    let read = |option: &str, table: &str, pin: Option<&J>, keys: &[&str]| {
        let sha = pin.and_then(J::as_str).ok_or(BAD)?;
        let data = OsDurableFs::new()
            .read_sha256_pinned(path(option)?, json::MAX_BYTES, sha)
            .map_err(|_| "unreadable freight export or SHA-256 mismatch")?;
        project(&data, object(columns.get(table))?, keys)
    };
    let tickets = read(
        TICKETS,
        "tickets",
        registers.get("ticket_register_sha256"),
        TICKET_FIELDS,
    )?;
    let lines = read(
        LINES,
        "lines",
        registers.get("invoice_register_sha256"),
        LINE_FIELDS,
    )?;
    if tickets.is_empty() || (payable && lines.is_empty()) {
        return Err(MALFORMED);
    }
    if payable {
        let Some(J::Object(ap)) = batch.get_mut("settlement") else {
            return Err(BAD);
        };
        exact(
            ap,
            &[
                "statement_sha256",
                "as_of_unix_seconds",
                "allocation_count",
                "paid_cents",
                "refunded_cents",
                "credited_cents",
                "open_cents",
            ],
        )?;
        let allocations = read(
            PAYABLES,
            "allocations",
            ap.get("statement_sha256"),
            AP_FIELDS,
        )?;
        if allocations.len() != lines.len() {
            return Err(MALFORMED);
        }
        ap.insert("allocations".into(), J::Array(allocations));
    }
    batch.insert("tickets".into(), J::Array(tickets));
    batch.insert("lines".into(), J::Array(lines));
    let raw = json::encode_object(&batch).map_err(|_| MALFORMED)?;
    String::from_utf8(raw).map_err(|_| MALFORMED)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounded_file_requires_the_exact_published_pin_and_length_limit() {
        let fs = OsDurableFs::new();
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .join("fixtures/cas/raw-filing.bin");
        let raw = include_bytes!("../../../../fixtures/cas/raw-filing.bin");
        let pin = include_str!("../../../../fixtures/cas/raw-filing.bin.sha256")
            .split_whitespace()
            .next()
            .unwrap();
        let verified = fs.read_sha256_pinned(&path, raw.len(), pin).unwrap();
        assert_eq!(verified, raw.as_slice());
        assert!(fs.read_sha256_pinned(&path, raw.len() - 1, pin).is_err());
        assert!(
            fs.read_sha256_pinned(&path, raw.len(), &"0".repeat(64))
                .is_err()
        );
    }

    #[test]
    fn quoted_reordered_columns_preserve_identity_and_keep_unselected_fields_local() {
        let columns = Map::from([
            ("invoice_id".into(), J::string("Invoice")),
            ("base_transport_usd".into(), J::string("Base, USD")),
            ("from_unix_seconds".into(), J::string("Start")),
        ]);
        let fields = ["invoice_id", "base_transport_cents", "from_unix_seconds"];
        for newline in ["\r\n", "\n"] {
            for bom in ["", "\u{feff}"] {
                for end in ["", newline] {
                    let input = format!(
                        "{bom}Start,\"Base, USD\",Note,Invoice{newline}123,\"1,500,000.01\",\"private \"\"memo\"\"{newline}2\",00001{end}"
                    );
                    let out = project(input.as_bytes(), &columns, &fields).unwrap();
                    assert_eq!(
                        out,
                        vec![J::Object(Map::from([
                            ("invoice_id".into(), J::string("00001")),
                            ("base_transport_cents".into(), J::string("150000001")),
                            ("from_unix_seconds".into(), J::Number("123".into())),
                        ]))]
                    );
                }
            }
        }
    }

    #[test]
    fn decimal_money_is_exact_or_rejected() {
        for value in 0..=10_000 {
            let raw = format!("{}.{:02}", value / 100, value % 100);
            assert_eq!(cents(&raw).unwrap(), value.to_string());
        }
        assert_eq!(cents("0.1").unwrap(), "10");
        assert_eq!(cents("9007199254740993").unwrap(), "900719925474099300");
        for invalid in [
            "",
            "12.",
            "+10",
            "-0.01",
            " 1",
            "1e4",
            ".12",
            "3.001",
            "1,23.45",
            "1,0000",
            "10,000,00",
            "12.1.2",
            "=1+1",
            "$1.00",
            "NaN",
            "170141183460469231731687303715884105728",
        ] {
            assert!(cents(invalid).is_err(), "{invalid}");
        }
    }

    #[test]
    fn invalid_or_ambiguous_input_never_yields_partial_rows() {
        let fields = ["invoice_id", "base_transport_cents"];
        let mut columns = Map::from([
            ("invoice_id".into(), J::string("I")),
            ("base_transport_usd".into(), J::string("F")),
        ]);
        for raw in [
            "",
            "I,I,F\nx,x,1",
            "I,F\nx,1\n\n",
            "I,F\nx,1\nY",
            "I,F\nx,1,",
            "I,F\rX,1",
            "I,F\nx,1\nx,\"2",
            "I,F\nx,\"1\"a",
            "I,F\n,3",
            "I, F\nx,1",
            "I,F\nx\",2",
            "I,F\n\0,1",
            "I,F\nx,0.011",
            "I,F\nx, 1",
        ] {
            assert!(
                project(raw.as_bytes(), &columns, &fields).is_err(),
                "{raw:?}"
            );
        }
        assert!(records(b"I,F\nx,\xff").is_err());
        assert!(records(",".repeat(256).as_bytes()).is_err());
        let limit = format!("I,F\n{}", "1,0.01\n".repeat(256));
        assert_eq!(
            project(limit.as_bytes(), &columns, &fields).unwrap().len(),
            256
        );
        assert!(project(format!("{limit}x,2").as_bytes(), &columns, &fields).is_err());
        columns.insert("base_transport_usd".into(), J::string("I"));
        assert!(project(b"I,F\n1,4", &columns, &fields).is_err());
        columns.insert("base_transport_cents".into(), J::string("F"));
        assert!(project(b"I,F\n1,4", &columns, &fields).is_err());
    }
}
