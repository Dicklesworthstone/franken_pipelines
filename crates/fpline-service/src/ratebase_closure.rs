//! Deployment input for GATE-RB-05. Only the daemon operator supplies a
//! candidate's graph. Socket requests cannot install or replace a snapshot.
use std::collections::BTreeMap;

use fpline_envelope::{JsonValue, json};
use fpline_ratebase::gate_rb05::{ClosureCheckResult, ClosureNode, check_product_closure};

use crate::ServiceNode;

fn name(value: Option<&JsonValue>) -> Result<&str, &'static str> {
    value.and_then(JsonValue::as_str)
        .filter(|s| !s.is_empty() && *s == s.trim())
        .ok_or("expected a nonempty unpadded identifier")
}

fn parse_graph(raw: &str) -> Result<ClosureCheckResult, &'static str> {
    let mut nodes = BTreeMap::new();
    let mut refs = BTreeMap::new();
    for line in raw.lines().filter(|line| !line.trim().is_empty()) {
        let row = json::parse(line.as_bytes()).map_err(|_| "invalid Beads JSONL row")?;
        let id = name(row.get("id"))?;
        let external = match row.get("external_ref") {
            None | Some(JsonValue::Null) => id,
            value => name(value)?,
        };
        // A renamed internal forbidden ID must not disappear during conversion
        // to external references. Reject disagreement in numbered tracker IDs.
        if let Some(rest) = id.to_ascii_lowercase().strip_prefix("fpl-bd-")
            && let Some((number, _)) = rest.split_once('-')
            && number.bytes().all(|b| b.is_ascii_digit())
            && !external.eq_ignore_ascii_case(&format!("BD-{number}"))
        {
            return Err("Beads id disagrees with external_ref");
        }
        let Some(JsonValue::Array(labels)) = row.get("labels") else {
            return Err("missing Beads labels");
        };
        let labels = labels.iter().map(|v| name(Some(v)).map(str::to_owned))
            .collect::<Result<Vec<_>, _>>()?;
        let mut depends_on = Vec::new();
        match row.get("dependencies") {
            None => {}
            Some(JsonValue::Array(edges)) => {
                for edge in edges {
                    if name(edge.get("issue_id"))? != id {
                        return Err("dependency belongs to a different issue");
                    }
                    let target = name(edge.get("depends_on_id"))?;
                    match name(edge.get("type"))? {
                        "blocks" | "parent-child" => depends_on.push(target.to_owned()),
                        "related" | "discovered-from" => {}
                        _ => return Err("unknown dependency type"),
                    }
                }
            }
            _ => return Err("malformed dependencies"),
        }
        let node = ClosureNode { external_ref: external.to_owned(), labels, depends_on };
        if refs.insert(id.to_owned(), external.to_owned()).is_some()
            || nodes.insert(external.to_owned(), node).is_some()
        {
            return Err("duplicate Beads id or external_ref");
        }
    }
    // References are tracker IDs, never an implicit lookup by external_ref.
    // An absent ID with the same spelling as another row's external_ref is
    // still dangling.
    for node in nodes.values_mut() {
        for dep in &mut node.depends_on {
            *dep = refs.get(dep).ok_or("dangling Beads dependency")?.clone();
        }
    }
    Ok(check_product_closure("BD-240", &nodes))
}

impl ServiceNode {
    /// Install one immutable operator-supplied Beads export for an exact
    /// candidate. Keep only the checked result, never issue text or comments.
    pub fn install_ratebase_issues(&mut self, commit: &str, raw: &str) -> Result<(), &'static str> {
        if commit.trim().is_empty() || commit != commit.trim() || commit == "HEAD" {
            return Err("an explicit Ratebase candidate is required");
        }
        if self.ratebase_closures.contains_key(commit) {
            return Err("duplicate Ratebase candidate");
        }
        let checked = parse_graph(raw)?;
        self.ratebase_closures.insert(commit.to_owned(), checked);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CLEAN: &str = concat!(
        r#"{"id":"root","external_ref":"BD-240","labels":["wp-30"],"dependencies":[{"issue_id":"root","depends_on_id":"d","type":"blocks"}]}"#,
        "\n",
        r#"{"id":"d","external_ref":"BD-236","labels":["wp-30"]}"#,
    );

    #[test]
    fn malformed_metadata_cannot_remove_an_edge_or_hide_a_forbidden_dependency() {
        assert!(parse_graph(CLEAN).unwrap().passed);
        for bad in [
            CLEAN.replace("blocks", "blockz"),
            CLEAN.replace("\"issue_id\":\"root\"", "\"issue_id\":\"d\""),
            CLEAN.replace("\"depends_on_id\":\"d\"", "\"depends_on_id\":\"BD-236\""),
            CLEAN.replace("[\"wp-30\"]", "[1]"),
            CLEAN.replace("\"d\"", "\"fpl-bd-090-spoof\""),
            CLEAN.replace("BD-236", "BD-240"),
            format!("{CLEAN}\n{CLEAN}"),
        ] {
            assert!(parse_graph(&bad).is_err(), "{bad}");
        }
        assert!(!parse_graph(&CLEAN.replace("BD-236", "BD-090")).unwrap().passed);
        assert!(!parse_graph(&CLEAN.replace("wp-30", "WP-17")).unwrap().passed);
        assert!(!parse_graph("").unwrap().passed);
    }
}
