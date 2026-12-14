//! Pure deterministic JSON codec and runner for `BD-051` harvested vintage queries
//! (`survey.vintage.list`, `survey.vintage.diff`, `survey.vintage.get`).
//!
//! Keeps `fpline-service` handlers minimal while executing the full `fpline-harvest::vintage`
//! engine (`VintageSeriesStore`, four §47.7 coordinates, amendment graphs, `SchemaFingerprint`
//! quarantine `FPLINE-REF-242`, freshness vs. transport health `FPLINE-REF-241`, EBB posting
//! class `FPLINE-REF-245`, provenance `FPLINE-REF-246`, re-parse `FPLINE-REF-247`, lookahead
//! `FPLINE-REF-208`, unspecified vintage `FPLINE-REF-221`, conflict `FPLINE-REF-207`, and
//! `KA-DATA-04` gate refusal `FPLINE-REF-614`).

use std::collections::BTreeSet;

use fpline_claim::SourceSha256;
use fpline_core::Digest;
use fpline_formats::json::{Value, encode_sorted, parse};
use fpline_harvest::vintage::{
    AdmissionCoordinate, AmendmentEdge, AmendmentScope, AsOfQueryOptions, AsOfReadMode,
    AsOfResolution, AvailabilityWindow, FactDisposition, HarvestEvidenceClass, HarvestFactRecord,
    HarvestVintagePolicy, ProvenanceChain, ReadLabel, ReportingInterval, SchemaStructure,
    SourceFreshnessPolicy, VintageDiffEntry, VintageError, VintageSeriesKey, VintageSeriesStore,
};
use fpline_registry::open_queue::parse_iso_timestamp_unix_secs;
use fpline_time::Instant;

fn inv(field: &'static str, reason: &'static str) -> VintageError {
    VintageError::Invalid { field, reason }
}

fn req_str<'a>(obj: &'a Value, key: &'static str) -> Result<&'a str, VintageError> {
    obj.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| inv(key, "expected non-empty string"))
}

fn opt_str<'a>(obj: &'a Value, key: &'static str) -> Result<Option<&'a str>, VintageError> {
    match obj.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => {
            let t = s.trim();
            if t.is_empty() { Ok(None) } else { Ok(Some(t)) }
        }
        Some(_) => Err(inv(key, "expected string or null")),
    }
}

fn opt_bool(obj: &Value, key: &'static str, default: bool) -> Result<bool, VintageError> {
    match obj.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(Value::Bool(b)) => Ok(*b),
        Some(_) => Err(inv(key, "expected boolean")),
    }
}

fn req_i64(obj: &Value, key: &'static str) -> Result<i64, VintageError> {
    match obj.get(key) {
        Some(Value::Number(s) | Value::String(s)) => {
            s.trim().parse::<i64>().map_err(|_| inv(key, "expected i64"))
        }
        _ => Err(inv(key, "missing integer")),
    }
}

fn opt_i64(obj: &Value, key: &'static str) -> Result<Option<i64>, VintageError> {
    match obj.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Number(s) | Value::String(s)) => s
            .trim()
            .parse::<i64>()
            .map(Some)
            .map_err(|_| inv(key, "expected i64")),
        Some(_) => Err(inv(key, "expected integer or null")),
    }
}

fn req_u64(obj: &Value, key: &'static str) -> Result<u64, VintageError> {
    match obj.get(key) {
        Some(Value::Number(s) | Value::String(s)) => {
            s.trim().parse::<u64>().map_err(|_| inv(key, "expected u64"))
        }
        _ => Err(inv(key, "missing unsigned integer")),
    }
}

fn opt_u64(obj: &Value, key: &'static str) -> Result<Option<u64>, VintageError> {
    match obj.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Number(s) | Value::String(s)) => s
            .trim()
            .parse::<u64>()
            .map(Some)
            .map_err(|_| inv(key, "expected u64")),
        Some(_) => Err(inv(key, "expected unsigned integer or null")),
    }
}

fn parse_timestamp_value(v: &Value, field: &'static str) -> Result<Instant, VintageError> {
    match v {
        Value::Number(s) => s
            .trim()
            .parse::<i64>()
            .map(Instant::from_unix_seconds)
            .map_err(|_| inv(field, "expected unix seconds integer")),
        Value::String(s) => {
            let t = s.trim();
            if let Ok(sec) = t.parse::<i64>() {
                return Ok(Instant::from_unix_seconds(sec));
            }
            parse_iso_timestamp_unix_secs(t)
                .map(Instant::from_unix_seconds)
                .map_err(|_| inv(field, "expected unix seconds or ISO-8601 UTC date/timestamp"))
        }
        _ => Err(inv(field, "expected unix seconds or ISO-8601 string")),
    }
}

