//! A daemon over a new folder, and short ways to read its replies.
#![allow(dead_code)]

use fpline_core::WorldId;
use fpline_envelope::{ExitCode, JsonValue, json};
use fpline_service::{
    CallerSurface, ProcessRole, ServiceNode, ServiceRequest, ServiceRoleCap, SessionCredential,
};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const WORLD: &str = "sho.formsix.1";
const WORDING_TOML: &str = include_str!("../../../../registries/wording.toml");

pub fn copy_folder(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let path = entry.unwrap().path();
        let target = to.join(path.file_name().unwrap());
        if path.is_dir() {
            copy_folder(&path, &target)
        } else {
            fs::write(&target, fs::read(&path).unwrap()).unwrap()
        }
    }
}
pub struct Daemon {
    node: ServiceNode,
    credential: SessionCredential,
    pub folder: PathBuf,
    calls: u32,
}
impl Daemon {
    pub fn open(label: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let folder =
            std::env::temp_dir().join(format!("fpl-form6-{label}-{}-{nanos}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let world = WorldId::parse(WORLD).unwrap();
        let mut node = ServiceNode::open(
            ProcessRole::Daemon,
            &folder,
            world,
            [0x55; 32],
            Some(WORDING_TOML),
        )
        .unwrap();
        let roles = BTreeSet::from([
            ServiceRoleCap::PublicRead,
            ServiceRoleCap::OperatorRead,
            ServiceRoleCap::FilingWrite,
            ServiceRoleCap::CertRead,
        ]);
        let credential = node.sessions_mut().issue(
            "op-form6",
            roles,
            CallerSurface::InteractiveHuman,
            "fplined",
            1_000,
        );
        Self {
            node,
            credential,
            folder,
            calls: 0,
        }
    }
    pub fn call(&mut self, verb: &str, args: BTreeMap<String, JsonValue>) -> (ExitCode, JsonValue) {
        self.call_with(verb, args, verb == "filing.ingest")
    }
    pub fn call_with(
        &mut self,
        verb: &str,
        args: BTreeMap<String, JsonValue>,
        keyed: bool,
    ) -> (ExitCode, JsonValue) {
        self.calls += 1;
        let key = keyed.then(|| format!("fpline1:{WORLD}:raw:form6:{}:NT:g0", self.calls));
        let reply = self.node.dispatch(ServiceRequest {
            credential: self.credential.clone(),
            peer_uid: 1_000,
            audience: "fplined".into(),
            verb: verb.into(),
            args,
            idempotency_key: key,
        });
        (
            reply.exit,
            json::parse(&reply.envelope.encode_line().unwrap()).unwrap(),
        )
    }
}
impl Drop for Daemon {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.folder);
    }
}
pub fn at<'a>(mut value: &'a JsonValue, path: &[&str]) -> &'a JsonValue {
    for key in path {
        value = value
            .get(key)
            .unwrap_or_else(|| panic!("no `{key}` in {value:?}"));
    }
    value
}
pub fn list(value: &JsonValue) -> &[JsonValue] {
    let JsonValue::Array(items) = value else {
        panic!("not a list: {value:?}")
    };
    items
}
pub fn refusal(reply: &JsonValue) -> String {
    format!("{:?}", at(reply, &["refusal"]))
}
pub fn text(value: &str) -> JsonValue {
    JsonValue::string(value)
}
pub fn number(value: u64) -> JsonValue {
    JsonValue::unsigned(value)
}
