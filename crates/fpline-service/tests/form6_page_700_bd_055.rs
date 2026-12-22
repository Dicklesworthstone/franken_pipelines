#![cfg(feature = "m0")]
//! BD-055: `filing.ingest` of a real Form 6, given only the file, the company and the year.
//!
//! The filing and FERC's taxonomy come from `data/fixtures/bd-055`; its README
//! gives the sources. The expected amounts are from Catalyst Cooperative's
//! separate extract of the same filing.

use fpline_core::WorldId;
use fpline_envelope::{ExitCode, JsonValue, json};
use fpline_service::{
    CallerSurface, ProcessRole, ServiceNode, ServiceRequest, ServiceRoleCap, SessionCredential,
};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const WORLD: &str = "sho.formsix.1";
const WORDING_TOML: &str = include_str!("../../../registries/wording.toml");
const FILING: &str = include_str!("../../../data/fixtures/bd-055/kpl-northern-states-2025.xbrl");

fn copy_folder(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let path = entry.unwrap().path();
        let target = to.join(path.file_name().unwrap());
        if path.is_dir() {
            copy_folder(&path, &target)
        } else {
            fs::write(&target, fs::read(&path).unwrap()).unwrap()
        }
    }
}
struct Daemon {
    node: ServiceNode,
    credential: SessionCredential,
    folder: PathBuf,
    calls: u32,
}
impl Daemon {
    fn open(label: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let folder =
            std::env::temp_dir().join(format!("fpl-form6-{label}-{}-{nanos}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let world = WorldId::parse(WORLD).unwrap();
        let mut node = ServiceNode::open(
            ProcessRole::Daemon,
            &folder,
            world,
            [0x55; 32],
            Some(WORDING_TOML),
        )
        .unwrap();
        let roles = BTreeSet::from([
            ServiceRoleCap::PublicRead,
            ServiceRoleCap::OperatorRead,
            ServiceRoleCap::FilingWrite,
            ServiceRoleCap::CertRead,
        ]);
        let credential = node.sessions_mut().issue(
            "op-form6",
            roles,
            CallerSurface::InteractiveHuman,
            "fplined",
            1_000,
        );
        Self {
            node,
            credential,
            folder,
            calls: 0,
        }
    }
    fn install_taxonomy(&self) {
        let package: PathBuf = [
            env!("CARGO_MANIFEST_DIR"),
            "../../data/fixtures/bd-055/form6-2025-04-01",
        ]
        .iter()
        .collect();
        copy_folder(&package, &self.folder.join("taxonomies/form6-2025-04-01"));
    }
    fn call(&mut self, verb: &str, args: BTreeMap<String, JsonValue>) -> (ExitCode, JsonValue) {
        self.calls += 1;
        let key = (verb == "filing.ingest")
            .then(|| format!("fpline1:{WORLD}:raw:form6:{}:NT:g0", self.calls));
        let reply = self.node.dispatch(ServiceRequest {
            credential: self.credential.clone(),
            peer_uid: 1_000,
            audience: "fplined".into(),
            verb: verb.into(),
            args,
            idempotency_key: key,
        });
        (
            reply.exit,
            json::parse(&reply.envelope.encode_line().unwrap()).unwrap(),
        )
    }
    fn ingest(
        &mut self,
        filing: &str,
        company: &str,
        year: u64,
        extra: &[(&str, JsonValue)],
    ) -> (ExitCode, JsonValue) {
        let mut args = BTreeMap::from([
            ("record_kind".into(), JsonValue::string("xbrl_instance")),
            ("raw_xbrl".into(), JsonValue::string(filing)),
            ("company_id".into(), JsonValue::string(company)),
            ("report_year".into(), JsonValue::unsigned(year)),
        ]);
        args.extend(
            extra
                .iter()
                .map(|(key, value)| ((*key).to_owned(), value.clone())),
        );
        self.call("filing.ingest", args)
    }
}
impl Drop for Daemon {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.folder);
    }
}
/// A stored amount in millionths, whatever scale it was stored at.
fn millionths(row: &JsonValue) -> i128 {
    let mantissa: i128 = at(row, &["amount_mantissa"])
        .as_str()
        .unwrap()
        .parse()
        .unwrap();
    let scale = (0..=6)
        .find(|n| at(row, &["amount_scale"]) == &JsonValue::unsigned(*n))
        .unwrap();
    mantissa * 10_i128.pow(6 - u32::try_from(scale).unwrap())
}
fn at<'a>(mut value: &'a JsonValue, path: &[&str]) -> &'a JsonValue {
    for key in path {
        value = value
            .get(key)
            .unwrap_or_else(|| panic!("no `{key}` in {value:?}"));
    }
    value
}
fn list(value: &JsonValue) -> &[JsonValue] {
    let JsonValue::Array(items) = value else {
        panic!("not a list: {value:?}")
    };
    items
}
fn refusal(reply: &JsonValue) -> String {
    format!("{:?}", at(reply, &["refusal"]))
}

