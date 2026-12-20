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
    authenticate(line, expected, chart, key).map(|(_, month)| month)
}

fn authenticate(
    line: &[u8],
    expected: &month::Expected<'_>,
    chart: &ChartOfAccounts,
    key: &month::SigningKey,
) -> Checked<(J, month::Verified)> {
    let reply = Envelope::decode_line(line).map_err(|_| FRAME)?;
    let (outbox, detail) = frame(reply, expected)?;
    let verified = month::verify(&signed_bytes(&outbox)?, expected, chart, key)?;
    if let Some(report) = detail {
        check_report(verified.approvals.last().ok_or(FRAME)?, &report)?;
    }
    Ok((outbox, verified))
}

/// A later signed month and only the corrections since the retained approval.
/// Each correction has the same fields as a `books slot show` correction,
/// including postings, reversal targets and changes by account and dimension.
pub struct Extension {
    pub month: month::Verified,
    pub corrections: Vec<J>,
}

/// Authenticate two saved CLI responses with independent selection pins.
/// The later export must include the entire earlier approval and document
/// history, even for a zero-posting approval. The package can have changed.
/// Neither a repeated export nor a rollback is an extension.
pub fn verify_extension(
    earlier_line: &[u8],
    earlier: &month::Expected<'_>,
    later_line: &[u8],
    later: &month::Expected<'_>,
    chart: &ChartOfAccounts,
    key: &month::SigningKey,
) -> Checked<Extension> {
    if earlier.world != later.world
        || earlier.book != later.book
        || earlier.entity != later.entity
        || earlier.period != later.period
    {
        return Err("different books month");
    }
    let (before, _) = authenticate(earlier_line, earlier, chart, key)?;
    let (after, month) = authenticate(later_line, later, chart, key)?;
    let prior_count = check_prefix(&before, &after)?;
    // Replay from the opening balance, then exclude corrections the
    // operator already held. Generation zero is the original approval.
    let corrections = crate::books::signed_corrections(&month)?
        .into_iter()
        .skip(prior_count - 1)
        .collect();
    Ok(Extension { month, corrections })
}

// Compare the full authenticated rows. Projected approvals omit some
// evidence, and a workpaper digest alone does not identify its approval.
fn check_prefix(before: &J, after: &J) -> Checked<usize> {
    fn rows<'a>(outbox: &'a J, name: &str) -> Checked<&'a [J]> {
        let Some(J::Array(rows)) = outbox.get(name) else {
            return Err(FRAME);
        };
        Ok(rows)
    }
    let prior = rows(before, "vintages")?;
    let next = rows(after, "vintages")?;
    if prior.is_empty() || next.len() <= prior.len() {
        return Err("not a later approval");
    }
    if !next.starts_with(prior)
        || !rows(after, "documents")?.starts_with(rows(before, "documents")?)
    {
        return Err("changed earlier approval");
    }
    Ok(prior.len())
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
    let (outbox, detail) = frame(reply, expected)?;
    Ok((signed_bytes(&outbox)?, detail))
}

fn signed_bytes(outbox: &J) -> Checked<Vec<u8>> {
    encode(outbox).map_err(|_| "month encoding")
}

fn frame(reply: Envelope, expected: &month::Expected<'_>) -> Checked<(J, Option<J>)> {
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
    Ok((data.remove("outbox").ok_or(FRAME)?, detail))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    #[test]
    fn strict_extension_preserves_every_row_even_across_empty_approvals() {
        // Exercise the prefix comparison separately from authentication.
        // Alternate approvals with a posting and approvals with no posting.
        let rows = |n: usize| J::Array((0..n).map(|i| J::string(i.to_string())).collect());
        let history = |n: usize| {
            J::Object(BTreeMap::from([
                ("vintages".into(), rows(n)),
                ("documents".into(), rows(n / 2)),
            ]))
        };
        for n in 1..=20 {
            let before = history(n);
            for m in 1..=20 {
                assert_eq!(
                    check_prefix(&before, &history(m)).ok(),
                    (m > n).then_some(n)
                );
            }
            if n == 20 {
                continue;
            }
            for (field, count) in [("vintages", n), ("documents", n / 2)] {
                for i in 0..count {
                    let mut after = history(n + 1);
                    let J::Object(fields) = &mut after else {
                        panic!()
                    };
                    let Some(J::Array(values)) = fields.get_mut(field) else {
                        panic!()
                    };
                    values[i] = J::string("different");
                    assert_eq!(
                        check_prefix(&before, &after),
                        Err("changed earlier approval")
                    );
                }
            }
        }
    }
}
