//! Owner-controlled startup I/O for filing configuration.
//!
//! Parsing grants no new source authority. Installation durably remembers the
//! current policy and registry floors before any session can use the bundle.
//! The existing ledger lock serializes this operation across daemon processes.

use std::collections::BTreeMap;
use std::fmt;
use std::fs::{self, DirBuilder, File, Metadata, Permissions};
use std::io::{ErrorKind, Read};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};

use fpline_core::{Digest, WorldId, hash::hash};
use fpline_envelope::{JsonValue, json};
use fpline_runtime::storage::{DurabilityClass, IntegrityCheck, publish_durable};

use crate::filing_config::{FilingConfigError, FilingDeploymentConfig, MAX_FILING_CONFIG_BYTES};
use crate::{ProcessRole, ServiceNode};

const FENCE_DIRECTORY: &str = "filing-config";
const FENCE_FILE: &str = "current.json";
const MAX_FENCE_BYTES: usize = 4096;

/// Startup diagnostics never include configuration contents or source rights.
#[derive(Debug)]
pub enum FilingConfigIoError {
    OwnerFile(&'static str),
    Configuration(FilingConfigError),
    Fence(&'static str),
}

impl fmt::Display for FilingConfigIoError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OwnerFile(message) | Self::Fence(message) => out.write_str(message),
            Self::Configuration(error) => fmt::Display::fmt(error, out),
        }
    }
}
impl std::error::Error for FilingConfigIoError {}

type Result<T> = std::result::Result<T, FilingConfigIoError>;

fn owner_error(message: &'static str) -> FilingConfigIoError {
    FilingConfigIoError::OwnerFile(message)
}
fn fence_error(message: &'static str) -> FilingConfigIoError {
    FilingConfigIoError::Fence(message)
}
fn current_uid() -> Result<u32> {
    fpline_runtime::unix_peer::current_process_uid()
        .map_err(|_| owner_error("could not verify the service owner's kernel identity"))
}

/// Load one bounded regular file belonging to the running service owner.
/// Group/other-writable files and final-component symlinks are refused.
/// Parent links are resolved once; the resolved ancestry must be controlled by
/// the owner or root (root-owned sticky temporary directories are supported).
pub fn load_filing_deployment(path: &Path) -> Result<FilingDeploymentConfig> {
    let uid = current_uid()?;
    let bytes = read_owned_file(path, uid, MAX_FILING_CONFIG_BYTES)?;
    FilingDeploymentConfig::parse(&bytes).map_err(FilingConfigIoError::Configuration)
}

/// Read forecast trust roots with the same owner and filesystem checks as the filing deployment.
pub fn load_forecast_log_policies(path: &Path) -> Result<crate::forecast_log::ForecastLogPolicies> {
    let bytes = read_owned_file(path, current_uid()?, json::MAX_BYTES)?;
    crate::forecast_log::ForecastLogPolicies::parse(&bytes).map_err(owner_error)
}

fn trusted_directory(path: &Path, uid: u32) -> Result<PathBuf> {
    let directory = fs::canonicalize(path)
        .map_err(|_| owner_error("could not resolve the owner-controlled configuration directory"))?;
    for ancestor in directory.ancestors() {
        let metadata = fs::symlink_metadata(ancestor)
            .map_err(|_| owner_error("could not inspect the configuration directory ancestry"))?;
        let protected_sticky_root = metadata.uid() == 0 && metadata.mode() & 0o1000 != 0;
        if !metadata.is_dir()
            || (metadata.uid() != uid && metadata.uid() != 0)
            || (metadata.mode() & 0o022 != 0 && !protected_sticky_root)
        {
            return Err(owner_error("configuration directories must be controlled by the service owner or root"));
        }
    }
    Ok(directory)
}