fn req_digest(obj: &Value, key: &'static str) -> Result<Digest, VintageError> {
    let hex = req_str(obj, key)?;
    Digest::parse_hex(hex).map_err(|_| inv(key, "expected 64-hex BLAKE3 digest"))
}

fn req_sha256(obj: &Value, key: &'static str) -> Result<SourceSha256, VintageError> {
    let hex = req_str(obj, key)?;
    SourceSha256::parse_hex(hex).map_err(|_| inv(key, "expected 64-hex SHA-256 digest"))
}

fn parse_series_key(root: &Value) -> Result<VintageSeriesKey, VintageError> {
    let src = root.get("series").filter(|v| matches!(v, Value::Object(_))).unwrap_or(root);
    let key = VintageSeriesKey {
        source_key: req_str(src, "source_key")?.to_owned(),
        respondent_id: req_str(src, "respondent_id")?.to_owned(),
        schedule: req_str(src, "schedule")?.to_owned(),
        concept_or_line: req_str(src, "concept_or_line")?.to_owned(),
        period_key: req_str(src, "period_key")?.to_owned(),
    };
    key.validate()?;
    Ok(key)
}

fn parse_schema_structure(v: &Value) -> Result<SchemaStructure, VintageError> {
    match req_str(v, "kind")? {
        "tabular" => {
            let Some(Value::Array(cols)) = v.get("columns") else {
                return Err(inv("columns", "tabular schema requires columns array"));
            };
            let mut out = Vec::with_capacity(cols.len());
            for item in cols {
                match item {
                    Value::Array(pair) if pair.len() == 2 => {
                        let n = pair[0].as_str().ok_or_else(|| inv("columns", "column name must be string"))?;
                        let t = pair[1].as_str().ok_or_else(|| inv("columns", "column type must be string"))?;
                        out.push((n.to_owned(), t.to_owned()));
                    }
                    Value::Object(_) => {
                        out.push((req_str(item, "name")?.to_owned(), req_str(item, "type")?.to_owned()));
                    }
                    _ => return Err(inv("columns", "column entry must be [name, type] or {name, type}")),
                }
            }
            Ok(SchemaStructure::Tabular { columns: out })
        }
        "xbrl_taxonomy" => Ok(SchemaStructure::XbrlTaxonomy {
            taxonomy_version: req_str(v, "taxonomy_version")?.to_owned(),
            entry_point: req_str(v, "entry_point")?.to_owned(),
        }),
        "json_key_set" => {
            let Some(Value::Array(keys)) = v.get("keys") else {
                return Err(inv("keys", "json_key_set schema requires keys array"));
            };
            let mut set = BTreeSet::new();
            for k in keys {
                let s = k.as_str().ok_or_else(|| inv("keys", "json key must be string"))?;
                set.insert(s.to_owned());
            }
            Ok(SchemaStructure::JsonKeySet { keys: set })
        }
        _ => Err(inv("kind", "schema structure kind must be tabular|xbrl_taxonomy|json_key_set")),
    }
}

fn parse_evidence_class(s: &str) -> Result<HarvestEvidenceClass, VintageError> {
    match s {
        "official_filing" => Ok(HarvestEvidenceClass::OfficialFiling),
        "published_series" => Ok(HarvestEvidenceClass::PublishedSeries),
        "measured" => Ok(HarvestEvidenceClass::Measured),
        "scheduled_posting" => Ok(HarvestEvidenceClass::ScheduledPosting),
        "reported_staging_only" => Ok(HarvestEvidenceClass::ReportedStagingOnly),
        _ => Err(inv("evidence_class", "unknown evidence_class")),
    }
}

fn encode_evidence_class(c: HarvestEvidenceClass) -> &'static str {
    match c {
        HarvestEvidenceClass::OfficialFiling => "official_filing",
        HarvestEvidenceClass::PublishedSeries => "published_series",
        HarvestEvidenceClass::Measured => "measured",
        HarvestEvidenceClass::ScheduledPosting => "scheduled_posting",
        HarvestEvidenceClass::ReportedStagingOnly => "reported_staging_only",
    }
}

fn parse_disposition(v: &Value) -> Result<FactDisposition, VintageError> {
    match req_str(v, "kind")? {
        "value" => Ok(FactDisposition::Value {
            raw_token: req_str(v, "raw_token")?.to_owned(),
            unit: req_str(v, "unit")?.to_owned(),
            canonical_value: req_str(v, "canonical_value")?.to_owned(),
        }),
        "explicit_nil" => Ok(FactDisposition::ExplicitNil),
        "withdrawn" => Ok(FactDisposition::Withdrawn {
            reason: req_str(v, "reason")?.to_owned(),
        }),
        _ => Err(inv("disposition", "disposition kind must be value|explicit_nil|withdrawn")),
    }
}