#[test]
fn a_real_filing_needs_only_the_company_and_the_year() {
    let mut daemon = Daemon::open("real");
    daemon.install_taxonomy();
    let (exit, reply) = daemon.ingest(
        FILING,
        "C010477",
        2025,
        &[("require_complete", JsonValue::Bool(true))],
    );
    assert_eq!(exit, ExitCode::Ok, "{reply:?}");
    assert_eq!(
        at(&reply, &["data", "concept_map_id"]),
        &JsonValue::string("ferc-form6-p700-2025-04-01")
    );
    assert_eq!(
        at(&reply, &["data", "projected_fact_count"]),
        &JsonValue::unsigned(10)
    );

    // Read every line back through the ordinary query, not from the ingest reply.
    let (exit, stored) = daemon.call(
        "filing.query",
        BTreeMap::from([
            ("company_id".into(), JsonValue::string("C010477")),
            ("limit".into(), JsonValue::unsigned(50)),
        ]),
    );
    assert_eq!(exit, ExitCode::Ok, "{stored:?}");
    let rows = list(at(&stored, &["data", "rows"]));
    assert_eq!(rows.len(), 10, "{stored:?}");
    for (rule, filed) in [
        ("f6.p700.l01.om", 166_044_000_000_i128),
        ("f6.p700.l02.depr", 22_173_000_000_i128),
        ("f6.p700.l03.afudc_depr", 174_000_000_i128),
        ("f6.p700.l04.def_earn_amort", 748_000_000_i128),
        ("f6.p700.l07c.total_return", 39_788_070_000),
        ("f6.p700.l08.income_tax", 8_625_000_000_i128),
        ("f6.p700.l09.total_cos", 237_552_000_000_i128),
        ("f6.p700.l10.total_rev", 323_765_000_000_i128),
        ("f6.p700.l11.barrels", 8_656_818_000_000_i128),
        ("f6.p700.l12.barrel_miles", 66_917_203_000_000_i128),
    ] {
        let row = rows
            .iter()
            .find(|row| at(row, &["account"]) == &JsonValue::string(rule))
            .unwrap_or_else(|| panic!("{rule} was not stored: {stored:?}"));
        assert_eq!(millionths(row), filed, "{rule}");
        assert_eq!(
            at(row, &["form_kind"]),
            &JsonValue::string("FORM-6"),
            "{rule}"
        );
        assert_eq!(
            at(row, &["report_year"]),
            &JsonValue::unsigned(2025),
            "{rule}"
        );
    }
    let (exit, replay) = daemon.call("replay.verify", BTreeMap::new());
    assert_eq!(exit, ExitCode::Ok, "{replay:?}");
}

