//! Bind the two issuer decisions to the exact links selected by the admitted
//! comparison. Neither a candidate name nor a caller-provided link is a join.
use std::collections::{BTreeMap, BTreeSet};

use fpline_core::Digest;
use fpline_envelope::JsonValue;

type Fields = BTreeMap<String, JsonValue>;

#[cfg(feature = "m0")]
pub(super) fn valid_disclosure(value: &JsonValue) -> bool {
    use fpline_claim::{DisclosureForm, DisclosureVenue, ScopeId};
    use fpline_envelope::json;
    use fpline_filing::witness_codec::parse_disclosure_use;

    let Ok(bytes) = json::encode(value) else {
        return false;
    };
    let Ok(raw) = fpline_formats::json::parse(&bytes) else {
        return false;
    };
    let Ok(venue) = ScopeId::parse("internal-crosswalk") else {
        return false;
    };
    parse_disclosure_use(Some(&raw), DisclosureVenue::Internal(venue)).is_ok_and(|usage| {
        usage.form == DisclosureForm::TypedValue
            && matches!(usage.venue, DisclosureVenue::Internal(id) if id.as_str() == "internal-crosswalk")
    })
}

struct Issuer {
    scheme: &'static str,
    identifier: String,
    join: JsonValue,
    links: Vec<String>,
    explained: usize,
}

impl Issuer {
    fn read(side: &JsonValue, scheme: &'static str, identifier: &str) -> Option<Self> {
        if side.get("scheme")?.as_str()? != scheme
            || side.get("identifier")?.as_str()? != identifier
        {
            return None;
        }
        let join = side.get("decision_join")?;
        let entity = join.get("entity_id")?.as_str()?;
        let JsonValue::Array(ids) = join.get("link_ids")? else {
            return None;
        };
        let JsonValue::Array(candidates) = side.get("candidates")? else {
            return None;
        };
        if entity.is_empty()
            || join.get("entity_kind")?.as_str()? != "company"
            || ids.is_empty()
            || ids.len() > 8
        {
            return None;
        }
        Digest::parse_hex(join.get("fingerprint")?.as_str()?).ok()?;
        let mut links = Vec::new();
        for id in ids {
            let key = id.as_str()?;
            Digest::parse_hex(key).ok()?;
            if links
                .last()
                .is_some_and(|last: &String| last.as_str() >= key)
                || !candidates.iter().any(|c| {
                    c.get("link_id") == Some(id)
                        && c.get("state").and_then(JsonValue::as_str) == Some("known")
                        && c.get("entity_id") == join.get("entity_id")
                        && c.get("entity_kind") == join.get("entity_kind")
                })
            {
                return None;
            }
            links.push(key.to_owned());
        }
        Some(Self {
            scheme,
            identifier: identifier.to_owned(),
            join: join.clone(),
            links,
            explained: 0,
        })
    }

    fn accept(&mut self, index: usize, result: &Fields) -> Option<()> {
        let selected = self.links.get(index)?;
        let join = result.get("decision_join")?;
        let JsonValue::Array(ids) = join.get("link_ids")? else {
            return None;
        };
        // An explanation has a required link, so its view and join fingerprints
        // differ from the unrestricted lookup even for a single winning link.
        if index != self.explained
            || result.get("scheme")?.as_str()? != self.scheme
            || result.get("identifier")?.as_str()? != self.identifier
            || result.get("cut_anchor_id")? != result.get("cut")?.get("anchor")?
            || join.get("entity_kind")? != self.join.get("entity_kind")?
            || join.get("entity_id")? != self.join.get("entity_id")?
            || ids.len() != 1
            || ids.first()?.as_str()? != selected
        {
            return None;
        }
        // The view also includes losing candidates. Evidence for another link
        // cannot support this explanation, even when the company is the same.
        let JsonValue::Array(candidates) = result.get("candidates")? else {
            return None;
        };
        let candidate = candidates
            .iter()
            .find(|c| c.get("link_id") == ids.first())?;
        let JsonValue::Array(refs) = candidate.get("evidence_ids")? else {
            return None;
        };
        let JsonValue::Array(evidence) = result.get("evidence")? else {
            return None;
        };
        let available: BTreeSet<_> = evidence
            .iter()
            .filter_map(|e| e.get("evidence_id")?.as_str())
            .collect();
        if candidate.get("state")?.as_str()? != "known"
            || candidate.get("entity_id")? != self.join.get("entity_id")?
            || candidate.get("entity_kind")? != self.join.get("entity_kind")?
            || refs.is_empty()
            || refs
                .iter()
                .any(|id| id.as_str().is_none_or(|id| !available.contains(id)))
        {
            return None;
        }
        self.explained += 1;
        Some(())
    }
}