fn encode_disposition(d: &FactDisposition) -> Value {
    match d {
        FactDisposition::Value { raw_token, unit, canonical_value } => Value::Object(vec![
            ("kind".into(), Value::string("value")),
            ("raw_token".into(), Value::string(raw_token)),
            ("unit".into(), Value::string(unit)),
            ("canonical_value".into(), Value::string(canonical_value)),
        ]),
        FactDisposition::ExplicitNil => Value::Object(vec![("kind".into(), Value::string("explicit_nil"))]),
        FactDisposition::Withdrawn { reason } => Value::Object(vec![
            ("kind".into(), Value::string("withdrawn")),
            ("reason".into(), Value::string(reason)),
        ]),
    }
}

fn parse_provenance(v: &Value) -> Result<ProvenanceChain, VintageError> {
    let mut transform_chain = Vec::new();
    if let Some(tc) = v.get("transform_chain") {
        match tc {
            Value::Null => {}
            Value::Array(arr) => {
                for item in arr {
                    let s = item
                        .as_str()
                        .ok_or_else(|| inv("transform_chain", "transform step must be string"))?;
                    transform_chain.push(s.to_owned());
                }
            }
            _ => return Err(inv("transform_chain", "transform_chain must be array or null")),
        }
    }
    Ok(ProvenanceChain {
        raw_sha256: req_sha256(v, "raw_sha256")?,
        cas_blake3: req_digest(v, "cas_blake3")?,
        harvest_receipt_digest: req_digest(v, "harvest_receipt_digest")?,
        parser_id: req_str(v, "parser_id")?.to_owned(),
        parser_version: req_str(v, "parser_version")?.to_owned(),
        locator: req_str(v, "locator")?.to_owned(),
        raw_token: req_str(v, "raw_token")?.to_owned(),
        unit: req_str(v, "unit")?.to_owned(),
        transform_chain,
    })
}

fn encode_provenance(p: &ProvenanceChain) -> Value {
    Value::Object(vec![
        ("raw_sha256".into(), Value::string(p.raw_sha256.to_hex())),
        ("cas_blake3".into(), Value::string(p.cas_blake3.to_hex())),
        ("harvest_receipt_digest".into(), Value::string(p.harvest_receipt_digest.to_hex())),
        ("parser_id".into(), Value::string(&p.parser_id)),
        ("parser_version".into(), Value::string(&p.parser_version)),
        ("locator".into(), Value::string(&p.locator)),
        ("raw_token".into(), Value::string(&p.raw_token)),
        ("unit".into(), Value::string(&p.unit)),
        (
            "transform_chain".into(),
            Value::Array(p.transform_chain.iter().map(Value::string).collect()),
        ),
    ])
}

fn parse_availability_window(
    parent: &Value,
    field: &'static str,
) -> Result<Option<AvailabilityWindow>, VintageError> {
    match parent.get(field) {
        None | Some(Value::Null) => Ok(None),
        Some(v @ (Value::Number(_) | Value::String(_))) => {
            let inst = parse_timestamp_value(v, field)?;
            Ok(Some(AvailabilityWindow::exact(inst.unix_seconds())))
        }
        Some(obj @ Value::Object(_)) => Ok(Some(AvailabilityWindow::new(
            req_i64(obj, "earliest_unix_secs")?,
            req_i64(obj, "latest_unix_secs")?,
        )?)),
        Some(_) => Err(inv(field, "invalid availability window")),
    }
}

fn encode_availability_window(window: Option<AvailabilityWindow>) -> Value {
    match window {
        None => Value::Null,
        Some(w) => Value::Object(vec![
            ("earliest_unix_secs".into(), Value::Number(w.earliest_unix_secs.to_string())),
            ("latest_unix_secs".into(), Value::Number(w.latest_unix_secs.to_string())),
        ]),
    }
}

