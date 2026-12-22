//! Actor transport invariants. Accept an exact, bound public projection
//! from the scorer. No audit, reviewer, queue or token field is admitted.
use super::*;
use fpline_authz::ScopeId;
use fpline_core::hash::hash;
use fpline_envelope::Flags;

fn obj<const N: usize>(pairs: [(&str, V); N]) -> V {
    V::Object(pairs.into_iter().map(|(k, v)| (k.into(), v)).collect())
}

pub(super) fn validate(session: &VerifiedSession, req: &ServiceRequest) -> Result<(), u16> {
    let a = &req.args;
    if a.get("target")
        .and_then(V::as_str)
        .is_some_and(|v| v == "truth" || v.starts_with("truth_"))
    {
        return Err(610);
    }
    let writes = matches!(
        req.verb.as_str(),
        "effect.prepare" | "effect.withdraw" | "effect.reconcile"
    );
    if writes != req.idempotency_key.is_some() {
        return Err(201);
    }
    if let Some(raw) = &req.idempotency_key {
        let k = IdempotencyKey::parse(raw).map_err(|_| 201u16)?;
        if k.world() != &session.world {
            return Err(305);
        }
        let expected = match req.verb.as_str() {
            "effect.prepare" => "recontract",
            "effect.reconcile" => "reconcile",
            "effect.withdraw" => "withdraw",
            _ => return Err(201),
        };
        if k.family() != expected {
            return Err(560);
        }
    }
    for field in ["original", "supersede", "target"] {
        if let Some(raw) = a.get(field).and_then(V::as_str)
            && raw.starts_with("fpline1:")
            && IdempotencyKey::parse(raw).map_err(|_| 201u16)?.world() != &session.world
        {
            return Err(305);
        }
    }
    Ok(())
}
pub(super) fn arguments(session: &VerifiedSession, req: &ServiceRequest) -> V {
    obj([
        ("world", V::string(session.world.to_string())),
        (
            "key",
            req.idempotency_key.as_ref().map_or(V::Null, V::string),
        ),
        ("fields", V::Object(req.args.clone())),
    ])
}

fn map(v: &V) -> Option<&Object> {
    if let V::Object(m) = v { Some(m) } else { None }
}
fn number(v: &V) -> Option<u64> {
    if let V::Number(n) = v {
        n.parse().ok()
    } else {
        None
    }
}
fn string<'a>(m: &'a Object, k: &str) -> Option<&'a str> {
    m.get(k)?.as_str()
}
fn tag(v: &V, prefix: &str) -> bool {
    v.as_str()
        .and_then(|s| s.strip_prefix(prefix))
        .is_some_and(|h| Digest::parse_hex(h).is_ok())
}
fn scoped(v: &V) -> bool {
    v.as_str().is_some_and(|s| ScopeId::parse(s).is_ok())
}

