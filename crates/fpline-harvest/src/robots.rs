//! Fixed-product robots groups and bounded path matching.
//!
//! The supported profile implements case-insensitive product groups, wildcard
//! fallback, merged matching groups and longest rule-path precedence, with
//! allow winning a tie. Unsupported or malformed syntax refuses admission.
//! The admitted registry's disallow set remains an additional restriction.
use crate::{HarvestError, MAX_ROBOTS_BYTES, MAX_ROBOTS_RULES};
use std::collections::BTreeSet;

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct Rule { pub path: String, pub allow: bool }
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RobotsRules {
    pub client: String,
    pub rules: Vec<Rule>,
}
#[derive(Default)]
struct Group { agents: Vec<String>, rules: Vec<Rule> }

fn bad() -> HarvestError { HarvestError::invalid("robots", "unsupported, malformed or oversized robots document") }

pub(crate) fn client_valid(client: &str) -> bool {
    !client.is_empty() && client.len() <= 128
        && client.bytes().all(|b| b.is_ascii_alphabetic() || matches!(b, b'_' | b'-'))
}

impl RobotsRules {
    #[doc = "fpline-fuzz-entry: robots_txt"]
    pub fn parse(bytes: &[u8], client: &str) -> Result<Self, HarvestError> {
        if bytes.len() > MAX_ROBOTS_BYTES || !client_valid(client) { return Err(bad()); }
        let text = std::str::from_utf8(bytes).map_err(|_| bad())?;
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let mut groups = Vec::new();
        let mut current = Group::default();
        let mut total = 0_usize;
        let mut has_records = false;
        for line in text.lines() {
            let line = line.split('#').next().unwrap_or("").trim_matches([' ', '\t']);
            if line.is_empty() { continue; }
            if line.len() > 4_096 || line.chars().any(|c| c.is_control() && c != '\t') { return Err(bad()); }
            let (name, value) = line.split_once(':').ok_or_else(bad)?;
            let value = value.trim_matches([' ', '\t']);
            match name.trim_matches([' ', '\t']).to_ascii_lowercase().as_str() {
                "user-agent" => {
                    if value != "*" && !client_valid(value) { return Err(bad()); }
                    if has_records {
                        groups.push(current);
                        current = Group::default();
                        has_records = false;
                    }
                    current.agents.push(value.to_ascii_lowercase());
                    total += 1;
                }
                "allow" | "disallow" => {
                    if current.agents.is_empty() { return Err(bad()); }
                    has_records = true;
                    if !value.is_empty() {
                        let path = normalize_rule(value)?;
                        current.rules.push(Rule { path, allow: name.trim_matches([' ', '\t']).eq_ignore_ascii_case("allow") });
                        total += 1;
                    }
                }
                // They are retained by the exact raw hash; scheduling and
                // sitemap discovery are not executed by this permission check.
                "sitemap" | "crawl-delay" | "request-rate" | "host" => {}
                _ => return Err(bad()),
            }
            if total > MAX_ROBOTS_RULES { return Err(bad()); }
        }
        if !current.agents.is_empty() { groups.push(current); }
        let client = client.to_ascii_lowercase();
        let exact = groups.iter().any(|group| group.agents.contains(&client));
        let mut selected = BTreeSet::new();
        for group in groups {
            if group.agents.contains(&client) || (!exact && group.agents.iter().any(|agent| agent == "*")) {
                selected.extend(group.rules);
            }
        }
        Ok(Self { client, rules: selected.into_iter().collect() })
    }

    pub fn allows(&self, path_query: &str) -> bool {
        if path_query == "/robots.txt" { return true; }
        let mut best: Option<(usize, bool)> = None;
        let mut budget = 1_000_000_usize;
        for rule in &self.rules {
            let Some(matched) = match_bounded(&rule.path, path_query, &mut budget) else { return false; };
            if matched {
                let specificity = rule.path.len();
                let candidate = (specificity, rule.allow);
                if best.is_none_or(|previous| candidate > previous) { best = Some(candidate); }
            }
        }
        best.is_none_or(|(_, allow)| allow)
    }

    /// Evaluate the catalog's recorded `robots.disallow` set for `source_key` against `path_query`
    /// using the real `RobotsRules` matcher. Returns `Ok(true)` when disallowed.
    pub fn catalog_disallows(
        catalog: &crate::SourceCatalog,
        source_key: &str,
        path_query: &str,
        client: &str,
    ) -> bool {
        let Some(terms) = catalog.terms(source_key) else {
            return false;
        };
        if terms.robots.disallow.is_empty() {
            return false;
        }
        let mut doc = String::from("User-agent: *\n");
        for p in &terms.robots.disallow {
            doc.push_str("Disallow: ");
            doc.push_str(p);
            doc.push('\n');
        }
        let effective_client = if client_valid(client) { client } else { "fpline" };
        match Self::parse(doc.as_bytes(), effective_client) {
            Ok(rules) => !rules.allows(path_query),
            Err(_) => true,
        }
    }
}

pub(crate) fn normalize_rule(rule: &str) -> Result<String, HarvestError> {
    if !rule.is_ascii() || rule.len() > 1_024 || !(rule.starts_with('/') || rule == "*")
        || rule[..rule.len().saturating_sub(1)].contains('$')
    { return Err(bad()); }
    crate::url::normalize(rule).map_err(|_| bad())
}

/// Greedy wildcard matching with a fixed work budget; exhaustion denies a rule
/// check conservatively through the caller's public deny helper.
fn match_bounded(pattern: &str, input: &str, budget: &mut usize) -> Option<bool> {
    let anchored = pattern.ends_with('$');
    let pattern = pattern.strip_suffix('$').unwrap_or(pattern).as_bytes();
    let input = input.as_bytes();
    let (mut p, mut s) = (0, 0);
    let (mut star, mut retry) = (None, 0);
    loop {
        *budget = budget.checked_sub(1)?;
        if p == pattern.len() && (!anchored || s == input.len()) { return Some(true); }
        if p < pattern.len() && pattern[p] == b'*' {
            star = Some(p);
            p += 1;
            retry = s;
        } else if p < pattern.len() && s < input.len() && pattern[p] == input[s] {
            p += 1; s += 1;
        } else if let Some(at) = star {
            if retry >= input.len() { return Some(false); }
            retry += 1; s = retry; p = at + 1;
        } else { return Some(false); }
    }
}
pub(crate) fn disallowed(patterns: &[String], path_query: &str) -> bool {
    let mut budget = 1_000_000_usize;
    patterns.iter().any(|pattern| match_bounded(pattern, path_query, &mut budget).unwrap_or(true))
}

#[cfg(test)]
mod tests;
