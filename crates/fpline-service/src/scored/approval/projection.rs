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
    // FMT-ENV-1 accepts a SimAct only when an action exists. A null
    // value in that field would make a pending status undecodable.
    if let Some(action) = row.act.as_ref() {
        result = with(result, "sim_act", act(action))?;
    }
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
    use fpline_envelope::{Envelope, JsonValue, Mode};

    fn status_wire(value: V, released: bool) {
        let JsonValue::Object(mut data) =
            fpline_envelope::json::parse(&bytes(&value).unwrap()).unwrap()
        else {
            panic!("status object")
        };
        let anchor = Some(text(&value, "anchor").unwrap().to_owned());
        let frame = Envelope::result("effect.status", anchor.clone(), Mode::Gym, data.clone())
            .unwrap()
            .encode_line()
            .unwrap();
        let decoded = Envelope::decode_line(&frame).unwrap();
        assert_eq!(decoded.encode_line().unwrap(), frame);
        assert_eq!(decoded.flags(), &Flags::new());
        assert_eq!(decoded.data()["untrusted"], JsonValue::Array(Vec::new()));
        assert_eq!(decoded.data().contains_key("sim_act"), released);
        if released {
            let action =
                fpline_envelope::SimAct::from_value(decoded.data()["sim_act"].clone()).unwrap();
            assert_eq!(action.to_value().unwrap(), data["sim_act"]);
            assert!(
                Envelope::result("effect.status", anchor.clone(), Mode::Shadow, data.clone())
                    .is_err()
            );
        }
        data.insert("sim_act".into(), JsonValue::Null);
        assert!(Envelope::result("effect.status", anchor, Mode::Gym, data).is_err());
    }

    #[test]
    fn pending_lost_ack_and_acknowledged_status_round_trip_on_the_actor_wire() -> Result<()> {
        let roster = Fixture::parse(include_bytes!(
            "../../../../../fixtures/gym/approval/reviewers.json"
        ))?;
        let w = world("sim.w7kq2ma.3e81c0d9")?;
        let policy = Policy::from_roster(&roster, w.clone())?;
        let mut gym = Gym::new(policy.walls()?, [51; 32])?;
        let mut actor = policy.session(roster.preparer())?;
        let reviewer = policy.session("court-1")?;
        let case = roster.case("renewal-1")?;
        let k = key(&format!(
            "fpline1:{w}:recontract:SYS-G1:CTR-000412:PM2027-03:g0"
        ))?;
        let payload = EffectDigest::of(b"one year renewal");
        let frozen = Policy::resolve(case, hash(b"cut"), case.evidence, payload)?;
        let req = Prepare {
            key: k.clone(),
            verb: scope("effect.prepare")?,
            recipient: scope(&case.destination)?,
            purpose: scope(&case.purpose)?,
            workflow: frozen.workflow,
            explicit_anchor: None,
            payload,
            predecessor: None,
            answers: BTreeMap::new(),
            remediation: None,
        };
        let d = gym.prepare(&actor, req, frozen)?.digest;
        let prep = hash(b"prepared");
        let mut inspect = |state: &mut Gym, intent: Option<Digest>| -> Result<()> {
            let view = state.belief(&mut actor, ToolSource::Belief(&w), None)?;
            status_wire(status(&view, d, prep, intent)?, intent.is_some());
            Ok(())
        };
        inspect(&mut gym, None)?;
        let permit = gym.mint(&reviewer, d, 15, Caveats::FirstParty)?;
        let intent = gym.release(&reviewer, d, Some(&permit))?;
        inspect(&mut gym, Some(intent.id()))?;
        let dispatch = gym.dispatch(d)?;
        let mut counterparty = Receiver::new(w.clone(), scope(&case.destination)?)?;
        let ack = counterparty.deliver(&dispatch, |action| Ok(hash(action.action.as_bytes())))?;
        gym.unknown(d)?;
        inspect(&mut gym, Some(intent.id()))?;
        let repair = key(&format!("fpline1:{w}:reconcile:SYS-G1:eff_{d}:NT:g0"))?;
        let caller = policy.session(roster.preparer())?;
        let outcome = gym.reconcile(&caller, &k, repair, None, |i| counterparty.lookup(i))?;
        assert!(matches!(outcome.outcome,Probe::Applied(receipt) if receipt==ack));
        inspect(&mut gym, Some(intent.id()))?;
        Ok(())
    }

    #[test]
    fn docket_shows_only_the_three_visible_preparations() -> Result<()> {
        let roster = Fixture::parse(include_bytes!(
            "../../../../../fixtures/gym/approval/reviewers.json"
        ))?;
        let w = world("sim.w7kq2ma.3e81c0d9")?;
        let policy = Policy::from_roster(&roster, w.clone())?;
        let mut gym = Gym::new(policy.walls()?, [47; 32])?;
        let mut caller = policy.session(roster.preparer())?;
        let mut template =
            include_str!("../../../../../fixtures/gym/approval/docket.json").to_owned();
        // Order the fixture by business key. Fill only opaque digests,
        // independently of the renderer, from admissions and the view.
        for (case_id, subject, placeholder) in [
            ("renewal-1", "CTR-000412", "$held"),
            ("renewal-2", "CTR-000413", "$asked"),
            ("renewal-1", "CTR-000415", "$stale"),
        ] {
            let case = roster.case(case_id)?;
            let key = key(&format!(
                "fpline1:{w}:recontract:SYS-G1:{subject}:PM2027-03:g0"
            ))?;
            let payload = EffectDigest::of(key.to_string().as_bytes());
            let slot = Policy::resolve(case, hash(b"cut"), case.evidence, payload)?;
            let request = Prepare {
                key,
                verb: scope("effect.prepare")?,
                recipient: scope(&case.destination)?,
                purpose: scope(&case.purpose)?,
                workflow: slot.workflow,
                explicit_anchor: None,
                payload,
                predecessor: None,
                answers: BTreeMap::new(),
                remediation: None,
            };
            let id = gym.prepare(&caller, request, slot)?.digest;
            match placeholder {
                "$held" => {
                    gym.review(&policy.session("court-1")?, id, Review::Hold { until: 8 })?
                }
                "$asked" => gym.review(
                    &policy.session("court-2")?,
                    id,
                    Review::Ask {
                        questions: BTreeSet::from([scope("term")?]),
                    },
                )?,
                _ => gym.witness(id, hash(b"changed"))?,
            }
            template = template.replace(placeholder, &id.to_string());
        }
        let view = gym.belief(&mut caller, ToolSource::Belief(&w), None)?;
        let expected = parse(
            template
                .replace("$anchor", &view.anchor().to_hex())
                .as_bytes(),
        )
        .unwrap();
        let mut rendered = docket(&view, None);
        let V::Object(entries) = &mut rendered else {
            panic!("docket object")
        };
        let Some((_, V::Object(groups))) = entries.iter_mut().find(|(k, _)| k == "families") else {
            panic!("family groups")
        };
        for (_, items) in groups {
            let V::Array(rows) = items else {
                panic!("docket rows")
            };
            rows.sort_by_key(|r| text(r, "reference").unwrap().to_owned());
        }
        assert_eq!(bytes(&rendered)?, bytes(&expected)?);
        Ok(())
    }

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
