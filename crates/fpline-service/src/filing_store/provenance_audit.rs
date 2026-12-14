//! BD-099. Read-only provenance census of the owner's full retained filing
//! scope at one anchor, including earlier issuer vintages. No issuer selection,
//! aggregate pass or new CELL-GATE record follows from a physical trace.
use super::*;
use crate::{ServiceNode, ServiceReply, session::VerifiedSession};
use fpline_core::hash::Hasher;
use fpline_envelope::ExitCode;
use fpline_filing::admission::source_trace::{SourceTrace, TraceError};

fn retained(cas: &CasStore, root: Digest) -> Result<Vec<u8>, TraceError> {
    use std::io::Read;
    let mut reader = cas
        .open_verified(root)
        .map_err(|_| TraceError::NoProvenanceChain)?;
    let max = fpline_xbrl::xml::XmlLimits::default()
        .max_input_bytes
        .max(fpline_xbrl::dbf::DbfLimits::default().max_dbf_bytes);
    let len = usize::try_from(reader.manifest().total_bytes).map_err(|_| TraceError::NoProvenanceChain)?;
    if len > max {
        return Err(TraceError::NoProvenanceChain);
    }
    let mut bytes = Vec::new();
    bytes
        .try_reserve_exact(len)
        .map_err(|_| TraceError::NoProvenanceChain)?;
    bytes.resize(len, 0);
    reader
        .read_exact(&mut bytes)
        .map_err(|_| TraceError::NoProvenanceChain)?;
    Ok(bytes)
}

pub(crate) fn trace_filing(cas: &CasStore, view: &StoredFilingView) -> Result<(), TraceError> {
    let raw = retained(cas, view.raw_cas_root)?;
    SourceTrace::open(&raw, &view.provenance)?.verify(&view.fact, &view.provenance)
}

fn census(
    cas: &CasStore,
    anchor: &Anchor,
    state: &FilingConsumerState,
) -> Result<(Digest, BTreeMap<String, JsonValue>, String), FilingStoreError> {
    let mut objects = BTreeMap::<Digest, Vec<&ConsumerFiling>>::new();
    for record in state.facts.values() {
        objects
            .entry(record.source.raw.cas_root)
            .or_default()
            .push(record);
    }
    let mut digest = Hasher::new();
    digest.update(b"fpline.filing.physical-trace.v1\0");
    digest.update(anchor.digest().as_bytes());
    digest.update(&(objects.len() as u64).to_le_bytes());
    let mut ids = Vec::new();
    let mut mismatches = BTreeMap::new();
    let mut decoded = 0;
    for (root, records) in &objects {
        digest.update(root.as_bytes());
        digest.update(&(records.len() as u64).to_le_bytes());
        let raw = retained(cas, *root);
        let first = records
            .first()
            .ok_or(FilingStoreError::Integrity("empty filing source group"))?;
        let pin = read::provenance::decode(&first.provenance)?;
        let trace = match &raw {
            Ok(bytes) => SourceTrace::open(bytes, &pin),
            Err(error) => Err(*error),
        };
        if trace.is_ok() {
            decoded += 1;
        }
        for record in records {
            let id = record.fact.id().as_str();
            let provenance = read::provenance::decode(&record.provenance)?;
            let result = match &trace {
                Ok(source) => source.verify(&record.fact, &provenance),
                Err(error) => Err(*error),
            };
            digest.update(record.source.committed.digest.as_bytes());
            digest.update(record.source.raw.source_sha256.as_bytes());
            digest.update(record.committed.digest.as_bytes());
            digest.update(record.fact.digest().as_bytes());
            let code = result.err().map_or(0, |e| e.refusal().0);
            digest.update(&code.to_le_bytes());
            if code != 0 {
                mismatches.insert(id.into(), JsonValue::unsigned(u64::from(code)));
            }
            ids.push(JsonValue::string(id));
        }
    }
    let trace_digest = digest.finalize();
    let complete = !ids.is_empty() && mismatches.is_empty();
    let outcome = if mismatches.is_empty() { "NOT-RUN" } else { "FAIL" };
    let traced = ids.len() - mismatches.len();
    let human = format!(
        "GATE-DATA-02 {outcome}. Traced {traced} of {} archived filing observations. Full gate evidence remains incomplete.",
        ids.len()
    );
    let data = BTreeMap::from([
        ("gate_id".into(), JsonValue::string("GATE-DATA-02")),
        ("anchor_id".into(), JsonValue::string(&anchor.anchor_id)),
        (
            "anchor_digest".into(),
            JsonValue::string(anchor.digest().to_hex()),
        ),
        ("scope".into(), JsonValue::string("admitted_filing_history")),
        (
            "verification_mode".into(),
            JsonValue::string("source_token_and_locator"),
        ),
        ("trace_digest".into(), JsonValue::string(trace_digest.to_hex())),
        ("facts".into(), JsonValue::unsigned(ids.len() as u64)),
        ("raw_objects".into(), JsonValue::unsigned(objects.len() as u64)),
        ("decoded_objects".into(), JsonValue::unsigned(decoded)),
        ("traced".into(), JsonValue::unsigned(traced as u64)),
        ("trace_complete".into(), JsonValue::Bool(complete)),
        ("fact_ids".into(), JsonValue::Array(ids)),
        ("outcome".into(), JsonValue::string(outcome)),
        ("mismatches".into(), JsonValue::Object(mismatches)),
        ("registration_eligible".into(), JsonValue::Bool(false)),
        (
            "unmeasured".into(),
            JsonValue::Array(
                [
                    "release_manifest",
                    "semantic_reparse",
                    "derived",
                    "transcribed",
                    "direct_controls",
                ]
                .into_iter()
                .map(JsonValue::string)
                .collect(),
            ),
        ),
    ]);
    Ok((trace_digest, data, human))
}