pub(super) struct Comparison {
    cid: Issuer,
    opid: Issuer,
    fields: Fields,
}

impl Comparison {
    pub(super) fn read(
        result: &Fields,
        slots: &BTreeMap<String, String>,
        anchor: &str,
    ) -> Option<Self> {
        let cid = Issuer::read(result.get("left")?, "ferc_cid", slots.get("company_id")?)?;
        let opid = Issuer::read(result.get("right")?, "phmsa_opid", slots.get("opid")?)?;
        let cut = result.get("cut")?;
        let decision = slots.get("cut_unix_secs")?;
        let valid = slots.get("valid_at_unix_secs").unwrap_or(decision);
        let same = cid.join.get("entity_id")? == opid.join.get("entity_id")?;
        if result.get("history_id")?.as_str()? != slots.get("history_id")?
            || cut.get("anchor")?.as_str()? != anchor
            || cut.get("at")? != &JsonValue::Number(decision.clone())
            || result.get("valid_at_unix_secs")? != &JsonValue::Number(valid.clone())
            || result.get("join_floor")? != &JsonValue::Number("0.98".into())
            || result.get("same_company")? != &JsonValue::Bool(same)
            || cid
                .links
                .iter()
                .any(|link| opid.links.binary_search(link).is_ok())
        {
            return None;
        }
        Digest::parse_hex(result.get("comparison_digest")?.as_str()?).ok()?;
        let mut fields = Fields::new();
        for key in [
            "same_company",
            "comparison_digest",
            "cut",
            "valid_at_unix_secs",
            "history_id",
            "join_floor",
        ] {
            fields.insert(key.into(), result.get(key)?.clone());
        }
        Some(Self { cid, opid, fields })
    }

    pub(super) fn links(&self, side: &str) -> Option<&[String]> {
        match side {
            "left" => Some(&self.cid.links),
            "right" => Some(&self.opid.links),
            _ => None,
        }
    }

    pub(super) fn accept(&mut self, side: &str, index: usize, result: &Fields) -> Option<()> {
        for key in ["history_id", "cut", "valid_at_unix_secs"] {
            if result.get(key)? != self.fields.get(key)? {
                return None;
            }
        }
        match side {
            "left" => self.cid.accept(index, result),
            "right" => self.opid.accept(index, result),
            _ => None,
        }
    }

