//! Independent synthetic source and expected panels, never generated from a
//! candidate Kahn result. Symmetric equally spaced growth has median and both
//! trimmed means exactly zero. PPI endpoints below were evaluated separately
//! as (1 - expected_pp / 100)^5 and rounded to 18 decimal places.
use super::*;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Fault {
    None,
    ExpectedCid,
    ExpectedWeight,
    ExpectedAnswer,
    PpiAnswerDrift,
    MapMismatch,
    UnknownPublication,
    PublicationAfterCut,
    PercentileRange,
    MissingGrowth,
}

fn coord(sheet: &str, cell: impl Into<String>) -> JsonValue {
    JsonValue::Array(vec![JsonValue::string(sheet), JsonValue::string(cell.into())])
}
fn located(kind: &str, sheet: &str, cell: impl Into<String>, value: impl Into<String>) -> JsonValue {
    object([
        ("kind", JsonValue::string(kind)), ("sheet", JsonValue::string(sheet)),
        ("cell", JsonValue::string(cell.into())), ("value", JsonValue::string(value.into())),
    ])
}
fn fixed4(numerator: i128) -> String {
    let magnitude = numerator.unsigned_abs();
    format!("{}{}.{:04}", if numerator < 0 { "-" } else { "" }, magnitude / 10000, magnitude % 10000)
}
fn encode(value: JsonValue) -> Vec<u8> {
    let mut bytes = json::encode(&value).unwrap(); bytes.push(b'\n'); bytes
}

