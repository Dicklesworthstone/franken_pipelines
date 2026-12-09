//! Compare the six measured Haskett years with an independently captured panel.
use super::*;
use std::io::Read;
use fpline_claim::{FilingFactId, SourceSha256};
use fpline_core::hash::sha256_bytes;
use fpline_units::Rational;
use crate::fuel_inputs::codec::atoms::{array, field, fields, get, i32_value, source, unsigned};
use crate::keystone_inputs::ResolvedKeystone;

#[path = "keystone_dbf.rs"]
mod dbf;
use dbf::KeyFields;

const SCHEMA_V1: &str = "fpline.keystone.oracle/1";
const SCHEMA_V2: &str = "fpline.keystone.oracle/2";
const MAX_ORACLE_BYTES: u64 = 32 * 1024;

struct ExpectedYear {
    source: SourceSha256,
    fact: FilingFactId,
    cer: Rational,
    filed: Rational,
}

struct FrozenPanel {
    digest: SourceSha256,
    mapping: SourceSha256,
    cer: SourceSha256,
    revision: u64,
    legacy_fields: Option<KeyFields>,
    years: BTreeMap<i32, ExpectedYear>,
}

fn ratio(value: Rational) -> String {
    format!("{}/{}", value.numerator(), value.denominator())
}

fn read_ratio(text: &str) -> Option<Rational> {
    let (n, d) = text.split_once('/')?;
    let value = Rational::new(n.parse().ok()?, d.parse().ok()?).ok()?;
    (ratio(value) == text).then_some(value)
}

impl FrozenPanel {
    fn parse(value: &JsonValue, digest: SourceSha256) -> Option<Self> {
        let mut keys = vec!["schema", "mapping_sha256", "cer_sha256", "cer_revision", "relative_tolerance", "years"];
        let legacy_fields = match field(value, "schema").ok()? {
            SCHEMA_V1 => None,
            SCHEMA_V2 => {
                keys.push("legacy_fields");
                Some(KeyFields::parse(value.get("legacy_fields")?)?)
            }
            _ => return None,
        };
        fields(value, &keys).ok()?;
        if field(value, "relative_tolerance").ok()? != "1/100" { return None; }
        let mapping = source(get(value, "mapping_sha256").ok()?).ok()?;
        let cer = source(get(value, "cer_sha256").ok()?).ok()?;
        let revision = unsigned(get(value, "cer_revision").ok()?).ok()?;
        if revision == 0 || [cer, mapping].contains(&digest) { return None; }
        let mut years = BTreeMap::new();
        for row in array(get(value, "years").ok()?, 6).ok()? {
            fields(row, &["year", "filing_sha256", "fact_id", "cer_barrels_exact", "filed_barrels_exact"]).ok()?;
            let year = i32_value(get(row, "year").ok()?).ok()?;
            let expected = ExpectedYear {
                source: source(get(row, "filing_sha256").ok()?).ok()?,
                fact: FilingFactId::parse(field(row, "fact_id").ok()?).ok()?,
                cer: read_ratio(field(row, "cer_barrels_exact").ok()?)?,
                filed: read_ratio(field(row, "filed_barrels_exact").ok()?)?,
            };
            if expected.source == digest || expected.cer.numerator() < 0 || expected.filed.numerator() <= 0
                || years.insert(year, expected).is_some() { return None; }
        }
        if years.keys().copied().ne(2020..=2025) { return None; }
        Some(Self { digest, mapping, cer, revision, legacy_fields, years })
    }

