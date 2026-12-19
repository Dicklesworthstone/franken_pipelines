//! Offline reader for the selected result of `books slot show --json`.
use fpline_core::{Digest, WorldId, hash::hash};
use fpline_envelope::{Envelope, ExitCode, JsonValue as J, Mode, json::encode};
use fpline_fa_bridge::{ChartOfAccounts, month};

type Checked<T> = Result<T, &'static str>;
const FRAME: &str = "invalid books export";

/// Verify one LF-terminated CLI result against a separately retained selection,
/// chart and signing key. Only the authenticated month is returned. The current
/// installation can change while the selected prefix remains byte-identical.
/// For station calculations against an approved paper use
/// [`StationSeries::read_export`](crate::station_capture::StationSeries::read_export).
pub fn verify(
    line: &[u8],
    expected: &month::Expected<'_>,
    chart: &ChartOfAccounts,
    key: &month::SigningKey,
) -> Checked<month::Verified> {
    let reply = Envelope::decode_line(line).map_err(|_| FRAME)?;
    let (signed, detail) = unpack(reply, expected)?;
    let verified = month::verify(&signed, expected, chart, key)?;
    if let Some(report) = detail {
        check_report(verified.approvals.last().ok_or(FRAME)?, &report)?;
    }
    Ok(verified)
}

// A station report is outside the signed bytes. Bind it to the selected
// approval, even when the caller only wants the journal.
pub(crate) fn check_report(cut: &month::VerifiedApproval, report: &J) -> Checked<()> {
    let anchor = cut.anchor_digest.ok_or("station approval mismatch")?;
    if report.get("anchor").and_then(J::as_str) != Some(cut.recorded.as_str())
        || report.get("anchor_digest") != Some(&J::string(anchor.to_hex()))
        || Some(hash(&encode(report).map_err(|_| FRAME)?)) != cut.station_detail_digest
    {
        return Err("station approval mismatch");
    }
    Ok(())
}

// Internal framing only. Every consumer must still authenticate the signed
// bytes with month::verify before using them or checking the attached report.
pub(crate) fn unpack(
    reply: Envelope,
    expected: &month::Expected<'_>,
) -> Checked<(Vec<u8>, Option<J>)> {
    let anchor = expected
        .recorded
        .starts_with("anc_")
        .then_some(expected.recorded);
    reply
        .check_rpc_terminal("books.slot.show", anchor, ExitCode::Ok)
        .map_err(|_| FRAME)?;
    // check_rpc_terminal treats None as unconstrained. A ledger-only cut
    // expressly requires a null anchor.
    if reply.anchor() != anchor
        || !matches!(
            (reply.mode(), expected.world),
            (Mode::Gym, WorldId::Sim { .. }) | (Mode::Shadow, WorldId::ShadowOperator { .. })
        )
    {
        return Err(FRAME);
    }
    let spec = reply.into_spec();
    let mut data = spec.data;
    let detail = data.remove("station_detail");
    let package = data
        .get("package_digest")
        .and_then(J::as_str)
        .and_then(|s| Digest::parse_hex(s).ok())
        .ok_or(FRAME)?;
    // Six selected-export fields plus the required empty untrusted list.
    // Never mix latest discovery rows with a historical prefix.
    if spec.certificate.is_some()
        || data.len() != 7
        || !matches!(data.get("untrusted"), Some(J::Array(rows)) if rows.is_empty())
        || package.as_bytes() == &[0; 32]
        || data.get("world") != Some(&J::string(expected.world.to_string()))
        || data.get("synthetic") != Some(&J::Bool(true))
        || data.get("basis_state").and_then(J::as_str) != Some("ShadowUncertified")
    {
        return Err(FRAME);
    }
    if data.get("outbox_digest") != Some(&J::string(expected.digest.to_hex())) {
        return Err("month pin");
    }
    let signed = encode(data.get("outbox").ok_or(FRAME)?).map_err(|_| "month encoding")?;
    Ok((signed, detail))
}
