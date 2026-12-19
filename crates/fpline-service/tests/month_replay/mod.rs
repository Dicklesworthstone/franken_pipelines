//! Replay a changed synthetic journal through the real outbox and shadow
//! executor. Each test supplies the edit and authenticates the final month.
//! An accounting refusal must survive a valid chain, inventory and trial.
use fpline_core::hash::hash;
use fpline_envelope::JsonValue as J;
use fpline_fa_bridge::{ChartOfAccounts, OutboxBody, OutboxDocument, OutboxLog, ShadowExecutor};
use std::collections::{BTreeMap, BTreeSet};

type Map = BTreeMap<String, J>;

fn field<'a>(value: &'a J, key: &str) -> Result<&'a str, String> {
    value
        .get(key)
        .and_then(J::as_str)
        .ok_or_else(|| format!("missing journal field {key}"))
}

pub(super) fn replay(
    export: &mut Map,
    chart: &ChartOfAccounts,
    secret: &str,
    mut edit: impl FnMut(usize, &J, &mut Vec<OutboxBody>),
) -> Result<(), Box<dyn std::error::Error>> {
    let Some(J::Array(frames)) = export.remove("documents") else {
        return Err("missing original journal".into());
    };
    let Some(J::Array(cuts)) = export.get_mut("vintages") else {
        return Err("missing approval history".into());
    };
    let mut log = OutboxLog::new(secret)?.with_compat_version("fpline.books-replay/1");
    let executor = ShadowExecutor::new(chart, BTreeMap::new());
    let mut active = BTreeMap::new();
    let mut start = 0;
    let mut changed = Vec::new();
    for (i, cut) in cuts.iter_mut().enumerate() {
        let end = field(cut, "end")?.parse::<usize>()?;
        let binding = format!("blake3:{}", field(cut, "digest")?);
        let mut added = Vec::new();
        for frame in frames.get(start..end).ok_or("invalid approval interval")? {
            let raw = field(frame, "document")?;
            added.push(OutboxDocument::decode_and_verify(raw.as_bytes(), secret)?.body);
        }
        start = end;
        edit(i, cut, &mut added);
        let J::Object(row) = cut else {
            return Err("invalid approval".into());
        };
        for mut body in added {
            let head = log.head_digest().to_owned();
            let paper = body.workpaper.as_mut().ok_or("unbound posting")?;
            paper.expected_predecessor = head.clone();
            let id = body.key.slot_id();
            if body.entry.is_some() {
                active.insert(id, body.key.as_str().to_owned());
            } else {
                assert!(active.remove(&id).is_some());
            }
            let doc = OutboxDocument::seal(body, secret)?;
            let raw = doc.encode_json()?;
            changed.push(J::Object(Map::from([
                ("key".into(), J::string(doc.body.key.as_str())),
                (
                    "generation".into(),
                    J::string(doc.body.key.generation().to_string()),
                ),
                ("predecessor".into(), J::string(&head)),
                ("body_digest".into(), J::string(&doc.body_digest)),
                ("digest".into(), J::string(hash(&raw).to_hex())),
                ("document".into(), J::string(String::from_utf8(raw)?)),
            ])));
            assert!(!log.append_bound(doc, &binding, &head)?.already_prepared());
        }
        let fold = executor.fold(log.documents(), secret)?;
        assert_eq!(
            fold.active_keys,
            active.values().cloned().collect::<BTreeSet<_>>()
        );
        row.extend(Map::from([
            (
                "active_keys".into(),
                J::Array(fold.active_keys.iter().map(J::string).collect()),
            ),
            ("head".into(), J::string(log.head_digest())),
            ("end".into(), J::string(changed.len().to_string())),
        ]));
    }
    assert_eq!(start, frames.len());
    let fold = executor.fold(log.documents(), secret)?;
    let trial = fold
        .trial_balance
        .iter()
        .map(|(k, v)| {
            (
                k.account.clone(),
                J::Object(Map::from([
                    ("debit".into(), J::string(v.debit_minor.to_string())),
                    ("credit".into(), J::string(v.credit_minor.to_string())),
                ])),
            )
        })
        .collect();
    export.extend(Map::from([
        ("documents".into(), J::Array(changed)),
        ("fold_digest".into(), J::string(fold.fold_digest)),
        (
            "active_count".into(),
            J::string(fold.active_keys.len().to_string()),
        ),
        (
            "register_count".into(),
            J::string(fold.register.len().to_string()),
        ),
        ("trial_cents".into(), J::Object(trial)),
    ]));
    Ok(())
}