pub(super) fn bytes(review: Workpaper, fault: Fault) -> Vec<Vec<u8>> {
    let count = review.counts().0;
    let (ppi_end, answer_numerator, answer_raw, answer_sheet, answer_cell, lower, upper) = match review {
        Workpaper::Nopr => (1_073_219_506_756_702_603_i128,
            -1_423_294_048_624_i128, "-1.423294048624", "Exhibit 1", "C11", "-0.078", "0.078"),
        Workpaper::Final => (1_027_701_203_322_288_308_i128,
            -547_985_307_557_i128, "-0.547985307557", "Exh1", "D12", "-0.0776", "0.0776"),
    };
    // A changed source and independently declared endpoint can agree exactly
    // while still failing the fixed published target below display precision.
    let ppi_end = ppi_end + if fault == Fault::PpiAnswerDrift { 50_000_000_000 } else { 0 };
    let ppi_raw = format!("{}.{:018}", ppi_end / 1_000_000_000_000_000_000,
        ppi_end % 1_000_000_000_000_000_000);
    let workbook = format!("Synthetic {} workbook source for service regressions only. The admitted map and extracted cells describe the independent symmetric panel; these bytes are not an official XLSX and carry no physical-workbook qualification.\n", oracle_name(review)).into_bytes();
    let mut mapped = Vec::new();
    let mut extracted = Vec::new();
    for index in 0..count {
        let row = index + 2;
        let end_cost = 2001 + 2 * index as i128 - count as i128;
        let coordinates = [
            ("cid", "A"), ("base_cost", "B"), ("end_cost", "C"),
            ("base_barrel_miles", "D"), ("end_barrel_miles", "E"),
        ];
        let mut map = BTreeMap::new();
        for (role, column) in coordinates { map.insert(role.to_owned(), coord("Data", format!("{column}{row}"))); }
        if fault == Fault::MapMismatch && index == 0 {
            map.insert("base_cost".into(), coord("Data", "B999"));
        }
        let mut values = BTreeMap::from([
            ("cid".into(), located("text", "Data", format!("A{row}"), format!("C{index:06}"))),
            ("base_cost".into(), located("number", "Data", format!("B{row}"), "2000")),
            ("end_cost".into(), located("number", "Data", format!("C{row}"), end_cost.to_string())),
            ("base_barrel_miles".into(), located("number", "Data", format!("D{row}"), "1")),
            ("end_barrel_miles".into(), located("number", "Data", format!("E{row}"), "1")),
        ]);
        if fault != Fault::MissingGrowth {
            map.insert("growth".into(), coord("Data", format!("F{row}")));
            values.insert("growth".into(), located("number", "Data", format!("F{row}"),
                fixed4((1 + 2 * index as i128 - count as i128) * 5)));
        }
        mapped.push(JsonValue::Object(map));
        extracted.push(JsonValue::Object(values));
    }
    let kept = 20..count - 20;
    let mapping = encode(object([
        ("schema", JsonValue::string("fpline.rm26-cell-map/1")),
        ("accession", JsonValue::string(review.accession())),
        ("source_sha256", JsonValue::string(sha(&workbook).to_hex())),
        ("eligible", JsonValue::Array(mapped)),
        ("retained", JsonValue::Array(kept.clone().map(|index| coord("Retained", format!("A{}", index - 18))).collect())),
        ("ppi_base", coord("Index", "B2")), ("ppi_end", coord("Index", "C2")),
        ("ppi_series", coord("Index", "A2")),
        ("quantile_lower", coord("Summary", "B2")), ("quantile_upper", coord("Summary", "B3")),
        ("answer_unit", JsonValue::string("percentage_points")),
        ("admission", object([
            ("vintage", JsonValue::string(format!("synthetic-{}-1", oracle_name(review)))),
            ("publication", match fault {
                Fault::UnknownPublication => JsonValue::Null,
                Fault::PublicationAfterCut => JsonValue::Array([59, 61].map(|seconds|
                    JsonValue::Number(at(seconds).unix_seconds().to_string())).to_vec()),
                _ => JsonValue::Array(vec![JsonValue::Number(at(0).unix_seconds().to_string()); 2]),
            }),
            ("barrel_mile_basis", object([
                ("id", JsonValue::string("BASE-SYNTHETIC-RM26-BM")),
                ("liquid", JsonValue::string("gsv60f")),
                ("reference", JsonValue::string("Synthetic reviewed volume-distance interpretation")),
            ])),
            ("declared_cids", JsonValue::Array((0..count).map(|index| JsonValue::string(format!("C{index:06}"))).collect())),
            ("exclusions", JsonValue::Array(Vec::new())),
        ])),
    ]));
    let quantile = |cell: &str, raw: &str, percentile: &str| {
        let mut value = located("number", "Summary", cell, raw);
        let fields = owner_config::map(&mut value);
        fields.insert("formula_type".into(), JsonValue::string("normal"));
        fields.insert("formula".into(), JsonValue::string(format!("PERCENTILE.INC(Data!F{}:F{},{percentile})",
            if fault == Fault::PercentileRange { 3 } else { 2 }, count + 1)));
        value
    };
    let report = encode(object([
        ("schema", JsonValue::string("fpline.rm26-extracted-cells/1")),
        ("accession", JsonValue::string(review.accession())),
        ("file_name", JsonValue::string(format!("synthetic-{}.xlsx", oracle_name(review)))),
        ("byte_size", JsonValue::unsigned(workbook.len() as u64)),
        ("source_sha256", JsonValue::string(sha(&workbook).to_hex())),
        ("mapping_sha256", JsonValue::string(sha(&mapping).to_hex())),
        ("eligible", JsonValue::Array(extracted)),
        ("retained", JsonValue::Array(kept.clone().map(|index| located("text", "Retained",
            format!("A{}", index - 18), format!("C{index:06}"))).collect())),
        ("ppi_base", located("number", "Index", "B2", "1")),
        ("ppi_end", located("number", "Index", "C2", ppi_raw)),
        ("ppi_series", located("text", "Index", "A2", "SYNTHETIC-PPI")),
        ("quantile_lower", quantile("B2", lower, "0.1")),
        ("quantile_upper", quantile("B3", upper, "0.9")),
        ("answer", located("number", answer_sheet, answer_cell, answer_raw)),
        ("answer_unit", JsonValue::string("percentage_points")),
    ]));
    let tolerance = encode(object([
        ("schema", JsonValue::string("fpline.rm26-tolerance/1")),
        ("id", JsonValue::string("TOL-SYNTHETIC-KAHN-1E9")),
        ("unit", JsonValue::string("percentage_points")),
        ("absolute", JsonValue::string("1/1000000000")),
    ]));
    // Independent expected values are declared from the mathematical fixture.
    // No production importer, receipt, statistic or display is consulted here.
    let expected_rows = (0..count).map(|index| {
        let cid = if fault == Fault::ExpectedCid && index == count - 1 {
            "C999999".to_owned()
        } else { format!("C{index:06}") };
        let weight = if fault == Fault::ExpectedWeight && index == 20 {
            rational((1_i128 << 60) + 1, 1_u128 << 60)
        } else { "1/1".into() };
        object([
            ("cid", JsonValue::string(cid)),
            ("base_cost", JsonValue::string("2000/1")),
            ("end_cost", JsonValue::string(rational(2001 + 2 * index as i128 - count as i128, 1))),
            ("base_barrel_miles", JsonValue::string(&weight)),
            ("end_barrel_miles", JsonValue::string(weight)),
        ])
    }).collect();
    let expected_pp = answer_numerator + if fault == Fault::ExpectedAnswer { 1_000_000 } else { 0 };
    let oracle = encode(object([
        ("schema", JsonValue::string("fpline.rm26-oracle/1")),
        ("id", JsonValue::string(format!("SYNTHETIC-RM26-{}", oracle_name(review)))),
        ("accession", JsonValue::string(review.accession())),
        ("workbook_sha256", JsonValue::string(sha(&workbook).to_hex())),
        ("mapping_sha256", JsonValue::string(sha(&mapping).to_hex())),
        ("report_sha256", JsonValue::string(sha(&report).to_hex())),
        ("tolerance_sha256", JsonValue::string(sha(&tolerance).to_hex())),
        ("expected_pp", JsonValue::string(rational(expected_pp, 1_000_000_000_000))),
        ("answer_worksheet", JsonValue::string(answer_sheet)), ("answer_cell", JsonValue::string(answer_cell)),
        ("ppi_base", JsonValue::string("1/1")),
        ("ppi_end", JsonValue::string(rational(ppi_end, 1_000_000_000_000_000_000))),
        ("rows", JsonValue::Array(expected_rows)),
        ("retained_cids", JsonValue::Array(kept.map(|index| JsonValue::string(format!("C{index:06}"))).collect())),
    ]));
    vec![workbook, mapping, report, tolerance, oracle]
}
