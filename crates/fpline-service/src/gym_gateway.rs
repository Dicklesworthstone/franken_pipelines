//! Actor-only transport for the simulation gateway. The gateway never
//! links the scorer or owns private scorer state. It checks each reply
//! against the actor view and evaluates checks from local snapshots.
mod effects;
mod enrollment;
use crate::{
    CallerSurface, ServiceReply, ServiceRequest, ServiceRoleCap, SessionAuthority,
    SessionCredential, VerifiedSession,
};
use fpline_core::{Digest, WorldId};
use fpline_envelope::{
    Envelope, ExitCode, IdempotencyKey, JsonValue as V, Mode, Refusal, json,
    wire_args::{args_contain_protected_flag_key, is_valid_wire_verb},
};
use fpline_formats::json as wire;
use fpline_gym_contract::{AccessView, BudgetSpec, SealReceipt};
use fpline_runtime::unix_peer;
use std::{
    collections::BTreeMap,
    fs,
    io::{Read, Write},
    net::Shutdown,
    os::unix::{
        fs::{DirBuilderExt, MetadataExt, PermissionsExt},
        net::{UnixListener, UnixStream},
    },
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

type Object = BTreeMap<String, V>;

/// No ServiceNode, ledger, snapshot publisher or operator write role.
pub struct Gateway {
    socket: PathBuf,
    scorer: u32,
    user: u32,
    mode: Mode,
    sessions: SessionAuthority,
    enrollment: Option<enrollment::Enrollment>,
    visible_effect: Option<Object>,
}

impl Gateway {
    /// Issue one read-scoped, per-process session. The gateway accepts
    /// only its own UID, with a distinct peer UID on the other side.
    pub fn open(
        world: WorldId,
        secret: [u8; 32],
        socket: PathBuf,
        scorer: u32,
    ) -> Result<(Self, SessionCredential), &'static str> {
        let user = unix_peer::current_process_uid().map_err(|_| "no peer credentials")?;
        let mode = match world {
            WorldId::ShadowPublic { .. } => {
                return Err("public identities cannot operate a gym gateway");
            }
            WorldId::ShadowOperator { .. } => Mode::Shadow,
            WorldId::Live { .. } => Mode::LiveAdvisory,
            WorldId::Sim { .. } => Mode::Gym,
        };
        if !socket.is_absolute()
            || user == 0
            || scorer == 0
            || user == scorer
            || cfg!(feature = "role-scorer")
        {
            return Err("gym gateway requires an isolated non-public process and scorer UID");
        }
        let mut sessions = SessionAuthority::new(world, secret, 1);
        let credential = sessions.issue(
            "operator-local",
            [ServiceRoleCap::OperatorRead].into(),
            CallerSurface::InteractiveHuman,
            "fplined",
            user,
        );
        Ok((
            Self {
                socket,
                scorer,
                user,
                sessions,
                mode,
                enrollment: None,
                visible_effect: None,
            },
            credential,
        ))
    }

    /// Use a fresh listener inside an actor-private directory. Never
    /// replace a preexisting file or reuse another gateway's endpoint.
    pub fn serve(mut self, path: &Path, max_requests: Option<usize>) -> std::io::Result<()> {
        let parent = path
            .parent()
            .filter(|p| p.is_absolute())
            .ok_or(std::io::ErrorKind::InvalidInput)?;
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(parent)?;
        let dir = fs::symlink_metadata(parent)?;
        if !dir.is_dir()
            || dir.uid() != self.user
            || dir.mode() & 0o777 != 0o700
            || parent.canonicalize()? != parent
        {
            return Err(std::io::ErrorKind::PermissionDenied.into());
        }
        let listener = UnixListener::bind(path)?;
        fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
        for stream in listener.incoming().take(max_requests.unwrap_or(usize::MAX)) {
            // A single malformed or abandoned request cannot end service.
            let _ = crate::socket::handle_frame(stream?, crate::DEFAULT_PEER_IO_TIMEOUT, |req| {
                self.dispatch(&req)
            });
        }
        Ok(())
    }
}