impl ServiceNode {
    pub(crate) fn handle_gate_run_data02(
        &self,
        session: &VerifiedSession,
        args: &BTreeMap<String, JsonValue>,
    ) -> ServiceReply {
        const VERB: &str = "gate.run";
        let bad_args = || {
            self.reply_refusal(
                VERB,
                201,
                "InvalidArg",
                "Use gate run GATE-DATA-02 --cut <anchor> with optional --expected-digest <trace digest>.",
                ExitCode::Usage,
                vec![],
            )
        };
        if args
            .keys()
            .any(|k| !matches!(k.as_str(), "gate_id" | "anchor" | "expected_digest"))
        {
            return bad_args();
        }
        let expected = match args.get("expected_digest") {
            None => None,
            Some(pin) => match pin.as_str().and_then(|text| Digest::parse_hex(text).ok()) {
                Some(digest) => Some(digest),
                None => return bad_args(),
            },
        };
        let id = match args.get("anchor") {
            Some(JsonValue::String(s)) if !s.is_empty() => Some(s.as_str()),
            None => self.latest_anchor_id.as_deref(),
            _ => return bad_args(),
        };
        let result = self.with_filing_read_context(session, VERB, |registry, reader, context, _, _| {
            let Some(anchor) = id.and_then(|id| self.anchor_at(id)) else {
                return self.reply_refusal(
                    VERB,
                    561,
                    "UnknownAnchor",
                    "Select a retained filing cut.",
                    ExitCode::Conflict,
                    vec![],
                );
            };
            // Authorization precedes even membership and error disclosure.
            // Never silently reduce the census to individually visible rows.
            let unavailable = || {
                self.reply_refusal(
                    VERB,
                    246,
                    "NoProvenanceChain",
                    "A complete filing scope cannot be verified under current disclosure policy.",
                    ExitCode::DomainLaw,
                    vec![],
                )
            };
            let Ok(Projected::Visible(state)) = consumers::filing_state_for_query(
                &self.ledger,
                &self.cas,
                &reader.scope,
                registry,
                context,
                anchor,
                None,
            ) else {
                return unavailable();
            };
            let Ok((digest, data, human)) = census(&self.cas, anchor, &state) else {
                return unavailable();
            };
            if expected.is_some_and(|pin| pin != digest) {
                return self.reply_refusal(
                    VERB,
                    247,
                    "ReparseMismatch",
                    "The trace digest differs from the expected filing cut.",
                    ExitCode::DomainLaw,
                    vec![],
                );
            }
            self.reply_ok(VERB, Some(anchor.anchor_id.clone()), data, human)
        });
        result.unwrap_or_else(|e| *e)
    }
}
