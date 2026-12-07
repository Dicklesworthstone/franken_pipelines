#![allow(dead_code)]
//! Synthetic examples of the official report/manifest wire profiles. These
//! deliberately invented observations are neither live captures nor oracles.
use fpline_claim::SourceSha256;
use fpline_core::{Digest, hash::sha256_bytes};

pub fn sha(bytes: &[u8]) -> SourceSha256 {
    SourceSha256::parse_hex(&Digest::from_bytes(sha256_bytes(bytes)).to_hex()).unwrap()
}
pub fn report() -> Vec<Vec<String>> {
    let mut rows = vec![
        vec!["Energy Information Administration".to_owned()],
        vec!["Working Gas in Underground Storage, Lower 48".to_owned()],
        vec!["Released: December 3, 2026 at 10:30 a.m. (eastern time) for the Week Ending November 27, 2026".to_owned()],
        vec!["Next Release: December 10, 2026".to_owned()],
    ];
    let mut header = vec![String::new(); 14];
    header[0] = "Region".into();
    header[1] = "Stocks in billion (Bcf)".into();
    header[13] = "Historical Comparisons".into();
    rows.push(header);
    let mut header = vec![String::new(); 20];
    header[13] = "Year Ago (11/27/25)".into();
    header[19] = "5-Year (2021-25) Average".into();
    rows.push(header);
    let mut header = vec![String::new(); 23];
    for (index, value) in [(1, "27-Nov-26"), (4, "20-Nov-26"), (7, "net change (Bcf)"),
        (10, "implied flow (Bcf)"), (13, "stocks (Bcf)"), (16, "% change"),
        (19, "stocks (Bcf)"), (22, "% change")] {
        header[index] = value.to_owned();
    }
    rows.push(header);
    for (region, current, previous) in [
        ("East", "1,234.50", "1,200.25"), ("Midwest", "200", "205"),
        ("Mountain", "300", "305"), ("Pacific", "400", "405"),
        ("South Central", "500", "505"), ("   Salt", "200", "205"),
        ("   Nonsalt", "300", "300"), ("Total", "2,634.50", "2,620.25"),
    ] {
        let mut row = vec![String::new(); 26];
        row[0] = region.into(); row[1] = current.into(); row[4] = previous.into();
        for (index, value) in [(7, "34.25"), (10, "33.25"), (13, "1,000"),
            (16, "23.45"), (19, "1,100"), (22, "12.23")] {
            row[index] = value.into();
        }
        rows.push(row);
    }
    rows.push(vec!["Note: Synthetic parser fixture; these numbers are invented.".into()]);
    rows.push(vec!["No publication evidence or official observation is supplied.".into()]);
    rows
}
pub fn csv(rows: &[Vec<String>]) -> Vec<u8> {
    let mut out = String::new();
    for row in rows {
        for (index, field) in row.iter().enumerate() {
            if index != 0 { out.push(','); }
            if field.contains([',', '"', '\r', '\n']) {
                out.push('"'); out.push_str(&field.replace('"', "\"\"")); out.push('"');
            } else { out.push_str(field); }
        }
        out.push_str("\r\n");
    }
    out.into_bytes()
}
pub fn dataset(id: &str) -> String {
    format!(r#""{id}":{{"last_updated":"2026-12-03T16:13:51-05:00","category_id":"123","name":"Synthetic {id}","data_set":"{id}","identifier":"{id}","title":"Synthetic {id}","publisher":"Synthetic test publisher","accessLevel":"public","accessLevelComment":"Independent source admission still required","accessURL":"https://www.eia.gov/opendata/bulk/{id}.zip","modified":"2026-12-03T21:13:51Z","x-extra":{{"retained":"yes"}}}}"#)
}
pub fn manifest(ids: &[&str]) -> Vec<u8> {
    format!("{{\"dataset\":{{{}}}}}", ids.iter().map(|id| dataset(id)).collect::<Vec<_>>().join(",")).into_bytes()
}