#[test]
fn a_line_in_the_wrong_unit_says_so_and_stores_nothing() {
    // Nine of the annual filings for 2021 to 2025 gave barrel-miles in barrels.
    let mut daemon = Daemon::open("unit");
    daemon.install_taxonomy();
    let unit_of = |tag: &str| {
        let fact = &FILING[FILING.find(&format!("<ferc:{tag} ")).unwrap()..];
        let from = fact.find("unitRef=\"").unwrap() + "unitRef=\"".len();
        let length = fact[from..].find('"').unwrap();
        fact[from..from + length].to_owned()
    };
    let map = include_str!("../../../registries/ferc_xbrl_concepts/form6-p700-2025-04-01.toml");
    let concept = |rule: &str| {
        let row = &map[map.find(&format!("\"{rule}\"")).unwrap()..];
        let from = row.find("concept = \"").unwrap() + "concept = \"".len();
        let name = &row[from..from + row[from..].find('"').unwrap()];
        name.rsplit(['}', ':']).next().unwrap().to_owned()
    };
    let (barrels, barrel_miles) = (
        concept("f6.p700.l11.barrels"),
        concept("f6.p700.l12.barrel_miles"),
    );
    let (right, wrong) = (unit_of(&barrel_miles), unit_of(&barrels));
    assert_ne!(right, wrong);
    let filing: String = FILING
        .split_inclusive('\n')
        .map(|line| {
            if line.contains(&format!("<ferc:{barrel_miles} ")) {
                line.replace(
                    &format!("unitRef=\"{right}\""),
                    &format!("unitRef=\"{wrong}\""),
                )
            } else {
                line.to_owned()
            }
        })
        .collect();
    assert_ne!(filing, FILING);
    let (exit, reply) = daemon.ingest(&filing, "C010477", 2025, &[]);
    assert_eq!(exit, ExitCode::Ok, "{reply:?}");
    assert_eq!(
        at(&reply, &["data", "projected_fact_count"]),
        &JsonValue::unsigned(9)
    );
    let cells = list(at(&reply, &["data", "cells"]));
    for cell in cells {
        let is_line_12 = at(cell, &["rule_id"]) == &JsonValue::string("f6.p700.l12.barrel_miles");
        assert_eq!(
            list(at(cell, &["values"])).is_empty(),
            is_line_12,
            "{cell:?}"
        );
        assert_eq!(
            list(at(cell, &["unusable"])).is_empty(),
            !is_line_12,
            "{cell:?}"
        );
    }
}

#[test]
fn what_is_missing_or_wrong_is_named_and_nothing_is_stored() {
    let mut daemon = Daemon::open("refusals");
    let (exit, reply) = daemon.ingest(FILING, "C010477", 2025, &[]);
    assert_ne!(exit, ExitCode::Ok);
    let text = refusal(&reply);
    assert!(
        text.contains("TaxonomyNotInstalled") && text.contains("taxonomies/form6-2025-04-01"),
        "{text}"
    );

    daemon.install_taxonomy();
    let core = daemon.folder.join(
        "taxonomies/form6-2025-04-01/eCollection.ferc.gov/taxonomy/form6/2025-04-01/ferc-core_2025-04-01.xsd",
    );
    let original = fs::read(&core).unwrap();
    let mut altered = original.clone();
    altered.push(b'\n');
    fs::write(&core, altered).unwrap();
    let (exit, reply) = daemon.ingest(FILING, "C010477", 2025, &[]);
    assert_ne!(exit, ExitCode::Ok);
    let text = refusal(&reply);
    assert!(
        text.contains("TaxonomyIncomplete") && text.contains("ferc-core_2025-04-01.xsd"),
        "{text}"
    );
    fs::write(&core, original).unwrap();

    for (company, year, title) in [
        ("C010478", 2025, "XbrlExtractionRefused"),
        ("", 2025, "InvalidCompanyId"),
        ("C010477", 2019, "NoTaxonomyForYear"),
        ("C010477", 2024, "TaxonomyNotInstalled"),
    ] {
        let (exit, reply) = daemon.ingest(FILING, company, year, &[]);
        assert_ne!(exit, ExitCode::Ok, "{company} {year}");
        assert!(
            refusal(&reply).contains(title),
            "{company} {year}: {reply:?}"
        );
    }
    let admission = json::parse(br#"{"actor":"op-form6"}"#).unwrap();
    let (exit, reply) = daemon.ingest(
        FILING,
        "C010477",
        2025,
        &[
            ("admission_context", admission),
            ("legal_fact_ref", JsonValue::string("lf-1")),
        ],
    );
    assert_ne!(exit, ExitCode::Ok);
    assert!(
        refusal(&reply).contains("InvalidAdmissionBundle"),
        "{reply:?}"
    );

    let (exit, stored) = daemon.call(
        "filing.query",
        BTreeMap::from([("company_id".into(), JsonValue::string("C010477"))]),
    );
    assert_eq!(exit, ExitCode::Ok, "{stored:?}");
    assert!(
        list(at(&stored, &["data", "rows"])).is_empty(),
        "{stored:?}"
    );
}
