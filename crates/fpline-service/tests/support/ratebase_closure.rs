//! The synthetic product graph used by the daemon's M0 release tests.
//! Keep this separate from the live tracker audit in gate_rb_05.rs.
use std::collections::BTreeMap;

use fpline_envelope::JsonValue;
use fpline_ratebase::gate_rb05::{ClosureNode, check_product_closure};

pub fn install(node: &mut fpline_service::ServiceNode, commit: &str) -> usize {
    let mut graph = BTreeMap::new();
    for (key, dependencies) in [
        ("BD-240", &["BD-019", "BD-042", "BD-049", "BD-076", "BD-077", "BD-078", "BD-079",
            "BD-080", "BD-082", "BD-083", "BD-086", "BD-096", "BD-099", "BD-103", "BD-236"][..]),
        ("BD-236", &["BD-097"][..]),
        ("BD-097", &["BD-017"][..]),
    ] {
        for &dep in dependencies {
            graph.entry(dep.to_owned()).or_insert_with(|| ClosureNode {
                external_ref: dep.to_owned(), labels: vec!["m0".into()], depends_on: vec![],
            });
        }
        graph.insert(key.to_owned(), ClosureNode {
            external_ref: key.to_owned(), labels: vec!["m0".into()],
            depends_on: dependencies.iter().map(|&s| s.to_owned()).collect(),
        });
    }
    let checked = check_product_closure("BD-240", &graph);
    assert!(checked.passed && checked.forbidden_nodes.is_empty());
    let mut raw = String::new();
    for (id, row) in graph {
        let edges = row.depends_on.iter().map(|dep| format!(
            r#"{{"issue_id":"{id}","depends_on_id":"{dep}","type":"blocks"}}"#
        )).collect::<Vec<_>>().join(",");
        raw.push_str(&format!(
            r#"{{"id":"{id}","external_ref":"{id}","labels":["m0"],"dependencies":[{edges}]}}"#
        ));
        raw.push('\n');
    }
    node.install_ratebase_issues(commit, &raw).unwrap();
    checked.closure_count_excluding_root
}

pub fn checked_release(mut args: BTreeMap<String, JsonValue>, count: usize) -> BTreeMap<String, JsonValue> {
    args.insert("closure_passed".into(), JsonValue::Bool(true));
    args.insert("closure_count".into(), JsonValue::unsigned(count as u64));
    args
}