fn shape(map: &Object, keys: &[&str]) -> bool {
    map.len() == keys.len() && keys.iter().all(|k| map.contains_key(*k))
}
fn hex(v: &V) -> bool {
    v.as_str().is_some_and(|s| {
        !s.is_empty()
            && s.len() <= 65_536
            && s.len().is_multiple_of(2)
            && s.bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
    })
}
fn pin(v: &V) -> bool {
    v.as_str()
        .and_then(|s| s.strip_prefix("blake3:"))
        .is_some_and(|s| Digest::parse_hex(s).is_ok())
}
fn contract_value(v: &V) -> Option<wire::Value> {
    wire::parse(&json::encode(v).ok()?).ok()
}

fn public_result(req: &ServiceRequest, body: &Object) -> Option<()> {
    let safe = match req.verb.as_str() {
        "gym.agent.register" => {
            shape(body, &["agent_commitment", "committed_at_anchor"])
                && pin(&body["agent_commitment"])
                && body["committed_at_anchor"]
                    .as_str()
                    .and_then(|s| s.strip_prefix("anc_"))
                    .is_some_and(|s| {
                        s.len() == 16
                            && s.bytes()
                                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
                    })
        }
        "gym.budget.check" if shape(body, &["task", "estimate"]) => {
            let v = contract_value(&body["estimate"])?;
            let b = BudgetSpec::from_json(&v, "estimate").ok()?;
            body["task"] == req.args["task"]
                && wire::encode_sorted(&b.to_json()).ok()?
                    == json::encode(&body["estimate"]).ok()?
        }
        "gym.receipt.show" if shape(body, &["receipt", "agent_timestamp", "seed_timestamp"]) => {
            let v = contract_value(&body["receipt"])?;
            let r = SealReceipt::from_json(&v, AccessView::Actor).ok()?;
            let public = r.to_json_for_view(AccessView::Actor).ok()?;
            r.revealed_seed.is_none()
                && Some(r.episode.as_str()) == req.args["episode"].as_str()
                && wire::encode_sorted(&public).ok()? == json::encode(&body["receipt"]).ok()?
                && hex(&body["agent_timestamp"])
                && hex(&body["seed_timestamp"])
        }
        _ => false,
    };
    safe.then_some(())
}

fn validate(session: &VerifiedSession, req: &ServiceRequest) -> Result<(), u16> {
    // The authority for an operator receipt is still the arm's kernel
    // identity. No enrollment, start or budget operation crosses worlds.
    if !matches!(session.world, WorldId::Sim { .. })
        && !(req.verb == "gym.receipt.show"
            && matches!(
                session.world,
                WorldId::ShadowOperator { .. } | WorldId::Live { .. }
            ))
    {
        return Err(305);
    }
    let a = &req.args;
    match req.verb.as_str() {
        "effect.prepare" | "effect.reconcile" | "effect.list" | "effect.status"
        | "effect.withdraw" | "effect.check" => effects::validate(session, req)?,
        "gym.agent.check" => {
            if req.idempotency_key.is_some()
                || !shape(a, &["agent", "committed_at", "time_receipt"])
            {
                return Err(602);
            }
        }
        "gym.agent.register" => {
            let k = req
                .idempotency_key
                .as_deref()
                .and_then(|s| IdempotencyKey::parse(s).ok())
                .ok_or(305u16)?;
            if k.world() != &session.world {
                return Err(305);
            }
            // One immutable enrollment per authenticated principal per plan.
            if k.family() != "gym"
                || k.scope() != session.principal_id
                || k.subject() != "agent"
                || k.time_coordinate() != "NT"
                || k.generation() != 0
            {
                return Err(560);
            }
            if !shape(a, &["agent", "committed_at", "time_receipt"]) {
                return Err(602);
            }
            if !pin(&a["agent"])
                || !hex(&a["time_receipt"])
                || !matches!(&a["committed_at"],V::Number(n) if n.parse::<u64>().is_ok())
            {
                return Err(612);
            }
        }
        "gym.budget.check" | "gym.receipt.show" => {
            let field = if req.verb == "gym.receipt.show" {
                "episode"
            } else {
                "task"
            };
            if req.idempotency_key.is_some() || !shape(a, &[field]) {
                return Err(602);
            }
            if a[field]
                .as_str()
                .is_none_or(|s| s.is_empty() || s.len() > 128)
            {
                return Err(604);
            }
        }
        _ => return Err(602),
    }
    Ok(())
}