fn parse_fact(item: &Value) -> Result<HarvestFactRecord, VintageError> {
    let series = parse_series_key(item)?;
    let vintage_id = req_str(item, "vintage_id")?.to_owned();
    let is_original = opt_bool(item, "is_original", false)?;
    let ri = item
        .get("reporting_interval")
        .ok_or_else(|| inv("reporting_interval", "missing reporting_interval"))?;
    let reporting_interval =
        ReportingInterval::new(req_i64(ri, "start_unix_secs")?, req_i64(ri, "end_unix_secs")?)?;
    let public_availability = parse_availability_window(item, "public_availability")?;
    let private_receipt_lag_secs = opt_i64(item, "private_receipt_lag_secs")?;
    let posting_deadline_unix_secs = opt_i64(item, "posting_deadline_unix_secs")?;
    let retrieved_at = match item.get("retrieved_at_unix_secs").or_else(|| item.get("retrieved_at")) {
        Some(v) => parse_timestamp_value(v, "retrieved_at_unix_secs")?,
        None => return Err(inv("retrieved_at_unix_secs", "missing retrieved_at_unix_secs")),
    };
    let adm = item
        .get("admission")
        .ok_or_else(|| inv("admission", "missing admission coordinate"))?;
    let admission = AdmissionCoordinate {
        parser_id: req_str(adm, "parser_id")?.to_owned(),
        parser_version: req_str(adm, "parser_version")?.to_owned(),
        admission_seq: req_u64(adm, "admission_seq")?,
        anchor_id: req_str(adm, "anchor_id")?.to_owned(),
        available_to_decider: parse_availability_window(adm, "available_to_decider")?,
    };
    let evidence_class = parse_evidence_class(req_str(item, "evidence_class")?)?;
    let schema_fingerprint = match item.get("schema_structure") {
        Some(st) if !matches!(st, Value::Null) => parse_schema_structure(st)?.structure_hash()?,
        _ => req_digest(item, "schema_fingerprint")?,
    };
    let disp_v = item
        .get("disposition")
        .ok_or_else(|| inv("disposition", "missing disposition"))?;
    let disposition = parse_disposition(disp_v)?;
    let provenance = match item.get("provenance") {
        None | Some(Value::Null) => None,
        Some(pv) => Some(parse_provenance(pv)?),
    };
    let mut order_refs = BTreeSet::new();
    if let Some(ores) = item.get("order_refs").filter(|v| !matches!(v, Value::Null)) {
        let Value::Array(arr) = ores else {
            return Err(inv("order_refs", "order_refs must be array"));
        };
        for o in arr {
            let s = o.as_str().ok_or_else(|| inv("order_refs", "order_ref must be string"))?;
            order_refs.insert(s.to_owned());
        }
    }
    Ok(HarvestFactRecord {
        series,
        vintage_id,
        is_original,
        reporting_interval,
        public_availability,
        private_receipt_lag_secs,
        posting_deadline_unix_secs,
        retrieved_at,
        admission,
        evidence_class,
        schema_fingerprint,
        disposition,
        provenance,
        order_refs,
    })
}

fn parse_amendment(item: &Value) -> Result<AmendmentEdge, VintageError> {
    let scope = match item.get("scope") {
        Some(Value::String(s)) if s == "full_replacement" => AmendmentScope::FullReplacement,
        Some(Value::String(s)) if s == "ambiguous" => AmendmentScope::Ambiguous,
        Some(Value::Object(entries)) => {
            let ns = entries
                .iter()
                .find(|(k, _)| k == "named_schedules")
                .map(|(_, v)| v)
                .ok_or_else(|| inv("scope", "scope object requires named_schedules array"))?;
            let Value::Array(arr) = ns else {
                return Err(inv("scope", "named_schedules must be array"));
            };
            let mut set = BTreeSet::new();
            for s in arr {
                let name = s.as_str().ok_or_else(|| inv("scope", "schedule must be string"))?;
                set.insert(name.to_owned());
            }
            AmendmentScope::NamedSchedules(set)
        }
        _ => {
            return Err(inv(
                "scope",
                "scope must be full_replacement|ambiguous|{named_schedules:[...]}",
            ));
        }
    };
    Ok(AmendmentEdge {
        source_key: req_str(item, "source_key")?.to_owned(),
        respondent_id: req_str(item, "respondent_id")?.to_owned(),
        from_vintage_id: req_str(item, "from_vintage_id")?.to_owned(),
        to_vintage_id: req_str(item, "to_vintage_id")?.to_owned(),
        scope,
        recorded_at_seq: req_u64(item, "recorded_at_seq")?,
    })
}

fn bundle_root<'a>(root: &'a Value) -> &'a Value {
    root.get("bundle")
        .filter(|v| matches!(v, Value::Object(_)))
        .unwrap_or(root)
}

