//! BD-116 read-only twin for BD-148. Only the public pins of this session's
//! budget receipt enter the check. No IPC, simulation clock or key claim.
use super::{Object, V, VerifiedSession, hex, json, shape};
use fpline_core::{
    Digest,
    hash::{Hasher, hash},
};
use fpline_forecast::{is_valid_strong_ed25519_pubkey, receipt_verify::verify_pinned_tst_info};

fn digest(v: &V) -> Option<Digest> {
    let d = Digest::parse_hex(v.as_str()?.strip_prefix("blake3:")?).ok()?;
    (d.as_bytes() != &[0; 32]).then_some(d)
}

fn bytes(v: &V) -> Option<Vec<u8>> {
    let s = v.as_str()?;
    if !hex(v) {
        return None;
    }
    s.as_bytes()
        .chunks_exact(2)
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok())
        .collect()
}

pub(super) fn request(args: &Object) -> Option<Digest> {
    Some(hash(&json::encode(&V::Object(args.clone())).ok()?))
}

/// One authenticated arm per gateway. The scorer still checks its own
/// immutable plan, current budget record and request identity at freeze.
pub(super) struct Enrollment {
    build: Digest,
    config: Digest,
    issuer: [u8; 32],
    policy: Vec<u8>,
    algorithm: Vec<u8>,
    snapshot: Digest,
    pub registered: Option<Digest>,
}

impl Enrollment {
    pub fn read(public: &Object, projection: V) -> Option<Self> {
        let V::Object(fields) = projection else {
            return None;
        };
        if !shape(
            &fields,
            &[
                "agent",
                "config",
                "issuer",
                "policy",
                "algorithm",
                "registered",
            ],
        ) {
            return None;
        }
        let issuer = Digest::parse_hex(fields["issuer"].as_str()?)
            .ok()?
            .into_bytes();
        if !is_valid_strong_ed25519_pubkey(&issuer) {
            return None;
        }
        let registered = match &fields["registered"] {
            V::Null => None,
            value => Some(digest(value)?),
        };
        let build = digest(&fields["agent"])?;
        let config = digest(&fields["config"])?;
        let policy = bytes(&fields["policy"])?;
        let algorithm = bytes(&fields["algorithm"])?;
        let mut base = fields;
        base.remove("registered");
        let snapshot =
            hash(&json::encode(&V::Array(vec![V::Object(public.clone()), V::Object(base)])).ok()?);
        Some(Self {
            build,
            config,
            issuer,
            policy,
            algorithm,
            snapshot,
            registered,
        })
    }

    fn time_valid(&self, args: &Object) -> Option<bool> {
        let build = digest(args.get("agent")?)?;
        let V::Number(when) = args.get("committed_at")? else {
            return None;
        };
        let at = when.parse::<u64>().ok()?;
        let proof = bytes(args.get("time_receipt")?)?;
        let mut h = Hasher::new();
        h.update(build.as_bytes());
        h.update(self.config.as_bytes());
        h.update(&at.to_be_bytes());
        let timestamp = verify_pinned_tst_info(
            &proof,
            &self.issuer,
            &self.policy,
            &self.algorithm,
            h.finalize().as_bytes(),
        )
        .ok()?;
        Some(at > 0 && at <= u64::try_from(timestamp.earliest_defensible_unix_secs).ok()?)
    }
}

fn obj<const N: usize>(entries: [(&str, V); N]) -> V {
    V::Object(
        entries
            .into_iter()
            .map(|(k, v)| (k.to_owned(), v))
            .collect(),
    )
}

fn guard(name: &str, pass: Option<bool>, code: u16, reason: &str) -> V {
    let (status, refusal, why) = match pass {
        None => (
            "indeterminate",
            V::Null,
            "Prerequisite or restricted view prevents evaluation at this anchor.",
        ),
        Some(false) => ("fail", V::string(format!("FPLINE-REF-{code:03}")), reason),
        Some(true) => ("pass", V::Null, "Satisfied at this snapshot."),
    };
    obj([
        ("guard", V::string(name)),
        ("status", V::string(status)),
        ("code", refusal),
        ("reason", V::string(why)),
        ("fix", V::Array(vec![])),
    ])
}

/// Run independent visible checks even on a malformed proof. The anchor
/// represents the last public budget and registration observed via this
/// session. Losing that view requires another (idempotent) budget read.
pub(super) fn report(
    view: Option<&Enrollment>,
    session: &VerifiedSession,
    args: &Object,
) -> Option<Object> {
    let mut head = Hasher::new();
    head.update(b"FPLINE-GYM-CHECK-V1\0");
    head.update(session.world.to_string().as_bytes());
    head.update(&session.policy_epoch.to_be_bytes());
    if let Some(v) = view {
        head.update(v.snapshot.as_bytes());
        if let Some(registered) = v.registered {
            head.update(registered.as_bytes());
        }
    }
    let witness = head.finalize().to_hex();
    let anchor = format!("anc_{}", &witness[..16]);
    let build = args.get("agent").and_then(digest);
    let time = view.map(|v| v.time_valid(args) == Some(true));
    let matches = view.map(|v| build == Some(v.build));
    let body = request(args)?;
    let slot = view.map(|v| v.registered.is_none_or(|previous| previous == body));
    let checks = vec![
        guard(
            "G-TIME",
            time,
            612,
            "Supply the signed timestamp for this build, configuration and time.",
        ),
        guard(
            "G-ENV",
            matches,
            612,
            "Use this arm's enrolled build digest.",
        ),
        guard(
            "G-KEY",
            slot,
            560,
            "This registration slot is bound to another request.",
        ),
        guard(
            "G-BUDGET",
            Some(view.is_some()),
            609,
            "Run gym budget check on this gateway to pin the visible estimate.",
        ),
    ];
    let ready = checks
        .iter()
        .all(|g| g.get("status").and_then(V::as_str) == Some("pass"));
    Some(Object::from([
        ("verb".into(), V::string("gym.agent.check")),
        ("owning_prepare".into(), V::string("gym.agent.register")),
        ("anchor".into(), V::string(&anchor)),
        ("policy_epoch".into(), V::unsigned(session.policy_epoch)),
        ("ready".into(), V::Bool(ready)),
        ("preconditions".into(), V::Array(checks)),
        (
            "witnesses".into(),
            V::Array(vec![obj([
                ("id", V::string(&anchor)),
                ("kind", V::string("anchor")),
                ("digest", V::string(witness)),
            ])]),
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