    pub(super) fn finish(self, out: &mut Fields) -> Option<String> {
        if self.cid.explained != self.cid.links.len()
            || self.opid.explained != self.opid.links.len()
        {
            return None;
        }
        let verdict = match self.fields.get("same_company")? {
            JsonValue::Bool(true) => "the same company",
            JsonValue::Bool(false) => "different companies",
            _ => return None,
        };
        let human = format!(
            "FERC CID {} and PHMSA OPID {} resolve to {verdict}.\nCID confidence {}. OPID confidence {}. Explained {} supporting links.",
            self.cid.identifier,
            self.opid.identifier,
            self.cid.join.get("confidence")?.as_str()?,
            self.opid.join.get("confidence")?.as_str()?,
            self.cid.explained + self.opid.explained
        );
        out.extend(self.fields);
        out.insert("company_id".into(), JsonValue::string(self.cid.identifier));
        out.insert("opid".into(), JsonValue::string(self.opid.identifier));
        out.insert("cid_join".into(), self.cid.join);
        out.insert("opid_join".into(), self.opid.join);
        Some(human)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Exercise the binding checks in isolation. The admitted history and
    // disclosure engines are exercised together in the Wave 25 daemon test.
    #[test]
    fn selected_links_are_ordered_and_cannot_cross_issuers_or_cuts() {
        let a = "1".repeat(64);
        let b = "2".repeat(64);
        let c = "3".repeat(64);
        let side = |scheme: &str, id: &str, links: &[&str]| {
            let entity = Fields::from([
                ("entity_kind".into(), JsonValue::string("company")),
                ("entity_id".into(), JsonValue::string("one")),
            ]);
            let mut join = entity.clone();
            join.insert("confidence".into(), JsonValue::string("1.000000"));
            join.insert("fingerprint".into(), JsonValue::string("4".repeat(64)));
            join.insert(
                "link_ids".into(),
                JsonValue::Array(links.iter().map(|s| JsonValue::string(*s)).collect()),
            );
            let candidates = links
                .iter()
                .map(|link| {
                    let mut candidate = entity.clone();
                    candidate.insert("state".into(), JsonValue::string("known"));
                    candidate.insert("link_id".into(), JsonValue::string(*link));
                    JsonValue::Object(candidate)
                })
                .collect();
            JsonValue::Object(Fields::from([
                ("scheme".into(), JsonValue::string(scheme)),
                ("identifier".into(), JsonValue::string(id)),
                ("decision_join".into(), JsonValue::Object(join)),
                ("candidates".into(), JsonValue::Array(candidates)),
            ]))
        };
        let slots = BTreeMap::from([
            ("history_id".into(), "h".into()),
            ("company_id".into(), "C000101".into()),
            ("opid".into(), "47".into()),
            ("cut_unix_secs".into(), "10".into()),
        ]);
        let cut = JsonValue::Object(Fields::from([
            ("anchor".into(), JsonValue::string("anchor")),
            ("sequence".into(), JsonValue::unsigned(1)),
            ("at".into(), JsonValue::unsigned(10)),
        ]));
        let pair = Fields::from([
            ("history_id".into(), JsonValue::string("h")),
            ("cut".into(), cut.clone()),
            ("valid_at_unix_secs".into(), JsonValue::unsigned(10)),
            (
                "comparison_digest".into(),
                JsonValue::string("5".repeat(64)),
            ),
            ("join_floor".into(), JsonValue::Number("0.98".into())),
            ("same_company".into(), JsonValue::Bool(true)),
            ("left".into(), side("ferc_cid", "C000101", &[&a, &b])),
            ("right".into(), side("phmsa_opid", "47", &[&c])),
        ]);
        let read = |pair: &Fields| Comparison::read(pair, &slots, "anchor");
        let explain = |scheme, id, link: &str| {
            let JsonValue::Object(mut result) = side(scheme, id, &[link]) else {
                unreachable!()
            };
            for key in ["history_id", "cut", "valid_at_unix_secs"] {
                result.insert(key.into(), pair[key].clone());
            }
            result.insert("cut_anchor_id".into(), JsonValue::string("anchor"));
            let evidence = JsonValue::string("6".repeat(64));
            let Some(JsonValue::Array(candidates)) = result.get_mut("candidates") else {
                unreachable!()
            };
            let JsonValue::Object(candidate) = &mut candidates[0] else {
                unreachable!()
            };
            candidate.insert(
                "evidence_ids".into(),
                JsonValue::Array(vec![evidence.clone()]),
            );
            result.insert(
                "evidence".into(),
                JsonValue::Array(vec![JsonValue::Object(Fields::from([(
                    "evidence_id".into(),
                    evidence,
                )]))]),
            );
            result
        };
        for (field, wrong) in [
            ("history_id", JsonValue::string("other")),
            ("same_company", JsonValue::Bool(false)),
            ("valid_at_unix_secs", JsonValue::unsigned(9)),
            ("join_floor", JsonValue::Number("0.10".into())),
            ("left", side("ferc_cid", "C000101", &[&b, &a])),
            ("left", side("ferc_cid", "C000101", &[&a, &a])),
            ("right", side("phmsa_opid", "47", &[&a])),
            ("right", side("phmsa_opid", "48", &[&c])),
            ("right", side("phmsa_opid", "47", &[])),
        ] {
            let mut altered = pair.clone();
            altered.insert(field.into(), wrong);
            assert!(read(&altered).is_none(), "{field}");
        }
        let mut result = read(&pair).unwrap();
        let first = explain("ferc_cid", "C000101", &a);
        let second = explain("ferc_cid", "C000101", &b);
        let last = explain("phmsa_opid", "47", &c);
        assert!(result.accept("left", 0, &last).is_none());
        assert!(result.accept("left", 0, &second).is_none());
        assert!(result.accept("left", 1, &second).is_none());
        for key in [
            "cut",
            "valid_at_unix_secs",
            "cut_anchor_id",
            "history_id",
            "decision_join",
            "candidates",
            "evidence",
        ] {
            let mut bad = first.clone();
            bad.insert(key.into(), JsonValue::Null);
            assert!(result.accept("left", 0, &bad).is_none(), "{key}");
        }
        let mut output = Fields::new();
        let mut unrelated = first.clone();
        unrelated.insert(
            "evidence".into(),
            JsonValue::Array(vec![JsonValue::Object(Fields::from([(
                "evidence_id".into(),
                JsonValue::string("7".repeat(64)),
            )]))]),
        );
        assert!(result.accept("left", 0, &unrelated).is_none());
        assert!(read(&pair).unwrap().finish(&mut output).is_none());
        assert!(output.is_empty());
        result.accept("left", 0, &first).unwrap();
        assert!(result.accept("left", 0, &first).is_none());
        result.accept("left", 1, &second).unwrap();
        result.accept("right", 0, &last).unwrap();
        assert!(
            result
                .finish(&mut output)
                .unwrap()
                .contains("3 supporting links")
        );
        assert_eq!(output["comparison_digest"], pair["comparison_digest"]);
        assert_eq!(output["same_company"], JsonValue::Bool(true));
    }
}