fn build_store(root: &Value, cut: Option<u64>) -> Result<(VintageSeriesStore, usize, usize), VintageError> {
    if !matches!(root.get("bundle"), None | Some(Value::Object(_))) {
        return Err(inv("bundle", "expected object"));
    }
    let src = bundle_root(root);
    let mut store = VintageSeriesStore::new();
    for flag in [root.get("ka_data_04_failed"), src.get("ka_data_04_failed")] {
        match flag {
            Some(Value::Bool(true)) => store.set_ka_data_04_failure(Some("KA-DATA-04 failed")),
            Some(Value::String(s)) if !s.trim().is_empty() => {
                store.set_ka_data_04_failure(Some("KA-DATA-04 failed"));
            }
            None | Some(Value::Null) | Some(Value::Bool(false)) => {}
            Some(_) => return Err(inv("ka_data_04_failed", "expected bool or string")),
        }
    }
    if let Some(schemas) = src.get("admitted_schemas").or_else(|| root.get("admitted_schemas")).filter(|v| !matches!(v, Value::Null)) {
        let Value::Array(arr) = schemas else {
            return Err(inv("admitted_schemas", "must be array"));
        };
        for item in arr {
            let source_key = req_str(item, "source_key")?;
            let st_v = item
                .get("structure")
                .ok_or_else(|| inv("structure", "missing schema structure"))?;
            let structure = parse_schema_structure(st_v)?;
            let seen_at = match item.get("seen_at_unix_secs").or_else(|| item.get("seen_at")) {
                Some(v) => parse_timestamp_value(v, "seen_at_unix_secs")?,
                None => Instant::from_unix_seconds(1_700_000_000),
            };
            let golden_digest = req_digest(item, "golden_digest")?;
            store.register_admitted_schema(source_key, &structure, seen_at, golden_digest)?;
        }
    }
    if let Some(policies) = src
        .get("freshness_policies")
        .or_else(|| root.get("freshness_policies"))
        .filter(|v| !matches!(v, Value::Null))
    {
        let Value::Array(arr) = policies else {
            return Err(inv("freshness_policies", "must be array"));
        };
        for item in arr {
            let source_key = req_str(item, "source_key")?;
            let pol = SourceFreshnessPolicy::new(
                req_i64(item, "expected_window_secs")?,
                req_i64(item, "tolerance_secs")?,
            )?;
            store.set_freshness_policy(source_key, pol)?;
        }
    }
    if let Some(events) = src
        .get("transport_events")
        .or_else(|| root.get("transport_events"))
        .filter(|v| !matches!(v, Value::Null))
    {
        let Value::Array(arr) = events else {
            return Err(inv("transport_events", "must be array"));
        };
        for item in arr {
            if let Some(seq) = opt_u64(item, "seq")? && cut.is_some_and(|limit| seq > limit) {
                continue;
            }
            let source_key = req_str(item, "source_key")?;
            let at = match item.get("at_unix_secs").or_else(|| item.get("at")) {
                Some(v) => parse_timestamp_value(v, "at_unix_secs")?,
                None => return Err(inv("at_unix_secs", "missing transport event timestamp")),
            };
            match req_str(item, "kind")? {
                "not_modified" => store.record_transport_not_modified(source_key, at)?,
                "complete_coverage" => {
                    let mut missing = BTreeSet::new();
                    if let Some(mw) = item.get("missing_windows").filter(|v| !matches!(v, Value::Null)) {
                        let Value::Array(marr) = mw else {
                            return Err(inv("missing_windows", "must be array"));
                        };
                        for w in marr {
                            let s = w.as_str().ok_or_else(|| inv("missing_windows", "window must be string"))?;
                            missing.insert(s.to_owned());
                        }
                    }
                    store.record_complete_coverage(source_key, at, missing)?;
                }
                _ => return Err(inv("kind", "transport_events kind must be not_modified|complete_coverage")),
            }
        }
    }
    let mut quarantined_count = 0usize;
    let mut fact_count = 0usize;
    if let Some(facts) = src.get("facts").or_else(|| root.get("facts")).filter(|v| !matches!(v, Value::Null)) {
        let Value::Array(arr) = facts else {
            return Err(inv("facts", "facts must be array"));
        };
        for item in arr {
            let rec = parse_fact(item)?;
            let (_, quarantined) = store.ingest_fact(rec)?;
            fact_count += 1;
            if quarantined {
                quarantined_count += 1;
            }
        }
    }
    if let Some(amendments) = src.get("amendments").or_else(|| root.get("amendments")).filter(|v| !matches!(v, Value::Null)) {
        let Value::Array(arr) = amendments else {
            return Err(inv("amendments", "amendments must be array"));
        };
        for item in arr {
            let edge = parse_amendment(item)?;
            if cut.is_none_or(|limit| edge.recorded_at_seq <= limit) {
                store.record_amendment(edge)?;
            }
        }
    }
    if let Some(revals) = src.get("revalidations").or_else(|| root.get("revalidations")).filter(|v| !matches!(v, Value::Null)) {
        let Value::Array(arr) = revals else {
            return Err(inv("revalidations", "revalidations must be array"));
        };
        for item in arr {
            let source_key = req_str(item, "source_key")?;
            let sh = if let Some(st) = item.get("structure") {
                parse_schema_structure(st)?.structure_hash()?
            } else {
                req_digest(item, "structure_hash")?
            };
            let golden_pass_digest = req_digest(item, "golden_pass_digest")?;
            let at = match item.get("at_unix_secs").or_else(|| item.get("at")) {
                Some(v) => parse_timestamp_value(v, "at_unix_secs")?,
                None => Instant::from_unix_seconds(1_700_000_000),
            };
            let seq = req_u64(item, "seq")?;
            if cut.is_none_or(|limit| seq <= limit) {
                store.revalidate_schema(source_key, sh, golden_pass_digest, at, seq)?;
            }
        }
    }
    Ok((store, fact_count, quarantined_count))
}

