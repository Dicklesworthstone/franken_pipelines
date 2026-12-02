//! Candidate arithmetic against an independently generated Python Fraction corpus.
use fpline_core::{Digest, hash::sha256_bytes};
use fpline_units::{
    ProductRounding, Rational, RoundingMode, UnitError, round_decimal_product,
    round_integer_product,
};

fn mode(name: &str) -> RoundingMode {
    match name {
        "Exact" => RoundingMode::Exact,
        "HalfUp" => RoundingMode::HalfUp,
        "HalfDown" => RoundingMode::HalfDown,
        "HalfEven" => RoundingMode::HalfEven,
        "HalfAwayFromZero" => RoundingMode::HalfAwayFromZero,
        "HalfTowardZero" => RoundingMode::HalfTowardZero,
        "Ceiling" => RoundingMode::Ceiling,
        "Floor" => RoundingMode::Floor,
        "TowardZero" => RoundingMode::TowardZero,
        "AwayFromZero" => RoundingMode::AwayFromZero,
        _ => panic!("unknown fixture rounding mode {name}"),
    }
}
fn limbs(text: &str) -> [u64; 4] {
    text.split(',')
        .map(|part| part.parse().unwrap())
        .collect::<Vec<_>>()
        .try_into()
        .expect("four exact witness limbs")
}

#[test]
fn independent_full_width_product_rounding_corpus() {
    let corpus = include_str!("../fixtures/full_width_rounding.tsv");
    let recorded = include_str!("../fixtures/full_width_rounding.sha256");
    let (digest, filename) = recorded
        .trim_end()
        .split_once("  ")
        .expect("sha256sum-format rounding corpus pin");
    assert_eq!(filename, "full_width_rounding.tsv");
    assert_eq!(
        Digest::from_bytes(sha256_bytes(corpus.as_bytes())),
        Digest::parse_hex(digest).expect("canonical SHA-256 rounding corpus pin"),
    );
    let mut count = 0;
    for line in corpus.lines() {
        if line.starts_with('#') || line.starts_with("case\t") || line.is_empty() {
            continue;
        }
        let fields: Vec<_> = line.split('\t').collect();
        assert_eq!(fields.len(), 14, "fixture field count at {line}");
        let id = fields[0];
        let a: i128 = fields[2].parse().unwrap();
        let b: i128 = fields[4].parse().unwrap();
        let target: u8 = fields[7].parse().unwrap();
        let mode = mode(fields[8]);
        let result = match fields[1] {
            "integer" => round_integer_product(
                a,
                Rational::new(b, fields[6].parse().unwrap()).unwrap(),
                target,
                mode,
            ),
            "decimal" => round_decimal_product(
                a,
                fields[3].parse().unwrap(),
                b,
                fields[5].parse().unwrap(),
                target,
                mode,
            ),
            other => panic!("unknown fixture operation {other} at {id}"),
        };
        match fields[9] {
            "ok" => assert_eq!(
                result,
                Ok(ProductRounding {
                    value: fields[10].parse().unwrap(),
                    remainder: limbs(fields[11]),
                    denominator: limbs(fields[12]),
                    negative: fields[13] == "1",
                }),
                "{id}"
            ),
            "overflow" => assert_eq!(result, Err(UnitError::Overflow), "{id}"),
            "precision_loss" => assert_eq!(result, Err(UnitError::PrecisionLoss), "{id}"),
            "invalid_scale" => assert_eq!(result, Err(UnitError::Invalid("decimal scale")), "{id}"),
            other => panic!("unknown fixture outcome {other} at {id}"),
        }
        count += 1;
    }
    assert_eq!(count, 400, "the complete pinned corpus must execute");
}