const SUMMARY: &[&str] = &[
    "family",
    "generation",
    "role_required",
    "stage",
    "reference",
    "witness_stale",
    "last_released",
    "diff",
    "effect_id",
    "effect_digest",
    "continuation",
];
fn summary(row: &Object, world: &WorldId) -> Option<IdempotencyKey> {
    let k = IdempotencyKey::parse(string(row, "reference")?).ok()?;
    let d = string(row, "effect_digest")?;
    let id = string(row, "effect_id")?;
    let stage = string(row, "stage")?;
    let pending = matches!(stage, "prepared" | "held" | "info_requested");
    if k.world() != world
        || k.family() != "recontract"
        || string(row, "family")? != k.family()
        || number(row.get("generation")?)? != k.generation()
        || string(row, "role_required")? != "ContractingOfficer"
        || !tag(row.get("effect_digest")?, "")
        || id != format!("eff_{d}")
        || string(row, "continuation")? != format!("fpline effect status {id}")
        || !matches!(row.get("witness_stale")?, V::Bool(_))
        || (!pending
            && !matches!(
                stage,
                "rejected"
                    | "superseded"
                    | "released"
                    | "dispatched"
                    | "receipted"
                    | "reconciled"
                    | "indeterminate"
                    | "confirmed_not_applied"
                    | "withdrawn"
                    | "expired"
                    | "refused"
            ))
    {
        return None;
    }
    match (row.get("last_released")?, row.get("diff")?) {
        (V::Null, V::Null) => {}
        (prior, V::Object(diff))
            if pending
                && tag(prior, "eff_")
                && shape(
                    diff,
                    &["recipient_changed", "evidence_changed", "payload_changed"],
                )
                && diff.values().all(|v| matches!(v, V::Bool(_))) => {}
        _ => return None,
    }
    Some(k)
}
fn receipt(ack: &Object, row: &Object, world: &WorldId) -> Option<()> {
    if !shape(
        ack,
        &[
            "receipt_id",
            "intent",
            "world_id",
            "effect_digest",
            "proposed_digest",
            "released_digest",
            "destination",
            "applied_action",
            "ack_provenance",
            "response",
            "flags",
        ],
    ) {
        return None;
    }
    Flags::from_value(ack["flags"].clone()).ok()?;
    (string(ack, "world_id")? == world.to_string()
        && ack["intent"] == row["intent"]
        && ack["effect_digest"] == row["effect_digest"]
        && tag(&ack["receipt_id"], "rcpt_")
        && scoped(&ack["destination"])
        && ack["released_digest"] == ack["applied_action"]
        && [
            "proposed_digest",
            "released_digest",
            "ack_provenance",
            "response",
        ]
        .iter()
        .all(|k| tag(&ack[*k], "")))
    .then_some(())
}
fn detail(req: &ServiceRequest, row: &Object, world: &WorldId) -> Option<()> {
    let mut names = SUMMARY.to_vec();
    names.extend([
        "anchor",
        "preparation_root",
        "questions",
        "rejection",
        "successor",
        "receipt",
        "intent",
    ]);
    let stage = string(row, "stage")?;
    let has_intent = matches!(
        stage,
        "released"
            | "dispatched"
            | "receipted"
            | "reconciled"
            | "indeterminate"
            | "confirmed_not_applied"
    );
    if has_intent {
        names.push("sim_act");
    }
    if stage == "indeterminate" {
        names.push("repair");
    }
    if req.verb == "effect.prepare" {
        names.extend(["status", "workflow_ref"]);
    }
    if req.verb == "effect.reconcile" {
        names.extend(["repair_key", "repair_outcome"]);
    }
    if !shape(row, &names) {
        return None;
    }
    let k = summary(row, world)?;
    if !tag(&row["anchor"], "anc_")
        || !tag(&row["preparation_root"], "")
        || !matches!(&row["questions"],V::Array(qs) if qs.iter().all(scoped))
        || (row["rejection"] != V::Null && !scoped(&row["rejection"]))
        || (row["successor"] != V::Null && !tag(&row["successor"], "eff_"))
    {
        return None;
    }
    if has_intent {
        let act = map(&row["sim_act"])?;
        if !shape(act, &["world_id", "role", "effect_digest", "actor"])
            || string(act, "world_id")? != world.to_string()
            || act["role"] != row["role_required"]
            || act["effect_digest"] != row["effect_digest"]
            || !scoped(&act["actor"])
            || !tag(&row["intent"], "")
        {
            return None;
        }
    } else if row["intent"] != V::Null {
        return None;
    }
    if matches!(stage, "receipted" | "reconciled") {
        receipt(map(&row["receipt"])?, row, world)?;
    } else if row["receipt"] != V::Null {
        return None;
    }
    if stage == "indeterminate"
        && string(row, "repair")?
            != format!(
                "fpline effect reconcile {k} --key fpline1:{world}:reconcile:{}:{}:NT:g0",
                k.scope(),
                string(row, "effect_id")?
            )
    {
        return None;
    }
    match req.verb.as_str() {
        "effect.status" => {
            let target = req.args.get("target")?;
            (target == &row["effect_id"] || target == &row["reference"]).then_some(())
        }
        "effect.prepare" => {
            let origin = map(&row["workflow_ref"])?;
            (shape(origin, &["wf_id", "occurrence", "step_id"])
                && string(origin, "wf_id")? == "WF-04"
                && string(origin, "step_id")? == "recontract"
                && string(origin, "occurrence")?
                    == format!("{}.{}", k.subject(), k.time_coordinate())
                && matches!(string(row, "status")?, "prepared" | "already_prepared")
                && req.idempotency_key.as_deref() == row["reference"].as_str())
            .then_some(())
        }
        "effect.reconcile" => (req.args.get("original")? == &row["reference"]
            && req.idempotency_key.as_deref() == row["repair_key"].as_str()
            && matches!(
                string(row, "repair_outcome")?,
                "receipted" | "indeterminate" | "confirmed_not_applied"
            ))
        .then_some(()),
        _ => None,
    }
}
pub(super) fn public(req: &ServiceRequest, body: &Object, world: &WorldId) -> Option<()> {
    match req.verb.as_str() {
        "effect.list" => {
            if !shape(body, &["count", "families", "anchor"]) || !tag(&body["anchor"], "anc_") {
                return None;
            }
            let mut count = 0;
            for (family, group) in map(&body["families"])? {
                let V::Array(rows) = group else { return None };
                if family != "recontract" || rows.is_empty() {
                    return None;
                }
                for item in rows {
                    let row = map(item)?;
                    if !shape(row, SUMMARY)
                        || summary(row, world)?.family() != family
                        || !matches!(
                            string(row, "stage")?,
                            "prepared" | "held" | "info_requested"
                        )
                    {
                        return None;
                    }
                    count += 1;
                }
            }
            (number(&body["count"])? == count).then_some(())
        }
        "effect.withdraw" => {
            if !shape(
                body,
                &[
                    "slot",
                    "world",
                    "reference",
                    "effect_id",
                    "effect_digest",
                    "status",
                    "withdrawal_root",
                ],
            ) {
                return None;
            }
            let k = IdempotencyKey::parse(string(body, "reference")?).ok()?;
            (k.world() == world
                && k.family() == "recontract"
                && string(body, "world")? == world.to_string()
                && req.idempotency_key.as_deref() == body["slot"].as_str()
                && req.args.get("target")? == &body["effect_id"]
                && req.args.get("expect_digest")? == &body["effect_digest"]
                && tag(&body["withdrawal_root"], "")
                && matches!(string(body, "status")?, "withdrawn" | "already_withdrawn"))
            .then_some(())
        }
        _ => detail(req, body, world),
    }
}