fn parse_policy(root: &Value) -> Result<Option<HarvestVintagePolicy>, VintageError> {
    let Some(s) = opt_str(root, "policy")? else {
        return Ok(None);
    };
    match s {
        "as_originally_filed" | "AsOriginallyFiled" => Ok(Some(HarvestVintagePolicy::AsOriginallyFiled)),
        "latest_as_known_at" | "LatestAsKnownAt" => Ok(Some(HarvestVintagePolicy::LatestAsKnownAt)),
        other => {
            if let Some(order) = other
                .strip_prefix("as_used_by:")
                .or_else(|| other.strip_prefix("AsUsedBy:"))
            {
                let ord = order.trim();
                if ord.is_empty() {
                    return Err(inv("policy", "as_used_by:<order> requires non-empty order id"));
                }
                Ok(Some(HarvestVintagePolicy::AsUsedByOrder(ord.to_owned())))
            } else {
                Err(inv(
                    "policy",
                    "policy must be as_originally_filed|latest_as_known_at|as_used_by:<order>",
                ))
            }
        }
    }
}

fn encode_fact_record(rec: &HarvestFactRecord) -> Result<Value, VintageError> {
    let pub_av = encode_availability_window(rec.public_availability);
    let decider_av = encode_availability_window(rec.admission.available_to_decider);
    let prov = match &rec.provenance {
        None => Value::Null,
        Some(p) => encode_provenance(p),
    };
    let reparse_hex = rec.reparse_digest()?.to_hex();
    Ok(Value::Object(vec![
        ("series_key".into(), Value::string(rec.series.display_key())),
        ("source_key".into(), Value::string(&rec.series.source_key)),
        ("respondent_id".into(), Value::string(&rec.series.respondent_id)),
        ("schedule".into(), Value::string(&rec.series.schedule)),
        ("concept_or_line".into(), Value::string(&rec.series.concept_or_line)),
        ("period_key".into(), Value::string(&rec.series.period_key)),
        ("vintage_id".into(), Value::string(&rec.vintage_id)),
        ("is_original".into(), Value::Bool(rec.is_original)),
        (
            "reporting_interval".into(),
            Value::Object(vec![
                ("start_unix_secs".into(), Value::Number(rec.reporting_interval.start_unix_secs.to_string())),
                ("end_unix_secs".into(), Value::Number(rec.reporting_interval.end_unix_secs.to_string())),
            ]),
        ),
        ("public_availability".into(), pub_av),
        (
            "private_receipt_lag_secs".into(),
            rec.private_receipt_lag_secs
                .map_or(Value::Null, |n| Value::Number(n.to_string())),
        ),
        (
            "posting_deadline_unix_secs".into(),
            rec.posting_deadline_unix_secs
                .map_or(Value::Null, |n| Value::Number(n.to_string())),
        ),
        (
            "retrieved_at_unix_secs".into(),
            Value::Number(rec.retrieved_at.unix_seconds().to_string()),
        ),
        (
            "admission".into(),
            Value::Object(vec![
                ("parser_id".into(), Value::string(&rec.admission.parser_id)),
                ("parser_version".into(), Value::string(&rec.admission.parser_version)),
                ("admission_seq".into(), Value::Number(rec.admission.admission_seq.to_string())),
                ("anchor_id".into(), Value::string(&rec.admission.anchor_id)),
                ("available_to_decider".into(), decider_av),
            ]),
        ),
        ("evidence_class".into(), Value::string(encode_evidence_class(rec.evidence_class))),
        ("schema_fingerprint".into(), Value::string(rec.schema_fingerprint.to_hex())),
        ("disposition".into(), encode_disposition(&rec.disposition)),
        ("provenance".into(), prov),
        (
            "order_refs".into(),
            Value::Array(rec.order_refs.iter().map(Value::string).collect()),
        ),
        ("canonical_digest".into(), Value::string(rec.canonical_digest().to_hex())),
        ("reparse_digest".into(), Value::string(reparse_hex)),
    ]))
}

fn encode_diff_entry(d: &VintageDiffEntry) -> Value {
    Value::Object(vec![
        ("schedule".into(), Value::string(&d.schedule)),
        ("concept_or_line".into(), Value::string(&d.concept_or_line)),
        ("period_key".into(), Value::string(&d.period_key)),
        (
            "from_disposition".into(),
            d.from_disposition.as_ref().map_or(Value::Null, encode_disposition),
        ),
        (
            "to_disposition".into(),
            d.to_disposition.as_ref().map_or(Value::Null, encode_disposition),
        ),
    ])
}

