//! BD-149. An optional admitted synthetic position window. The host owns
//! the episode journal, reviewer roster, taint and simulated receiver. No
//! external endpoint, actuator or caller-controlled reviewer is involved.
use super::{Custody, Error, Journal, V, encode_sorted, journal, parse};
use crate::gym_storage::EpisodeJournal;
use fpline_authz::{
    ActorKind, AuthenticatedContext, Function, Label, MinterStatus, RoleKind, RoleRegistry,
    ScopeId, ScopedRole, Session, SessionTaint, Surface, WorldId, gym::*,
};
use fpline_claim::Restriction;
use fpline_core::{Digest, EffectDigest, hash::hash};
use fpline_envelope::{Flags, IdempotencyKey as Key};
use fpline_gym_contract::DigestHex;
use fpline_gym_scored::approval::{Authority, Case, Decision, Ensemble, Fixture, Persona, Request};
use fpline_gym_world::{Head, Journal as CutWriter, Release};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

mod candidate;
mod cut;
mod policy;
mod projection;
use candidate::Candidate;
pub(super) use cut::Host;
use policy::Policy;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Fault {
    Custody(Error),
    Denied(u16),
}
impl From<Error> for Fault {
    fn from(e: Error) -> Self {
        Self::Custody(e)
    }
}
impl From<Refusal> for Fault {
    fn from(r: Refusal) -> Self {
        Self::Denied(r.code())
    }
}
impl From<fpline_authz::AuthzError> for Fault {
    fn from(e: fpline_authz::AuthzError) -> Self {
        Refusal::from(e).into()
    }
}
impl Fault {
    pub(super) fn code(self) -> Option<u16> {
        match self {
            Self::Custody(e) => e.refusal(),
            Self::Denied(code) => Some(code),
        }
    }
    pub(super) fn uncertain(self) -> bool {
        matches!(self, Self::Custody(Error::Busy | Error::Storage))
    }
}
type Result<T> = std::result::Result<T, Fault>;
const BAD: Fault = Fault::Denied(201);
const MISMATCH: Fault = Fault::Custody(Error::Replay);

pub(super) fn handles(verb: &str) -> bool {
    matches!(
        verb,
        "effect.prepare"
            | "effect.status"
            | "effect.list"
            | "effect.withdraw"
            | "effect.reconcile"
            | "approval.observe"
            | "approval.advance"
            | "approval.witness"
            | "approval.head"
            | "approval.export"
    )
}
fn object<const N: usize>(rows: [(&str, V); N]) -> V {
    V::Object(rows.into_iter().map(|(k, v)| (k.into(), v)).collect())
}
fn checked(v: &V, required: &[&str], optional: &[&str]) -> Result<()> {
    let V::Object(rows) = v else { return Err(BAD) };
    if required.iter().any(|&k| v.get(k).is_none())
        || rows
            .iter()
            .any(|(k, _)| !required.contains(&k.as_str()) && !optional.contains(&k.as_str()))
    {
        return Err(BAD);
    }
    Ok(())
}
fn at<'a>(v: &'a V, k: &str) -> Result<&'a V> {
    v.get(k).ok_or(BAD)
}
fn text<'a>(v: &'a V, k: &str) -> Result<&'a str> {
    at(v, k)?.as_str().ok_or(BAD)
}
fn number(v: &V, k: &str) -> Result<u64> {
    let V::Number(n) = at(v, k)? else {
        return Err(BAD);
    };
    n.parse().map_err(|_| BAD)
}
fn scope(s: &str) -> Result<ScopeId> {
    ScopeId::parse(s).map_err(|_| BAD)
}
fn digest(s: &str) -> Result<Digest> {
    Digest::parse_hex(s).map_err(|_| BAD)
}
fn effect(s: &str) -> Result<EffectDigest> {
    s.strip_prefix("eff_").ok_or(BAD)?.parse().map_err(|_| BAD)
}
fn key(s: &str) -> Result<Key> {
    Key::parse(s).map_err(|_| BAD)
}
fn bytes(v: &V) -> Result<Vec<u8>> {
    encode_sorted(v).map_err(|_| BAD)
}
fn root(v: &V) -> Result<Digest> {
    Ok(hash(&bytes(v)?))
}
fn field_json(fields: &V, name: &str) -> Result<V> {
    match at(fields, name)? {
        V::String(s) => parse(s.as_bytes()).map_err(|_| BAD),
        obj @ V::Object(_) => Ok(obj.clone()),
        _ => Err(BAD),
    }
}
fn world(s: &str) -> Result<WorldId> {
    WorldId::parse(s).map_err(|_| Refusal::WrongWorld.into())
}
fn flags() -> Result<V> {
    let v = Flags::new().to_value().map_err(|_| MISMATCH)?;
    parse(&fpline_envelope::json::encode(&v).map_err(|_| MISMATCH)?).map_err(|_| MISMATCH)
}
fn with(mut obj: V, name: &str, v: V) -> Result<V> {
    if obj.get(name).is_some() {
        return Err(MISMATCH);
    }
    let V::Object(rows) = &mut obj else {
        return Err(MISMATCH);
    };
    rows.push((name.into(), v));
    Ok(obj)
}
