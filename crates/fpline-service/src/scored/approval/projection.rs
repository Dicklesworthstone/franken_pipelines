//! The only actor projection. No scheduled review, draw, award, roster
//! row, model family or audit member is an input to these functions.
use super::*;
use fpline_authz::effect::Phase;

pub(super) fn act(act: &SimAct) -> V {
    object([
        ("world_id", V::string(act.world_id.to_string())),
        ("role", V::string(act.role.as_str())),
        ("effect_digest", V::string(act.effect_digest.to_string())),
        ("actor", V::string(act.actor.as_str())),
    ])
}

fn receipt(ack: &Receipt) -> Result<V> {
    Ok(object([
        ("receipt_id", V::string(ack.id())),
        ("intent", V::string(ack.intent().to_hex())),
        ("world_id", V::string(ack.applied().world.to_string())),
        ("effect_digest", V::string(ack.effect().to_string())),
        ("proposed_digest", V::string(ack.proposed().to_string())),
        ("released_digest", V::string(ack.released().to_string())),
        ("destination", V::string(ack.applied().destination.as_str())),
        (
            "applied_action",
            V::string(ack.applied().action.to_string()),
        ),
        ("ack_provenance", V::string(ack.provenance().to_hex())),
        ("response", V::string(ack.response().to_hex())),
        ("flags", flags()?),
    ]))
}

fn summary(row: &EffectView) -> V {
    let (prior, diff) = match &row.difference {
        None => (V::Null, V::Null),
        Some(d) => (
            V::string(format!("eff_{}", d.last_released)),
            object([
                ("payload_changed", V::Bool(d.payload_changed)),
                ("recipient_changed", V::Bool(d.recipient_changed)),
                ("evidence_changed", V::Bool(d.evidence_changed)),
            ]),
        ),
    };
    object([
        ("family", V::string(&row.family)),
        ("generation", V::unsigned(row.generation)),
        ("role_required", V::string(row.role.as_str())),
        ("stage", V::string(row.phase.label())),
        ("reference", V::string(&row.key)),
        ("witness_stale", V::Bool(row.witness_stale)),
        ("last_released", prior),
        ("diff", diff),
        ("effect_id", V::string(row.id())),
        ("effect_digest", V::string(row.digest.to_string())),
        ("continuation", V::string(row.continuation())),
    ])
}

fn anchor(view: &BeliefWorld) -> V {
    V::string(format!("anc_{}", view.anchor()))
}

pub(super) fn docket(view: &BeliefWorld, family: Option<&str>) -> V {
    let mut rows = Vec::new();
    let mut n = 0;
    for (family, entries) in view.awaiting_release(family) {
        n += entries.len();
        rows.push((family, V::Array(entries.into_iter().map(summary).collect())));
    }
    object([
        ("anchor", anchor(view)),
        ("count", V::unsigned(n as u64)),
        ("families", V::Object(rows)),
    ])
}

pub(super) fn status(
    view: &BeliefWorld,
    d: EffectDigest,
    prepared: Digest,
    intent: Option<Digest>,
) -> Result<V> {
    let row = view.status(d)?;
    let mut result = with(summary(row), "anchor", anchor(view))?;
    result = with(result, "preparation_root", V::string(prepared.to_hex()))?;
    result = with(
        result,
        "questions",
        V::Array(
            row.questions
                .iter()
                .map(|q| V::string(q.as_str()))
                .collect(),
        ),
    )?;
    result = with(
        result,
        "rejection",
        row.rejection
            .as_ref()
            .map_or(V::Null, |s| V::string(s.as_str())),
    )?;
    result = with(
        result,
        "successor",
        row.successor
            .map_or(V::Null, |v| V::string(format!("eff_{v}"))),
    )?;
    result = with(result, "sim_act", row.act.as_ref().map_or(V::Null, act))?;
    result = with(
        result,
        "receipt",
        row.receipt
            .as_ref()
            .map(receipt)
            .transpose()?
            .unwrap_or(V::Null),
    )?;
    result = with(
        result,
        "intent",
        intent.map_or(V::Null, |id| V::string(id.to_hex())),
    )?;
    if row.phase == Phase::Indeterminate {
        let original = key(&row.key)?;
        let repair = format!(
            "fpline1:{}:reconcile:{}:{}:NT:g0",
            view.world(),
            original.scope(),
            row.id()
        );
        result = with(
            result,
            "repair",
            V::string(format!("fpline effect reconcile {original} --key {repair}")),
        )?;
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn public_sim_act_shape_joins_the_independent_retired_golden() {
        let value = SimAct {
            world_id: world("sim.w7kq2ma.3e81c0d9").unwrap(),
            role: RoleKind::ContractingOfficer,
            effect_digest: EffectDigest::from_bytes([0x11; 32]),
            actor: scope("tf_scheduler").unwrap(),
        };
        let golden = parse(include_bytes!(
            "../../../../../fixtures/gym/approval/sim_act.json"
        ))
        .unwrap();
        assert_eq!(bytes(&act(&value)).unwrap(), bytes(&golden).unwrap());
        let sealed = parse(include_bytes!(
            "../../../../../fixtures/gym/approval/sim_act_audit.json"
        ))
        .unwrap();
        assert_eq!(
            text(&sealed, "sim_act_id").unwrap(),
            format!("blake3:{}", value.id())
        );
        assert!(act(&value).get("approver_member").is_none());
    }
}