/// Execute `survey.vintage.list` over a JSON request object.
pub fn run_vintage_list_json(raw_args: &[u8]) -> Result<Vec<u8>, VintageError> {
    let root = parse(raw_args).map_err(|_| inv("args", "invalid JSON"))?;
    let series = parse_series_key(&root)?;
    let (store, ingested_facts, quarantined_facts) = build_store(&root, None)?;
    let vintages = store.list_vintages(&series);
    let mut fields = vec![
        ("series_key".into(), Value::string(series.display_key())),
        ("source_key".into(), Value::string(&series.source_key)),
        ("vintages".into(), Value::Array(vintages.iter().map(Value::string).collect())),
        ("vintage_count".into(), Value::Number(vintages.len().to_string())),
        ("ingested_fact_count".into(), Value::Number(ingested_facts.to_string())),
        ("quarantined_fact_count".into(), Value::Number(quarantined_facts.to_string())),
        ("delta_count".into(), Value::Number(store.deltas().len().to_string())),
        (
            "canonical_chain_digest".into(),
            Value::string(store.canonical_chain_digest().to_hex()),
        ),
    ];
    if let Some(th) = store.transport_health(&series.source_key) {
        fields.push((
            "transport_health".into(),
            Value::Object(vec![
                (
                    "last_http_200_unix_secs".into(),
                    th.last_http_200_at
                        .map_or(Value::Null, |t| Value::Number(t.unix_seconds().to_string())),
                ),
                (
                    "last_http_304_unix_secs".into(),
                    th.last_http_304_at
                        .map_or(Value::Null, |t| Value::Number(t.unix_seconds().to_string())),
                ),
                (
                    "unchanged_payload_count".into(),
                    Value::Number(th.unchanged_payload_count.to_string()),
                ),
            ]),
        ));
    }
    if let Some(cov) = store.dataset_coverage(&series.source_key) {
        fields.push((
            "dataset_coverage".into(),
            Value::Object(vec![
                (
                    "last_complete_validated_unix_secs".into(),
                    cov.last_complete_validated_at
                        .map_or(Value::Null, |t| Value::Number(t.unix_seconds().to_string())),
                ),
                (
                    "missing_windows".into(),
                    Value::Array(cov.missing_windows.iter().map(Value::string).collect()),
                ),
            ]),
        ));
    }
    encode_sorted(&Value::Object(fields)).map_err(|_| inv("response", "failed encoding response"))
}

/// Execute `survey.vintage.diff` over a JSON request object.
pub fn run_vintage_diff_json(raw_args: &[u8]) -> Result<Vec<u8>, VintageError> {
    let root = parse(raw_args).map_err(|_| inv("args", "invalid JSON"))?;
    let source_key = req_str(&root, "source_key")?;
    let respondent_id = req_str(&root, "respondent_id")?;
    let from_vintage = opt_str(&root, "from_vintage")?
        .or(opt_str(&root, "from")?)
        .ok_or_else(|| inv("from_vintage", "missing from_vintage (or from)"))?;
    let to_vintage = opt_str(&root, "to_vintage")?
        .or(opt_str(&root, "to")?)
        .ok_or_else(|| inv("to_vintage", "missing to_vintage (or to)"))?;
    let (store, _, _) = build_store(&root, None)?;
    let diffs = store.checked_diff_vintages(source_key, respondent_id, from_vintage, to_vintage)?;
    let out = Value::Object(vec![
        ("source_key".into(), Value::string(source_key)),
        ("respondent_id".into(), Value::string(respondent_id)),
        ("from_vintage".into(), Value::string(from_vintage)),
        ("to_vintage".into(), Value::string(to_vintage)),
        ("diff_count".into(), Value::Number(diffs.len().to_string())),
        ("diffs".into(), Value::Array(diffs.iter().map(encode_diff_entry).collect())),
        (
            "canonical_chain_digest".into(),
            Value::string(store.canonical_chain_digest().to_hex()),
        ),
    ]);
    encode_sorted(&out).map_err(|_| inv("response", "failed encoding response"))
}

