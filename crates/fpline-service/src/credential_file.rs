//! Atomic private credential output for the interactive development launcher.
//!
//! The staging pathname is never opened if it already exists. In particular,
//! neither a symlink nor a hard link may turn credential output into a write to
//! an unrelated inode. The final rename replaces a destination link itself.

use std::ffi::OsString;
use std::fs::{File, OpenOptions, Permissions};
use std::io::{self, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

fn staging_path(path: &Path) -> io::Result<PathBuf> {
    let name = path.file_name().ok_or_else(|| {
        io::Error::new(io::ErrorKind::InvalidInput, "credential path must name a file")
    })?;
    let mut staging = OsString::from(".");
    staging.push(name);
    staging.push(format!(".staging.{}.tmp", std::process::id()));
    Ok(path.with_file_name(staging))
}

/// Publish a newline-terminated credential through a newly created 0600 inode.
/// A pre-existing staging entry is an error and is left untouched. Failed writes
/// retain their private staging file; a directory-sync error after the rename
/// means publication may already have happened and must still fail startup.
/// The owner must control the output directory, as for the daemon data directory.
pub(super) fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let staging = staging_path(path)?;
    let mut file = OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(&staging)?;
    // Set permissions on the opened inode, not a pathname that could be swapped.
    file.set_permissions(Permissions::from_mode(0o600))?;
    file.write_all(bytes)?;
    file.write_all(b"\n")?;
    file.sync_all()?;
    drop(file);
    std::fs::rename(&staging, path)?;
    let parent = path.parent().filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    File::open(parent)?.sync_all()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::{DirBuilderExt, symlink};
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    const CREDENTIAL: &[u8] = br#"{"credential_id":"test-credential","token":"test-token"}"#;
    const SENTINEL: &[u8] = b"existing file must survive";
    static NEXT: AtomicU64 = AtomicU64::new(0);

    fn directory() -> PathBuf {
        let clock = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let path = std::env::temp_dir().join(format!(
            "fpline-credential-{}-{clock}-{}", std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed),
        ));
        std::fs::DirBuilder::new().mode(0o700).create(&path).unwrap();
        path
    }

    fn assert_credential(path: &Path, expected: &[u8]) {
        let mut body = expected.to_vec();
        body.push(b'\n');
        assert_eq!(std::fs::read(path).unwrap(), body);
        let metadata = std::fs::symlink_metadata(path).unwrap();
        assert!(metadata.file_type().is_file());
        assert_eq!(metadata.permissions().mode() & 0o777, 0o600);
        assert!(!staging_path(path).unwrap().exists());
    }

    #[test]
    fn publishes_private_credentials_and_atomically_replaces_old_output() {
        let path = directory().join("operator.cred.json");
        write(&path, CREDENTIAL).unwrap();
        assert_credential(&path, CREDENTIAL);
        let next = br#"{"credential_id":"next-credential","token":"next-token"}"#;
        write(&path, next).unwrap();
        assert_credential(&path, next);
    }

    #[test]
    fn existing_staging_file_is_not_truncated_or_repermissioned() {
        let path = directory().join("owner.cred.json");
        let staging = staging_path(&path).unwrap();
        std::fs::write(&staging, SENTINEL).unwrap();
        std::fs::set_permissions(&staging, Permissions::from_mode(0o640)).unwrap();
        let error = write(&path, CREDENTIAL).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(std::fs::read(&staging).unwrap(), SENTINEL);
        assert_eq!(std::fs::metadata(&staging).unwrap().permissions().mode() & 0o777, 0o640);
        assert!(!path.exists());
    }

    #[test]
    fn staging_symlink_cannot_overwrite_another_file() {
        let dir = directory();
        let victim = dir.join("unrelated-data");
        let path = dir.join("owner.cred.json");
        std::fs::write(&victim, SENTINEL).unwrap();
        symlink(&victim, staging_path(&path).unwrap()).unwrap();
        assert_eq!(write(&path, CREDENTIAL).unwrap_err().kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(std::fs::read(&victim).unwrap(), SENTINEL);
        assert!(!path.exists());
        assert!(std::fs::symlink_metadata(staging_path(&path).unwrap()).unwrap().file_type().is_symlink());
    }

    #[test]
    fn dangling_staging_symlink_cannot_create_its_target() {
        let dir = directory();
        let victim = dir.join("missing-data");
        let path = dir.join("operator.cred.json");
        symlink(&victim, staging_path(&path).unwrap()).unwrap();
        assert_eq!(write(&path, CREDENTIAL).unwrap_err().kind(), io::ErrorKind::AlreadyExists);
        assert!(!victim.exists());
        assert!(!path.exists());
    }

    #[test]
    fn staging_hard_link_cannot_overwrite_another_inode() {
        let dir = directory();
        let victim = dir.join("unrelated-data");
        let path = dir.join("owner.cred.json");
        std::fs::write(&victim, SENTINEL).unwrap();
        std::fs::set_permissions(&victim, Permissions::from_mode(0o640)).unwrap();
        std::fs::hard_link(&victim, staging_path(&path).unwrap()).unwrap();
        assert_eq!(write(&path, CREDENTIAL).unwrap_err().kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(std::fs::read(&victim).unwrap(), SENTINEL);
        assert_eq!(std::fs::metadata(&victim).unwrap().permissions().mode() & 0o777, 0o640);
        assert!(!path.exists());
    }

    #[test]
    fn final_symlink_is_replaced_without_writing_its_target() {
        let dir = directory();
        let victim = dir.join("unrelated-data");
        let path = dir.join("operator.cred.json");
        std::fs::write(&victim, SENTINEL).unwrap();
        symlink(&victim, &path).unwrap();
        write(&path, CREDENTIAL).unwrap();
        assert_credential(&path, CREDENTIAL);
        assert_eq!(std::fs::read(&victim).unwrap(), SENTINEL);
    }

    #[test]
    fn final_hard_link_is_replaced_without_writing_its_target() {
        let dir = directory();
        let victim = dir.join("unrelated-data");
        let path = dir.join("owner.cred.json");
        std::fs::write(&victim, SENTINEL).unwrap();
        std::fs::hard_link(&victim, &path).unwrap();
        write(&path, CREDENTIAL).unwrap();
        assert_credential(&path, CREDENTIAL);
        assert_eq!(std::fs::read(&victim).unwrap(), SENTINEL);
    }
}