impl Gateway {
    fn relay(&mut self, session: &VerifiedSession, req: &ServiceRequest) -> Result<Object, u16> {
        if session.bound_uid != self.user
            || session.principal_id != "operator-local"
            || !session.roles.contains(&ServiceRoleCap::OperatorRead)
        {
            return Err(306);
        }
        validate(session, req)?;
        if req.verb == "effect.check" {
            return effects::check(session, &req.args, self.visible_effect.as_ref());
        }
        if req.verb == "gym.agent.check" {
            return enrollment::report(self.enrollment.as_ref(), session, &req.args).ok_or(505u16);
        }
        let mut socket = UnixStream::connect(&self.socket).map_err(|_| 542u16)?;
        if unix_peer::blocking_peer_uid(&mut socket).ok() != Some(self.scorer) {
            return Err(306);
        }
        let is_effect = req.verb.starts_with("effect.");
        let args = if is_effect {
            effects::arguments(session, req)
        } else {
            V::Object(req.args.clone())
        };
        let request = V::Object(BTreeMap::from([
            ("verb".into(), V::string(&req.verb)),
            ("args".into(), args),
        ]));
        let mut frame = json::encode(&request).map_err(|_| 602u16)?;
        frame.push(b'\n');
        let deadline = Instant::now() + Duration::from_secs(4);
        let remaining = || {
            deadline
                .checked_duration_since(Instant::now())
                .ok_or(505u16)
        };
        let mut rest = frame.as_slice();
        while !rest.is_empty() {
            socket
                .set_write_timeout(Some(remaining()?))
                .map_err(|_| 505u16)?;
            let n = socket.write(rest).map_err(|_| 505u16)?;
            if n == 0 {
                return Err(505);
            }
            rest = &rest[n..];
        }
        socket.shutdown(Shutdown::Write).map_err(|_| 505u16)?;
        let mut bytes = Vec::new();
        let mut part = [0; 8192];
        loop {
            socket
                .set_read_timeout(Some(remaining()?))
                .map_err(|_| 505u16)?;
            let n = socket.read(&mut part).map_err(|_| 505u16)?;
            if n == 0 {
                break;
            }
            if bytes.len() + n > json::MAX_BYTES {
                return Err(505);
            }
            bytes.extend_from_slice(&part[..n]);
        }
        if bytes.pop() != Some(b'\n') || bytes.contains(&b'\n') {
            return Err(505);
        }
        let V::Object(mut reply) = json::parse(&bytes).map_err(|_| 505u16)? else {
            return Err(505);
        };
        if reply.len() != 1 {
            return Err(505);
        }
        if let Some(V::Number(n)) = reply.get("refusal") {
            return Err(match n.parse::<u16>() {
                Ok(code @ (201 | 301 | 302 | 304 | 306 | 307 | 308 | 309 | 322 | 561 | 610))
                    if is_effect =>
                {
                    code
                }
                Ok(code @ (305 | 560 | 601 | 602 | 604 | 606 | 609 | 611 | 612 | 613 | 614)) => {
                    code
                }
                _ => 505,
            });
        }
        let Some(V::Object(mut body)) = reply.remove("result") else {
            return Err(505);
        };
        if is_effect {
            effects::public(req, &body, &session.world).ok_or(505u16)?;
            self.visible_effect = body.contains_key("anchor").then(|| body.clone());
            return Ok(body);
        }
        let snapshot = if req.verb == "gym.budget.check" {
            let projection = body.remove("enrollment").ok_or(505u16)?;
            Some(enrollment::Enrollment::read(&body, projection).ok_or(505u16)?)
        } else {
            None
        };
        public_result(req, &body).ok_or(505u16)?;
        if let Some(view) = snapshot {
            self.enrollment = Some(view);
        } else if req.verb == "gym.agent.register"
            && let Some(view) = &mut self.enrollment
        {
            view.registered = Some(enrollment::request(&req.args).ok_or(505u16)?);
        }
        Ok(body)
    }
    fn dispatch(&mut self, req: &ServiceRequest) -> Result<ServiceReply, String> {
        let verb = if is_valid_wire_verb(&req.verb) {
            &req.verb
        } else {
            "service.dispatch"
        };
        let result = match self
            .sessions
            .authenticate(&req.credential, req.peer_uid, &req.audience)
        {
            Err(e) => Err(e.refusal_code()),
            Ok(_) if args_contain_protected_flag_key(&req.args) => Err(307),
            Ok(session) => self.relay(&session.clone(), req),
        };
        let (outcome, exit, human) = match result {
            Ok(data) => (
                Ok(data),
                ExitCode::Ok,
                format!("{verb} accepted by gym custody"),
            ),
            Err(code) => {
                let title = match code {
                    201 => "NoClaimInDomain",
                    301 => "SocWall",
                    302 => "SessionTainted",
                    304 => "MissingToken",
                    305 => "WorldMismatch",
                    306 => "RoleNotHeld",
                    307 => "FlagAssertion",
                    308 => "TokenExpiredOrReplayed",
                    309 => "MintSurface",
                    322 => "SelfApproval",
                    542 => "WriterDegraded",
                    560 => "KeyConflict",
                    561 => "StaleAnchor",
                    601 => "SealedTruthAccess",
                    602 => "AccessClassViolation",
                    604 => "UnknownEpisode",
                    606 => "BudgetExhausted",
                    609 => "EstimateMissing",
                    610 => "TruthWorldTool",
                    611 => "DiscoveryConfirmation",
                    612 => "RunBeforeCommit",
                    613 => "AlphaAllowanceUnavailable",
                    614 => "ReplayMismatch",
                    _ => "Indeterminate",
                };
                let exit = match code {
                    201 => ExitCode::DomainLaw,
                    505 => ExitCode::Indeterminate,
                    542 => ExitCode::Degraded,
                    560 | 561 => ExitCode::Conflict,
                    _ => ExitCode::Authorization,
                };
                let why = match code {
                    305 if verb == "effect.list" && self.mode == Mode::Shadow => {
                        "Shadow has no minter or release docket. No visible target or bound company is available here."
                    }
                    305 => {
                        "Use the enrolled world. Only signed receipt reads are available outside Gym."
                    }
                    609 => "Record the task estimate with gym budget check first.",
                    612 => "A matching externally timed agent commitment is required.",
                    505 => "The custody result could not be verified. Retry the identical request.",
                    542 => "The scorer is unavailable.",
                    _ => "The requested operation is unavailable in this gym session.",
                };
                let mut refusal =
                    Refusal::new(code, title, why, vec![], vec![]).map_err(|e| e.to_string())?;
                if req.verb == "gym.agent.register"
                    && matches!(code, 560 | 612)
                    && let Some(view) = &self.enrollment
                    && let Ok(session) =
                        self.sessions
                            .authenticate(&req.credential, req.peer_uid, &req.audience)
                    && let Some(report) = enrollment::report(Some(view), session, &req.args)
                    && let Some(V::Array(rows)) = report.get("preconditions")
                {
                    let other = if code == 560 { 612 } else { 560 };
                    let id = format!("FPLINE-REF-{other}");
                    if rows
                        .iter()
                        .any(|row| row.get("code").and_then(V::as_str) == Some(id.as_str()))
                    {
                        let (title, why) = if other == 560 {
                            (
                                "KeyConflict",
                                "This registration slot is bound to another request.",
                            )
                        } else {
                            (
                                "RunBeforeCommit",
                                "Check this build and the timestamp proof against the visible budget snapshot.",
                            )
                        };
                        let second = Refusal::new(other, title, why, vec![], vec![])
                            .map_err(|e| e.to_string())?;
                        refusal = refusal
                            .with_also_failing(vec![second])
                            .map_err(|e| e.to_string())?;
                    }
                }
                (
                    Err(refusal),
                    exit,
                    format!(
                        "FPLINE-REF-{code:03} {title}\n{why}\nDisposition terminal (FPLINE-REF-{code:03})"
                    ),
                )
            }
        };
        let anchor = outcome
            .as_ref()
            .ok()
            .and_then(|v| v.get("anchor"))
            .and_then(V::as_str)
            .map(str::to_owned);
        let envelope =
            Envelope::from_outcome(verb, anchor, self.mode, outcome).map_err(|e| e.to_string())?;
        Ok(ServiceReply {
            envelope,
            human,
            exit,
        })
    }
}