/// Execute `survey.vintage.get` (`--as-of`) over a JSON request object.
pub fn run_vintage_get_json(raw_args: &[u8], default_cut_seq: u64) -> Result<Vec<u8>, VintageError> {
    let root = parse(raw_args).map_err(|_| inv("args", "invalid JSON"))?;
    let series = parse_series_key(&root)?;
    let as_of_val = root
        .get("as_of")
        .or_else(|| root.get("as_of_unix_secs"))
        .ok_or_else(|| inv("as_of", "survey vintage get requires --as-of <unix_secs|ISO-8601>"))?;
    let as_of = parse_timestamp_value(as_of_val, "as_of")?;
    if let Some(alias) = root.get("as_of_unix_secs")
        && parse_timestamp_value(alias, "as_of_unix_secs")? != as_of
    {
        return Err(inv("as_of", "as_of and as_of_unix_secs disagree"));
    }
    let read_mode = opt_str(&root, "read_mode")?.unwrap_or("operational");
    let force_vintage = opt_str(&root, "force_vintage")?.map(ToOwned::to_owned);
    let requested_cut = opt_u64(&root, "cut_seq")?;
    let cut_seq = requested_cut.unwrap_or(default_cut_seq);
    let mode = match read_mode {
        "operational" | "operational_as_known_at" if cut_seq > default_cut_seq => {
            return Err(VintageError::AvailabilityLookahead {
                vintage_id: force_vintage.unwrap_or_else(|| "cut_seq".to_owned()),
                reason: "cut_seq exceeds the selected CELL-SRC anchor",
            });
        }
        "operational" | "operational_as_known_at" => AsOfReadMode::OperationalAsKnownAt {
            cut_seq,
            decision_time: as_of,
            force_vintage,
        },
        "historical" | "historical_public_as_of" | "historical_public_reconstruction" => {
            if force_vintage.is_some() {
                return Err(inv(
                    "force_vintage",
                    "force_vintage applies only to operational read_mode",
                ));
            }
            AsOfReadMode::HistoricalPublicAsOf { public_time: as_of }
        }
        _ => return Err(inv("read_mode", "read_mode must be operational|historical")),
    };

    let cut = match &mode {
        AsOfReadMode::OperationalAsKnownAt { cut_seq, .. } => Some(*cut_seq),
        AsOfReadMode::HistoricalPublicAsOf { .. } => None,
    };
    let (store, _, _) = build_store(&root, cut)?;
    let policy = parse_policy(&root)?;
    let decision_facing = opt_bool(&root, "decision_facing", true)?;
    let explicit_historical_vintage = opt_str(&root, "explicit_historical_vintage")?.map(ToOwned::to_owned);
    let require_measured = opt_bool(&root, "require_measured", false)?;
    let require_resolved = opt_bool(&root, "require_resolved", false)?;
    let has_freshness_policy = bundle_root(&root)
        .get("freshness_policies")
        .or_else(|| root.get("freshness_policies"))
        .is_some();
    let check_freshness_at = match root.get("check_freshness_at") {
        None | Some(Value::Null) => {
            if has_freshness_policy && matches!(mode, AsOfReadMode::OperationalAsKnownAt { .. }) {
                Some(as_of)
            } else {
                None
            }
        }
        Some(v) => Some(parse_timestamp_value(v, "check_freshness_at")?),
    };

    let opts = AsOfQueryOptions {
        policy,
        decision_facing,
        explicit_historical_vintage,
        require_measured,
        check_freshness_at,
    };

    let resp = store.query_as_of(&series, &mode, &opts)?;
    let expected = opt_str(&root, "expected_reparse_digest")?;
    if require_resolved || expected.is_some() {
        let _ = resp.require_resolved()?;
    }

    let label_str = match resp.label {
        ReadLabel::OperationalAsKnownAt => "operational_as_known_at",
        ReadLabel::HistoricalPublicReconstruction => "historical_public_reconstruction",
    };

    let mut fields = vec![
        ("series_key".into(), Value::string(series.display_key())),
        ("as_of_unix_secs".into(), Value::Number(as_of.unix_seconds().to_string())),
        ("read_label".into(), Value::string(label_str)),
        ("cut_seq".into(), match cut {
            Some(seq) if requested_cut.is_some() || seq != u64::MAX => Value::Number(seq.to_string()),
            _ => Value::Null,
        }),
        (
            "canonical_chain_digest".into(),
            Value::string(store.as_of_chain_digest(&series, &mode).to_hex()),
        ),
    ];

    match &resp.resolution {
        AsOfResolution::Resolved(rec) => {
            if let Some(exp_hex) = expected {
                let exp = Digest::parse_hex(exp_hex)
                    .map_err(|_| inv("expected_reparse_digest", "expected 64-hex BLAKE3 digest"))?;
                rec.verify_reparse(exp)?;
            }
            fields.push(("resolution".into(), Value::string("resolved")));
            fields.push(("fact".into(), encode_fact_record(rec)?));
        }
        AsOfResolution::Conflicted { series_key, vintages } => {
            fields.push(("resolution".into(), Value::string("conflicted")));
            fields.push(("conflicted_series_key".into(), Value::string(series_key)));
            fields.push((
                "conflicted_vintages".into(),
                Value::Array(vintages.iter().map(Value::string).collect()),
            ));
        }
        AsOfResolution::UnknownAvailability => {
            fields.push(("resolution".into(), Value::string("unknown_availability")));
        }
        AsOfResolution::Empty => {
            fields.push(("resolution".into(), Value::string("empty")));
        }
    }

    encode_sorted(&Value::Object(fields)).map_err(|_| inv("response", "failed encoding response"))
}