fn owned_file_path(path: &Path, uid: u32) -> Result<PathBuf> {
    let parent = path.parent().filter(|value| !value.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let name = path.file_name().ok_or_else(|| owner_error("configuration path must name a regular file"))?;
    Ok(trusted_directory(parent, uid)?.join(name))
}

fn check_file(metadata: &Metadata, uid: u32, bound: usize) -> Result<()> {
    if !metadata.is_file() || metadata.uid() != uid || metadata.mode() & 0o022 != 0 {
        return Err(owner_error("configuration must be an owner-owned regular file without group or other write access"));
    }
    if metadata.len() > bound as u64 {
        return Err(owner_error("configuration file exceeds its byte bound"));
    }
    Ok(())
}

fn same_snapshot(left: &Metadata, right: &Metadata) -> bool {
    left.dev() == right.dev()
        && left.ino() == right.ino()
        && left.len() == right.len()
        && left.mode() == right.mode()
        && left.uid() == right.uid()
        && left.mtime() == right.mtime()
        && left.mtime_nsec() == right.mtime_nsec()
        && left.ctime() == right.ctime()
        && left.ctime_nsec() == right.ctime_nsec()
}

/// The only caller-controlled path component is the canonical source digest.
/// Share the deployment reader's ownership, stable-open and bounded-read rules.
pub(crate) fn read_staged_ecollection(
    data_dir: &Path,
    source: fpline_claim::SourceSha256,
) -> Result<Vec<u8>> {
    read_staged(data_dir, "ecollection", &format!("{}.xml", source.to_hex()), fpline_harvest::ecollection::MAX_FEED_BYTES)
}

/// A filed XBRL instance, up to the size the decoder accepts.
pub(crate) fn read_staged_filing(
    data_dir: &Path,
    source: fpline_claim::SourceSha256,
) -> Result<Vec<u8>> {
    let bound = fpline_xbrl::xbrl::XbrlLimits::default().xml.max_input_bytes;
    read_staged(data_dir, "filings", &format!("{}.xbrl", source.to_hex()), bound)
}

fn read_staged(data_dir: &Path, folder: &str, name: &str, bound: usize) -> Result<Vec<u8>> {
    let mut dir = data_dir.to_path_buf();
    for part in ["ops", folder] {
        dir.push(part);
        if !fs::symlink_metadata(&dir).is_ok_and(|m| m.is_dir()) {
            return Err(owner_error("missing or linked staging directory"));
        }
    }
    read_owned_file(&dir.join(name), current_uid()?, bound)
}

fn read_owned_file(path: &Path, uid: u32, bound: usize) -> Result<Vec<u8>> {
    let path = owned_file_path(path, uid)?;
    // The trusted parent prevents other users from substituting a FIFO or link
    // between inspection and open. Same-owner configuration writers are trusted
    // but must publish a stable snapshot; identity and change checks catch races.
    let before = fs::symlink_metadata(&path)
        .map_err(|_| owner_error("could not inspect the owner configuration file"))?;
    check_file(&before, uid, bound)?;
    let mut file = File::open(&path)
        .map_err(|_| owner_error("could not open the owner configuration file"))?;
    let opened = file.metadata().map_err(|_| owner_error("could not inspect the opened configuration file"))?;
    check_file(&opened, uid, bound)?;
    if !same_snapshot(&before, &opened) {
        return Err(owner_error("configuration file changed while being opened"));
    }
    let mut bytes = Vec::new();
    (&mut file).take(bound as u64 + 1).read_to_end(&mut bytes)
        .map_err(|_| owner_error("could not read the owner configuration file"))?;
    if bytes.len() > bound {
        return Err(owner_error("configuration file exceeds its byte bound"));
    }
    let after_file = file.metadata().map_err(|_| owner_error("could not recheck the opened configuration file"))?;
    let after_path = fs::symlink_metadata(&path)
        .map_err(|_| owner_error("configuration file changed while being read"))?;
    check_file(&after_path, uid, bound)?;
    if !same_snapshot(&opened, &after_file) || !same_snapshot(&after_file, &after_path) {
        return Err(owner_error("configuration file changed while being read"));
    }
    Ok(bytes)
}

#[derive(Debug, Eq, PartialEq)]
struct Fence {
    world: WorldId,
    policy_epoch: u64,
    policy_digest: Digest,
    authorization_digest: Digest,
    bases_epoch: u64,
    bases_digest: Digest,
    registry_digest: Digest,
}

impl Fence {
    fn from_config(config: &FilingDeploymentConfig) -> Self {
        Self {
            world: config.world().clone(),
            policy_epoch: config.policy_epoch(),
            policy_digest: config.policy_digest(),
            authorization_digest: config.authorization_digest(),
            bases_epoch: config.bases_epoch(),
            bases_digest: config.bases_digest(),
            registry_digest: config.registry_digest(),
        }
    }

    fn encode(&self) -> Result<Vec<u8>> {
        json::encode(&JsonValue::Object(BTreeMap::from([
            ("schema".into(), JsonValue::string("fpline.filing-config-fence/1")),
            ("world".into(), JsonValue::string(self.world.to_string())),
            ("policy_epoch".into(), JsonValue::unsigned(self.policy_epoch)),
            ("policy_digest".into(), JsonValue::string(self.policy_digest.to_hex())),
            ("authorization_digest".into(), JsonValue::string(self.authorization_digest.to_hex())),
            ("bases_epoch".into(), JsonValue::unsigned(self.bases_epoch)),
            ("bases_digest".into(), JsonValue::string(self.bases_digest.to_hex())),
            ("registry_digest".into(), JsonValue::string(self.registry_digest.to_hex())),
        ]))).map_err(|_| fence_error("could not encode the filing configuration fence"))
    }

    fn decode(bytes: &[u8]) -> Result<Self> {
        let bad = || fence_error("the persisted filing configuration fence is malformed");
        if bytes.len() > MAX_FENCE_BYTES { return Err(bad()); }
        let value = json::parse(bytes).map_err(|_| bad())?;
        let JsonValue::Object(fields) = &value else { return Err(bad()); };
        const KEYS: [&str; 8] = [
            "schema", "world", "policy_epoch", "policy_digest", "authorization_digest",
            "bases_epoch", "bases_digest", "registry_digest",
        ];
        if fields.len() != KEYS.len() || KEYS.iter().any(|key| !fields.contains_key(*key)) {
            return Err(bad());
        }
        let text = |key: &str| fields.get(key).and_then(JsonValue::as_str).ok_or_else(bad);
        let number = |key: &str| {
            let Some(JsonValue::Number(raw)) = fields.get(key) else { return Err(bad()); };
            let value = raw.parse::<u64>().map_err(|_| bad())?;
            if value == 0 || value.to_string() != *raw { return Err(bad()); }
            Ok(value)
        };
        let digest = |key: &str| {
            let value = Digest::parse_hex(text(key)?).map_err(|_| bad())?;
            if value == Digest::from_bytes([0; 32]) { return Err(bad()); }
            Ok(value)
        };
        if text("schema")? != "fpline.filing-config-fence/1" { return Err(bad()); }
        Ok(Self {
            world: WorldId::parse(text("world")?).map_err(|_| bad())?,
            policy_epoch: number("policy_epoch")?,
            policy_digest: digest("policy_digest")?,
            authorization_digest: digest("authorization_digest")?,
            bases_epoch: number("bases_epoch")?,
            bases_digest: digest("bases_digest")?,
            registry_digest: digest("registry_digest")?,
        })
    }

    fn follows(&self, previous: &Self) -> bool {
        self.world == previous.world
            && self.policy_epoch >= previous.policy_epoch
            && (self.policy_epoch != previous.policy_epoch
                || (self.policy_digest == previous.policy_digest
                    && self.authorization_digest == previous.authorization_digest))
            && self.bases_epoch >= previous.bases_epoch
            && (self.bases_epoch != previous.bases_epoch
                || (self.bases_digest == previous.bases_digest
                    && self.registry_digest == previous.registry_digest))
    }
}

impl ServiceNode {
    /// Install a parsed deployment bundle exactly once, during daemon startup.
    /// This node already owns the ledger's exclusive process lock. Policy and
    /// basis floors are checked independently and persisted before installation.
    /// The fence is owner deployment state, not a source admission or a receipt.
    pub fn install_filing_deployment(&mut self, config: FilingDeploymentConfig) -> Result<()> {
        if self.role != ProcessRole::Daemon {
            return Err(fence_error("filing read configuration is only installed by the daemon role"));
        }
        if self.filing_reads.is_some() || self.sessions.has_issued_sessions() {
            return Err(fence_error("filing deployment configuration must be installed before serving sessions"));
        }
        if config.world() != self.sessions.active_world() {
            return Err(fence_error("filing deployment configuration belongs to another service world"));
        }
        let uid = current_uid()?;
        let ops = trusted_directory(&self.data_dir.join("ops"), uid)?;
        let directory = ops.join(FENCE_DIRECTORY);
        let created_directory = match DirBuilder::new().mode(0o700).create(&directory) {
            Ok(()) => true,
            Err(error) if error.kind() == ErrorKind::AlreadyExists => false,
            Err(_) => return Err(fence_error("could not create the private filing configuration fence directory")),
        };
        let metadata = fs::symlink_metadata(&directory)
            .map_err(|_| fence_error("could not inspect the filing configuration fence directory"))?;
        if !metadata.is_dir() || metadata.uid() != uid || metadata.mode() & 0o077 != 0 {
            return Err(fence_error("filing configuration fence directory must be owner-owned and private"));
        }
        // Persist the new directory name, including a retry after a previous
        // installation failed between directory creation and its parent flush.
        File::open(&ops).and_then(|file| file.sync_all())
            .map_err(|_| fence_error("could not persist the filing configuration fence directory"))?;
        let path = directory.join(FENCE_FILE);
        let candidate = Fence::from_config(&config);
        let existing = match fs::symlink_metadata(&path) {
            Ok(_) => Some(read_owned_file(&path, uid, MAX_FENCE_BYTES)?),
            Err(error) if error.kind() == ErrorKind::NotFound && created_directory => None,
            Err(error) if error.kind() == ErrorKind::NotFound => return Err(fence_error(
                "an existing filing configuration deployment has lost its fence; reviewed owner recovery is required")),
            Err(_) => return Err(fence_error("could not inspect the persisted filing configuration fence")),
        };
        if let Some(bytes) = &existing {
            let previous = Fence::decode(bytes)?;
            if !candidate.follows(&previous) {
                return Err(fence_error("filing policy, reader bindings, mappings or unit registry would roll back or change within an epoch"));
            }
        }
        let bytes = candidate.encode()?;
        let same = existing.as_deref() == Some(bytes.as_slice());
        publish_durable(&directory, FENCE_FILE, &bytes, IntegrityCheck::Blake3(hash(&bytes)),
            DurabilityClass::Durable, same)
            .map_err(|_| fence_error("could not durably publish the filing configuration fence"))?;
        // publish_durable uses the process umask; the enclosing 0700 directory
        // keeps the staged file private. Pin the final mode and flush it too.
        let file = File::open(&path).map_err(|_| fence_error("could not reopen the filing configuration fence"))?;
        file.set_permissions(Permissions::from_mode(0o600))
            .and_then(|()| file.sync_all())
            .map_err(|_| fence_error("could not persist private filing configuration fence permissions"))?;
        File::open(&directory).and_then(|file| file.sync_all())
            .map_err(|_| fence_error("could not flush the filing configuration fence directory"))?;
        self.sessions.initialize_policy_epoch(config.policy_epoch()).map_err(fence_error)?;
        self.configure_filing_reads(config.into_read_config())
            .map_err(fence_error)
    }

    /// A previously configured deployment must be restarted with its explicit
    /// owner bundle. Missing or unreadable state never silently disables it.
    pub fn ensure_no_pinned_filing_deployment(&self) -> Result<()> {
        match fs::symlink_metadata(self.data_dir.join("ops").join(FENCE_DIRECTORY)) {
            Ok(_) => Err(fence_error("this deployment requires --filing-config on every daemon start")),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
            Err(_) => Err(fence_error("could not inspect the existing filing configuration deployment")),
        }
    }
}