fn parse_body(args: &Object) -> Result<V, u16> {
    match args.get("body") {
        Some(V::String(s)) => json::parse(s.as_bytes()).map_err(|_| 201),
        Some(o @ V::Object(_)) => Ok(o.clone()),
        None => Ok(V::Object(Object::new())),
        _ => Err(201),
    }
}

pub(super) struct Snapshot {
    row: Object,
    preparation: Option<V>,
}
impl Snapshot {
    pub(super) fn read(req: &ServiceRequest, row: &Object) -> Option<Self> {
        string(row, "anchor")?;
        let preparation = if req.verb == "effect.prepare" {
            Some(parse_body(&req.args).ok()?)
        } else {
            None
        };
        Some(Self {
            row: row.clone(),
            preparation,
        })
    }
}

/// The check twin is local, read-only and limited to the last projection
/// this gateway actually delivered. A cold gateway knows no docket facts.
pub(super) fn check(
    session: &VerifiedSession,
    args: &Object,
    visible: Option<&Snapshot>,
) -> Result<Object, u16> {
    if args.get("tainted") == Some(&V::Bool(true)) {
        return Err(302);
    }
    if args
        .keys()
        .any(|k| !matches!(k.as_str(), "family" | "body"))
    {
        return Err(201);
    }
    let view = visible.map(|v| &v.row);
    let family = string(args, "family").ok_or(201u16)?;
    let raw = parse_body(args)?;
    let body = map(&raw).ok_or(201u16)?;
    if string(body, "target").is_some_and(|v| v == "truth" || v.starts_with("truth_")) {
        return Err(610);
    }
    if args_contain_protected_flag_key(body) {
        return Err(307);
    }
    let snapshot = view.and_then(|v| string(v, "anchor"));
    let context = hash(
        format!(
            "fpline.gym.check/1/{}/{}",
            session.world, session.policy_epoch
        )
        .as_bytes(),
    );
    let anchor = snapshot
        .map(str::to_owned)
        .unwrap_or_else(|| format!("anc_{context}"));
    let witness = anchor.strip_prefix("anc_").ok_or(505u16)?;
    let (owner, body_ok, witness_ok) = match family {
        "recontract" => {
            let shape_ok = shape(body, &["choice", "months", "recipient", "purpose"])
                && matches!(
                    (string(body, "choice"), body.get("months").and_then(number)),
                    (Some("renew"), Some(1..=1200)) | (Some("turnback"), Some(0))
                )
                && scoped(&body["recipient"])
                && scoped(&body["purpose"]);
            // A list anchor or another request's successful projection
            // cannot prove the witnesses for this particular body.
            let current = visible
                .filter(|s| s.preparation.as_ref() == Some(&raw))
                .map(|s| {
                    s.row.get("witness_stale") == Some(&V::Bool(false))
                        && matches!(
                            string(&s.row, "stage"),
                            Some("prepared" | "held" | "info_requested")
                        )
                });
            ("effect.prepare", shape_ok, current)
        }
        "reconcile" => {
            let k = string(body, "original").and_then(|t| IdempotencyKey::parse(t).ok());
            if k.as_ref().is_some_and(|k| k.world() != &session.world) {
                return Err(305);
            }
            let current = view.filter(|v| v.contains_key("reference")).map(|v| {
                v.get("reference") == body.get("original")
                    && string(v, "stage") == Some("indeterminate")
            });
            (
                "effect.reconcile",
                shape(body, &["original"]) && k.is_some_and(|v| v.family() == "recontract"),
                current,
            )
        }
        "withdraw" => {
            let current = view.filter(|v| v.contains_key("effect_id")).map(|v| {
                v.get("effect_id") == body.get("target")
                    && v.get("effect_digest") == body.get("expect_digest")
                    && matches!(
                        string(v, "stage"),
                        Some("prepared" | "held" | "info_requested")
                    )
            });
            (
                "effect.withdraw",
                shape(body, &["target", "expect_digest"])
                    && body.get("target").is_some_and(|v| tag(v, "eff_"))
                    && string(body, "target").and_then(|v| v.strip_prefix("eff_"))
                        == string(body, "expect_digest"),
                current,
            )
        }
        _ => return Err(201),
    };
    let guard = |id: &str, ok: Option<bool>, code: u16, reason: &str| {
        let (status, refusal, why) = match ok {
            Some(true) => ("pass", V::Null, "Satisfied at this visible cut."),
            Some(false) => ("fail", V::string(format!("FPLINE-REF-{code}")), reason),
            None => (
                "indeterminate",
                V::Null,
                "This gateway lacks matching visible evidence for the requested operation.",
            ),
        };
        obj([
            ("guard", V::string(id)),
            ("status", V::string(status)),
            ("reason", V::string(why)),
            ("code", refusal),
            ("fix", V::Array(vec![])),
        ])
    };
    Ok(Object::from([
        ("verb".into(), V::string("effect.check")),
        ("owning_prepare".into(), V::string(owner)),
        ("ready".into(), V::Bool(body_ok && witness_ok == Some(true))),
        ("anchor".into(), V::string(&anchor)),
        ("policy_epoch".into(), V::unsigned(session.policy_epoch)),
        (
            "witnesses".into(),
            V::Array(vec![obj([
                ("id", V::string(&anchor)),
                ("kind", V::string("anchor")),
                ("digest", V::string(witness)),
            ])]),
        ),
        (
            "preconditions".into(),
            V::Array(vec![
                guard(
                    "G-ENV",
                    Some(body_ok),
                    201,
                    "Supply a valid body for the registered operation.",
                ),
                guard(
                    "G-KEY",
                    witness_ok,
                    561,
                    "Use the eligible current effect and generation.",
                ),
            ]),
        ),
        (
            "budget_assumptions".into(),
            V::Array(vec![obj([
                ("kind", V::string("attention_units")),
                ("limit", V::string("bounded_compute")),
                ("observed", V::string("0_domain_writes")),
            ])]),
        ),
    ]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_docket_or_another_preparation_cannot_satisfy_an_unrelated_check() {
        let world = WorldId::parse("sim.w7kq2ma.3e81c0d9").unwrap();
        let mut authority = SessionAuthority::new(world, [37; 32], 1);
        let credential = authority.issue(
            "operator-local",
            [ServiceRoleCap::OperatorRead].into(),
            CallerSurface::InteractiveHuman,
            "fplined",
            1101,
        );
        let session = authority
            .authenticate(&credential, 1101, "fplined")
            .unwrap();
        let args = |months| {
            Object::from([
                ("family".into(), V::string("recontract")),
                (
                    "body".into(),
                    obj([
                        ("choice", V::string("renew")),
                        ("months", V::unsigned(months)),
                        ("recipient", V::string("contract-desk")),
                        ("purpose", V::string("renewal")),
                    ]),
                ),
            ])
        };
        let mut req = ServiceRequest {
            credential,
            peer_uid: 1101,
            audience: "fplined".into(),
            verb: "effect.prepare".into(),
            args: args(12),
            idempotency_key: Some(format!(
                "fpline1:{}:recontract:SYS-G1:CTR-000412:PM2027-03:g0",
                session.world
            )),
        };
        validate(session, &req).unwrap();
        let mut row = Object::from([
            (
                "anchor".into(),
                V::string(format!("anc_{}", hash(b"actor projection"))),
            ),
            ("stage".into(), V::string("held")),
            ("witness_stale".into(), V::Bool(false)),
        ]);
        let probe = |snapshot: Option<&Snapshot>, months| {
            let report = check(session, &args(months), snapshot).unwrap();
            let V::Array(guards) = &report["preconditions"] else {
                return None;
            };
            Some((
                report["ready"].clone(),
                guards.get(1)?.get("status")?.clone(),
            ))
        };
        let unknown = Some((V::Bool(false), V::string("indeterminate")));
        let observed = Snapshot::read(&req, &row).unwrap();
        assert_eq!(probe(None, 12), unknown);
        assert_eq!(
            probe(Some(&observed), 12),
            Some((V::Bool(true), V::string("pass")))
        );
        assert_eq!(probe(Some(&observed), 13), unknown);
        row.insert("witness_stale".into(), V::Bool(true));
        assert_eq!(
            probe(Snapshot::read(&req, &row).as_ref(), 12),
            Some((V::Bool(false), V::string("fail")))
        );
        req.verb = "effect.list".into();
        req.idempotency_key = None;
        req.args = Object::from([("awaiting_release".into(), V::Bool(true))]);
        row.remove("stage");
        row.remove("witness_stale");
        assert_eq!(probe(Snapshot::read(&req, &row).as_ref(), 12), unknown);
    }
}
