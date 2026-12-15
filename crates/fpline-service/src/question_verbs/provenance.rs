//! Bind an independently selected filing vintage to the source proof at the
//! same anchor. An exact archive read makes no decision-time claim.
use fpline_core::Digest;
use fpline_envelope::JsonValue;
use std::collections::BTreeMap;

type Fields = BTreeMap<String, JsonValue>;

fn result(step: &JsonValue) -> Option<&JsonValue> {
    step.get("envelope")?.get("data")
}

pub(super) fn verified_id<'a>(steps: &'a [JsonValue], requested: &str) -> Option<&'a JsonValue> {
    let [first] = steps else { return None };
    let proof = result(first)?;
    let id = proof.get("fact_id")?;
    if first.get("verb")?.as_str()? != "survey.provenance.show"
        || id.as_str()? != requested
        || proof.get("fact_digest")?.as_str()? != requested.strip_prefix("ff_")?
        || proof.get("kind")?.as_str()? != "extracted_filing_fact"
        || proof.get("provenance_verified")? != &JsonValue::Bool(true)
        || proof.get("source_trace_verified")? != &JsonValue::Bool(true)
        || proof.get("verification_mode")?.as_str()? != "source_token_and_locator"
    {
        return None;
    }
    Some(id)
}

pub(super) fn answer(data: &Fields, slots: &BTreeMap<String, String>) -> Option<(Fields, String)> {
    let JsonValue::Array(steps) = data.get("steps")? else {
        return None;
    };
    let [first, second] = steps.as_slice() else {
        return None;
    };
    let proof = result(first)?;
    let version = result(second)?;
    let requested = slots.get("fact_id")?;
    let decision = slots.get("cut_unix_secs");
    let label = if decision.is_some() {
        "operational_as_known_at"
    } else {
        "exact_admission"
    };
    if second.get("verb")?.as_str()? != "survey.vintage.get"
        || version.get("input_basis")?.as_str()? != "retained_filing"
        || version.get("read_label")?.as_str()? != label
        || version.get("cut_unix_secs")?
            != &decision.cloned().map_or(JsonValue::Null, JsonValue::Number)
        || version.get("fact_id")? != verified_id(std::slice::from_ref(first), requested)?
    {
        return None;
    }
    for key in [
        "fact_digest",
        "raw_sha256",
        "raw_cas_blake3",
        "fact_cas_blake3",
        "admission_cas_blake3",
        "availability_witness_cas_blake3",
    ] {
        Digest::parse_hex(proof.get(key)?.as_str()?).ok()?;
    }
    let mut fields = Fields::new();
    for key in [
        "fact_id",
        "fact_digest",
        "filing_id",
        "issuer_vintage",
        "cell_fil_seq",
        "cell_src_seq",
        "raw_sha256",
        "raw_cas_blake3",
        "fact_cas_blake3",
        "admission_cas_blake3",
        "availability_witness_cas_blake3",
    ] {
        if version.get(key)? != proof.get(key)? {
            return None;
        }
        fields.insert(key.into(), version.get(key)?.clone());
    }
    for key in ["read_label", "publication_time", "cut_unix_secs"] {
        fields.insert(key.into(), version.get(key)?.clone());
    }
    let extraction = proof.get("extraction")?;
    let coordinate = extraction.get("coordinate")?;
    let range = coordinate.get("byte_range")?;
    let offset = |field: &str| match range.get(field)? {
        JsonValue::Number(n) => n.parse::<u64>().ok(),
        _ => None,
    };
    let (start, end) = (offset("start")?, offset("end")?);
    if start >= end {
        return None;
    }
    let source = match coordinate.get("kind")?.as_str()? {
        "xbrl" => "XBRL",
        "dbf" => "DBF",
        _ => return None,
    };
    for key in ["extraction", "source_trace_verified", "provenance_verified"] {
        fields.insert(key.into(), proof.get(key)?.clone());
    }
    let issuer = version.get("issuer_vintage")?;
    let description = match (issuer.get("kind")?.as_str()?, issuer.get("revision")?) {
        ("originally_filed", JsonValue::Null) => "the original filing".to_owned(),
        ("amended", JsonValue::Number(n)) => format!("amendment {n}"),
        ("resubmitted", JsonValue::Number(n)) => format!("resubmission {n}"),
        _ => return None,
    };
    let basis = decision.map_or_else(
        || "exact archive read".to_owned(),
        |at| format!("latest known at Unix time {at}"),
    );
    let raw = proof.get("raw_sha256")?.as_str()?;
    let anchor = data.get("pinned_anchor")?.as_str()?;
    Some((
        fields,
        format!(
            "Filing fact {requested} at {anchor} comes from {description} ({basis}).\nVerified {source} bytes [{start}, {end}) in source SHA-256 {raw}."
        ),
    ))
}