    /// Supporting sources have passed the same retained-cut, content, rights and
    /// material-grant checks as the CER captures inside resolve_keystone.
    fn load(node: &ServiceNode, input: &KeystoneInput, pin: Option<SourceSha256>) -> Option<Self> {
        let mut panel = None;
        for retained in &input.supporting {
            let digest = retained.raw.source_sha256;
            if pin.is_some_and(|expected| expected != digest) { continue; }
            let mut reader = node.cas.open_verified(retained.raw.cas_root).ok()?;
            if reader.manifest().total_bytes > MAX_ORACLE_BYTES { continue; }
            let mut bytes = Vec::new();
            reader.read_to_end(&mut bytes).ok()?;
            if hash(&bytes) != retained.raw.content_digest || &sha256_bytes(&bytes) != digest.as_bytes() { return None; }
            let Ok(value) = json::parse(&bytes) else { continue; };
            if !matches!(value.get("schema").and_then(JsonValue::as_str), Some(SCHEMA_V1 | SCHEMA_V2)) { continue; }
            // An oracle cannot double as the CER capture, schema, mapping or
            // authority for the reported revision and publication time.
            if retained.material.is_none() || digest == input.spec.mapping_source || digest == input.spec.schema.source()
                || input.captures.iter().any(|capture| [capture.source.raw.source_sha256,
                    capture.revision_source, capture.publication_source].contains(&digest))
                || panel.is_some() { return None; }
            panel = Some(Self::parse(&value, digest)?);
        }
        panel
    }

    fn compare(&self, input: &KeystoneInput, resolved: &ResolvedKeystone) -> (bool, bool, JsonValue) {
        let selected = resolved.series.capture();
        let same_sources = self.cer == selected.source_sha256 && self.revision == selected.revision
            && self.mapping == input.spec.mapping_source;
        let mut agrees = same_sources;
        let mut comparisons = Vec::with_capacity(6);
        for (year, expected) in &self.years {
            let annual = resolved.years.get(year);
            let result = annual.and_then(|a| a.result.as_ref().ok());
            let source_matches = result.is_some_and(|r| r.filing.fact().id() == &expected.fact
                && r.filing.fact().source_sha256() == expected.source);
            let amounts_match = result.is_some_and(|r| r.comparison.cer_barrels == expected.cer
                && r.comparison.filed_barrels == expected.filed);
            let meets_tolerance = result.is_some_and(|r| r.comparison.within_one_percent);
            let complete = annual.is_some_and(|a| a.observed_rows == 24 && a.missing_months.is_empty());
            agrees &= complete && source_matches && amounts_match && meets_tolerance;
            comparisons.push(JsonValue::Object(BTreeMap::from([
                ("year".into(), JsonValue::Number(year.to_string())),
                ("expected_filing_sha256".into(), JsonValue::string(expected.source.to_hex())),
                ("expected_fact_id".into(), JsonValue::string(expected.fact.as_str())),
                ("expected_cer_barrels_exact".into(), JsonValue::string(ratio(expected.cer))),
                ("expected_filed_barrels_exact".into(), JsonValue::string(ratio(expected.filed))),
                ("filing_matches".into(), JsonValue::Bool(source_matches)),
                ("volumes_match".into(), JsonValue::Bool(amounts_match)),
                ("complete".into(), JsonValue::Bool(complete)),
                ("within_one_percent".into(), JsonValue::Bool(meets_tolerance)),
            ])));
        }
        (agrees, same_sources, JsonValue::Array(comparisons))
    }
}

