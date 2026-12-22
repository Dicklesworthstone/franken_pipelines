//! Synthetic offline replay through the same binary, XML/RTF boundary,
//! immutable FMT-CAS-1 reader and testlog validator used by the operator.
#![cfg(all(feature = "m0", feature = "m1"))]
#![forbid(unsafe_code)]

use fpline_coupon::testlog::{ValidationContext, hash_binary_file, validate_log_bytes};
use fpline_envelope::{JsonValue as Value, json};
use fpline_filing::etariff::{ETARIFF_PARSER_ID, ETARIFF_PARSER_VERSION};
use fpline_object::{CasStore, RawProvenance};
use std::{fs, path::Path, process::Command};

const XML: &str =
    include_str!("../../../data/fixtures/untrusted_ingest/etariff_m0_four_systems.xml");
const CEII: &str =
    include_str!("../../../data/fixtures/untrusted_ingest/etariff_ceii_attachment.xml");

fn raw(cas: &mut CasStore, cid: &str, xml: &str, at: &str) -> Value {
    let receipt = cas
        .put_raw_object(
            xml.as_bytes(),
            RawProvenance {
                source_key: "ferc.etariff".into(),
                parser_id: ETARIFF_PARSER_ID.into(),
                parser_version: ETARIFF_PARSER_VERSION.into(),
                locator: format!("https://etariff.ferc.gov/TariffList.aspx?cid={cid}"),
                retrieved_at_utc: at.into(),
            },
        )
        .unwrap();
    assert_eq!(cas.get_verified(receipt.root).unwrap().1, xml.as_bytes());
    Value::Object(
        [
            ("root".into(), Value::string(receipt.root.to_hex())),
            ("raw_sha256".into(), Value::string(receipt.raw_sha256_hex())),
        ]
        .into(),
    )
}

#[test]
fn fuel_clause_manifest_replay() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap();
    let bin = Path::new(env!("CARGO_BIN_EXE_fplined"));
    let dir = std::env::temp_dir().join(format!(
        "bd314-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&dir).unwrap();
    // Neither a manifest operation nor a malformed subcommand may bind a
    // socket, consume daemon credentials or create a default service store.
    for args in [&["--help"][..], &["--data-dir", "wrong-store"][..], &[]] {
        let result = Command::new(bin)
            .arg("fuel-manifest")
            .args(args)
            .current_dir(&dir)
            .env("FPLINE_SESSION_SECRET", "invalid-for-daemon")
            .output()
            .unwrap();
        if args == ["--help"] {
            assert!(result.status.success() && result.stderr.is_empty());
            let help = String::from_utf8(result.stdout).unwrap();
            for action in [
                "inventory",
                "import",
                "prepare",
                "review",
                "commit",
                "verify",
            ] {
                assert!(help.contains(&format!("fplined fuel-manifest {action} ")));
            }
        } else {
            assert_eq!(result.status.code(), Some(1));
            assert!(result.stdout.is_empty());
            assert!(String::from_utf8_lossy(&result.stderr).contains("fplined fuel-manifest"));
        }
        assert!(fs::read_dir(&dir).unwrap().next().is_none());
    }
    let mut cas = CasStore::open(dir.join("exports")).unwrap();
    let at = "2026-01-02T00:00:00Z";
    let start = XML.rfind("<record_data>").unwrap();
    let end = XML.rfind("</record_data>").unwrap() + "</record_data>".len();
    let amendment = XML[start..end]
        .replace("5.2.0", "5.3.0")
        .replace("62601", "62602")
        .replace("2024-07-01", "2025-07-01")
        .replace("2024-06-15", "2025-06-15")
        .replace("per Rate Schedule FT-1.", "per amended Rate Schedule FT-1.");
    let amended = format!("{}{}{}", &XML[..end], amendment, &XML[end..]);
    let payload_start = XML.rfind("<record_binary_data>").unwrap();
    let payload_end = XML.rfind("</record_binary_data>").unwrap() + "</record_binary_data>".len();
    let electric = XML
        .replace(
            &XML[payload_start..payload_end],
            r#"<record_binary_data xsi:nil="true"/>"#,
        )
        .replace("C000626", "C000627")
        .replace(
            "NBPL Compressor Fuel &amp; LAUF",
            "Electric compressor recovery",
        )
        .replace(
            "Shippers furnish compressor fuel &amp; LAUF retention per Rate Schedule FT-1.",
            "Electric drive costs are recovered in dollars.",
        );
    fs::write(dir.join("original.xml"), XML).unwrap();
    fs::write(dir.join("amended.xml"), &amended).unwrap();
    fs::write(dir.join("electric.xml"), &electric).unwrap();
    fs::write(dir.join("ceii.xml"), CEII).unwrap();
    let inputs = Value::Object(
        [
            ("original".into(), raw(&mut cas, "C000626", XML, at)),
            ("amended".into(), raw(&mut cas, "C000626", &amended, at)),
            ("electric".into(), raw(&mut cas, "C000627", &electric, at)),
            ("ceii".into(), raw(&mut cas, "C000516", CEII, at)),
            (
                "future".into(),
                raw(
                    &mut cas,
                    "C000626",
                    &XML.replace("62601", "62603"),
                    "2027-01-02T00:00:00Z",
                ),
            ),
        ]
        .into(),
    );
    drop(cas);
    let bundle = dir.join("captures.json");
    fs::write(&bundle, json::encode(&inputs).unwrap()).unwrap();
    let log = dir.join("testlog.ndjson");
    let output = Command::new("bash")
        .arg(root.join("tests/e2e/fuel_clause_manifest_replay.sh"))
        .env("FPLINE_MANIFEST_BIN", bin)
        .env("FPLINE_FUEL_CAPTURES", &bundle)
        .env("FPLINE_TESTLOG_OUT", &log)
        .output()
        .unwrap();
    let bytes =
        fs::read(&log).unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&output.stderr)));
    let mut evidence = CasStore::open(dir.join("evidence")).unwrap();
    let (manifest, _) = evidence.put_bytes(&bytes).unwrap();
    assert_eq!(evidence.get_verified(manifest.root).unwrap().1, bytes);
    let mut ctx = ValidationContext::default();
    ctx.expected_bin_digests
        .insert("fplined".into(), hash_binary_file(bin).unwrap());
    ctx.expected_inputs
        .insert("fixtures".into(), hash_binary_file(&bundle).unwrap());
    let result = validate_log_bytes(&bytes, &mut ctx);
    assert!(result.valid, "{:?}", result.failures);
    assert!(
        output.status.success(),
        "{log:?} {} {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let declaration = fs::read(dir.join("declaration.ndjson")).unwrap();
    let (decl, _) = evidence.put_bytes(&declaration).unwrap();
    let receipt = Value::Object(
        [
            (
                "declaration_cas_root".into(),
                Value::string(decl.root.to_hex()),
            ),
            (
                "testlog_cas_root".into(),
                Value::string(manifest.root.to_hex()),
            ),
            ("synthetic".into(), Value::Bool(true)),
        ]
        .into(),
    );
    let (receipt, _) = evidence
        .put_bytes(&json::encode(&receipt).unwrap())
        .unwrap();
    eprintln!(
        "BD-314 synthetic replay receipt {} in {}",
        receipt.root,
        dir.display()
    );
}
