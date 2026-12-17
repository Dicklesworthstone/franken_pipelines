//! The owner interpretation used for a source-backed screen is part of
//! that registration. Keep it private in the same committed batch as the
//! screen. Neither the public receipt nor the granted artifact bytes include it.
use std::collections::BTreeMap;

use fpline_envelope::JsonValue;
use fpline_ledger::{ContextId, ContextRef, DeltaRecord, LedgerBatch};

use crate::daemon::{ServiceNode, json_u64};
use crate::fuel_inputs::encode_cross_schedule_input;
use crate::keystone_inputs::encode_keystone_input;
use crate::pct_inputs::encode_pct_input;
use crate::rev_cos_inputs::encode_rev_cos_input;
use crate::ceiling_inputs::encode_ceiling_input;
use crate::session::VerifiedSession;

const KIND: &str = "screen.ratebase.declaration";
const LANE: &str = "screen-input";

/// Old batches contain only the screen delta. A malformed or ambiguous
/// companion must never fall back to today's owner configuration.
pub(crate) fn in_batch<'a>(batch: &'a LedgerBatch, screen_id: &str) -> Result<Option<&'a [u8]>, ()> {
    let mut rows = batch.deltas.iter().filter(|delta| delta.kind == KIND);
    let Some(row) = rows.next() else { return Ok(None); };
    if rows.next().is_some() || row.subject != screen_id || row.lane != LANE
        || row.cas_root.is_some() || !row.refs.is_empty() || row.payload.is_empty()
    { return Err(()); }
    Ok(Some(&row.payload))
}

pub(crate) fn record(screen_id: &str, payload: Vec<u8>) -> DeltaRecord {
    DeltaRecord { subject: screen_id.to_owned(), kind: KIND.into(), lane: LANE.into(),
        cas_root: None, refs: Vec::new(), payload }
}

impl ServiceNode {
    pub(crate) fn screen_declaration_bytes(
        &self, session: &VerifiedSession, data: &BTreeMap<String, JsonValue>,
    ) -> Option<Vec<u8>> {
        let expected = data.get("declaration_digest")?.as_str()?;
        let recipe = data.get("recipe")?.as_str()?;
        self.with_filing_read_context(session, "ratebase.screen.register", |_, reader, _, _, _| {
            match recipe {
                "ceiling" => {
                    let movement = data.get("movement_id")?.as_str()?;
                    let year = i32::try_from(json_u64(data.get("index_year")?)?).ok()?;
                    let input = self.configured_ceiling_input(reader, movement, year)?;
                    if input.fingerprint().ok()?.to_hex() != expected { return None; }
                    encode_ceiling_input(input).ok()
                }
                "rev_cos" => {
                    let cid = data.get("company_id")?.as_str()?;
                    let year = i32::try_from(json_u64(data.get("year")?)?).ok()?;
                    let input = self.configured_rev_cos_input(reader, cid, year)?;
                    if input.spec.id.as_str() != data.get("declaration_id")?.as_str()?
                        || input.fingerprint().ok()?.to_hex() != expected { return None; }
                    encode_rev_cos_input(input).ok()
                }
                "pct" => {
                    let cid = data.get("company_id")?.as_str()?;
                    let year = i32::try_from(json_u64(data.get("year")?)?).ok()?;
                    let movement = data.get("movement_id")?.as_str()?;
                    let anchor = self.anchor_at(data.get("input_anchor")?.as_str()?)?;
                    let input = self.configured_pct_input(reader, cid, year, movement, anchor)?;
                    if input.fingerprint().ok()?.to_hex() != expected { return None; }
                    encode_pct_input(input).ok()
                }
                "keystone" => {
                    let input = self.configured_keystone_input(reader)?;
                    if input.fingerprint().ok()?.to_hex() != expected { return None; }
                    encode_keystone_input(input).ok()
                }
                "cross_schedule_fuel" => {
                    let cid = data.get("company_id")?.as_str()?;
                    let year = i32::try_from(json_u64(data.get("year")?)?).ok()?;
                    let input = self.configured_fuel_input(reader, cid, year)?;
                    if input.fingerprint().ok()?.to_hex() != expected { return None; }
                    encode_cross_schedule_input(input).ok()
                }
                _ => None,
            }
        }).ok()?
    }

    /// A packet names the exact preceding screen batch. Recover its private
    /// inputs again when checking the separate grant for the packet artifact.
    pub(crate) fn reproject_packet_archive(
        &self, session: &VerifiedSession, screen_id: &str, screen_ref: ContextRef,
        screen: &BTreeMap<String, JsonValue>, bytes: &[u8],
    ) -> Option<()> {
        // Replay observes the same recipe boundary as packet preparation.
        // Source-screen availability alone cannot qualify another recipe's packet.
        if !matches!(screen.get("recipe")?.as_str()?,
            "ror_interval" | "cross_schedule_fuel" | "keystone") { return None; }
        if screen_ref.context != ContextId::CellScr { return None; }
        let batches = self.ledger.batches_for(ContextId::CellScr);
        let index = batches.binary_search_by_key(&screen_ref.seq, |batch| batch.seq).ok()?;
        let batch = &batches[index];
        if batch.digest() != screen_ref.digest { return None; }
        let declaration = in_batch(batch, screen_id).ok()?;
        self.reproject_source_screen_archive(session, screen, bytes, declaration).map(|_| ())
    }
}