impl ServiceNode {
    pub(crate) fn run_keystone_known_answer(&self, session: &VerifiedSession,
        args: &BTreeMap<String, JsonValue>, verb: &str) -> ServiceReply {
        let invalid = || self.reply_refusal_for(Some(session), Some("CELL-FIL"), verb, 201,
            "InvalidKeystoneSelection", "Select the complete six-year Keystone panel using a retained anchor and optional oracle SHA-256.",
            ExitCode::Usage, vec![]);
        if args.keys().any(|key| !matches!(key.as_str(), "id" | "ka_id" | "oracle" | "as_of" | "allow_older_cut"))
            || args.contains_key("id") && args.contains_key("ka_id") { return invalid(); }
        let pin = match args.get("oracle") {
            None | Some(JsonValue::Null) => None,
            Some(JsonValue::String(value)) => match SourceSha256::parse_hex(value) {
                Ok(pin) => Some(pin), Err(_) => return invalid(),
            },
            _ => return invalid(),
        };
        let allow_older = match args.get("allow_older_cut") {
            None | Some(JsonValue::Null) => false, Some(JsonValue::Bool(value)) => *value, _ => return invalid(),
        };
        let unavailable = || self.reply_refusal_for(Some(session), Some("CELL-FIL"), verb, 270, "IndependentReceiptRequired",
            "The independently captured Keystone panel and its original sources are unavailable at this cut under current disclosure policy.",
            ExitCode::DomainLaw, vec![]);
        if self.filing_reads.as_ref().is_none_or(|config| config.keystone_inputs().is_empty()) { return unavailable(); }
        let cut = match self.filing_read_cut(session, verb, args, allow_older) {
            Ok(cut) => cut, Err(reply) => return *reply,
        };
        let Some(anchor) = self.anchor_at(&cut.anchor_id) else { return unavailable(); };
        let comparison = self.with_filing_read_context(session, verb, |registry, reader, context, _, _| {
            let input = self.configured_keystone_input(reader)?;
            let Projected::Visible((resolved, original)) = crate::keystone_inputs::resolve_keystone_with_legacy_source(
                &self.ledger, &self.cas, input, &reader.scope, anchor, registry, context).ok()? else { return None; };
            let frozen = FrozenPanel::load(self, input, pin)?;
            let physical = match &frozen.legacy_fields {
                Some(keys) => keys.verify(self, &resolved, original.as_ref(), &reader.scope, anchor, context)?,
                None => false,
            };
            let (matches_oracle, same_sources, comparisons) = frozen.compare(input, &resolved);
            let conforms = matches_oracle && physical;
            let (mut data, _) = crate::keystone_wire::keystone_data(input, &resolved, 2025, context)?;
            data.insert("ka_id".into(), JsonValue::string("KA-RB-03"));
            data.insert("oracle_sha256".into(), JsonValue::string(frozen.digest.to_hex()));
            data.insert("conforms".into(), JsonValue::Bool(conforms));
            data.insert("annual_comparison_conforms".into(), JsonValue::Bool(matches_oracle));
            data.insert("physical_key_verified".into(), JsonValue::Bool(physical));
            data.insert("same_panel_sources".into(), JsonValue::Bool(same_sources));
            data.insert("relative_tolerance".into(), JsonValue::string("1/100"));
            data.insert("oracle_comparisons".into(), comparisons);
            Some((conforms, data))
        });
        let (conforms, data) = match comparison {
            Ok(Some(value)) => value, Ok(None) => return self.filing_reply_at_cut(unavailable(), &cut),
            Err(reply) => return self.filing_reply_at_cut(*reply, &cut),
        };
        if json::encode_object(&data).map_or(true, |bytes| bytes.len() > MAX_REPLY_BYTES) {
            let reply = self.reply_refusal_for(Some(session), Some("CELL-FIL"), verb, 201, "KeystoneViewTooLarge",
                "The six-year Keystone comparison exceeds the response size bound.", ExitCode::DomainLaw, vec![]);
            return self.filing_reply_at_cut(reply, &cut);
        }
        if conforms {
            return self.reply_ok(verb, Some(cut.anchor_id), data,
                "All six Keystone years agree with the captured filing and CER volumes and meet the one-percent reconciliation tolerance.".into());
        }
        let mut reply = self.reply_refusal_for(Some(session), Some("CELL-FIL"), verb, 270,
            "KeystoneComparisonMismatch", "The measured Keystone panel is incomplete or differs from its frozen comparison. Inspect the annual evidence.",
            ExitCode::DomainLaw, vec![]);
        let mut fields = reply.envelope.data().clone(); fields.extend(data);
        reply.envelope = rebuild(&reply.envelope, Some(&cut.anchor_id), fields);
        reply
    }
}
