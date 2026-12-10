//! Symlink-hardened directory, collision-free archive path, and lane-secret persistence helpers (`BD-954`).

use std::ffi::OsStr;
use std::fs;
use std::io::Write as _;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use fpline_core::hash::{Hasher, hash};

use crate::storage::{DurableFs, FlushMode, OsDurableFs};

/// Return a collision-free archive path inside `dir` (rejecting path separators/`..`, preserving
/// trailing file extensions such as `.json`, bounding retries, and keeping names `<= 255` UTF-8 bytes).
pub fn unique_archive_dest(dir: &Path, name: &OsStr, content: &[u8]) -> std::io::Result<PathBuf> {
    let mut comps = Path::new(name).components();
    let raw = name.as_encoded_bytes();
    if raw.iter().any(|b| matches!(b, b'/' | b'\\' | b'\0'))
        || !matches!((comps.next(), comps.next()), (Some(Component::Normal(c)), None) if c == name)
    {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "archive filename must be a single normal path component",
        ));
    }
    let base = dir.join(name);
    match fs::symlink_metadata(&base) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(base),
        Err(e) => return Err(e),
        Ok(_) => {}
    }
    let tag = &hash(content).to_hex()[..12];
    let lossy = name.to_string_lossy();
    let (stem, ext) = match lossy.rfind('.') {
        Some(dot) if dot > 0 && lossy.len() - dot <= 32 => (&lossy[..dot], &lossy[dot..]),
        _ => (lossy.as_ref(), ""),
    };
    for n in 0..10_000u64 {
        let prefix = if n == 0 {
            format!("{tag}.")
        } else {
            format!("{tag}.{n}.")
        };
        let keep_ext = if prefix.len() + ext.len() < 255 {
            ext
        } else {
            ""
        };
        let max_stem = 255usize.saturating_sub(prefix.len() + keep_ext.len());
        let mut end = stem.len().min(max_stem);
        while end > 0 && !stem.is_char_boundary(end) {
            end -= 1;
        }
        let cand = dir.join(format!("{prefix}{}{keep_ext}", &stem[..end]));
        match fs::symlink_metadata(&cand) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(cand),
            Err(e) => return Err(e),
            Ok(_) => {}
        }
    }
    Err(std::io::Error::new(
        std::io::ErrorKind::AlreadyExists,
        "exhausted archive collision suffixes",
    ))
}

/// Validate (and optionally create) `<data_dir>/harvester` and an optional single normal child `sub`,
/// refusing empty/`..` traversal paths and symlinks at `<data_dir>`, `harvester`, and `<sub>`.
pub fn ensure_harvester_dir(
    data_dir: &Path,
    sub: Option<&str>,
    create: bool,
) -> Result<Option<PathBuf>, String> {
    if data_dir.as_os_str().is_empty()
        || data_dir
            .components()
            .any(|c| matches!(c, Component::ParentDir))
    {
        return Err(format!(
            "refusing empty or parent-traversal data_dir {}",
            data_dir.display()
        ));
    }
    let check_or_make = |p: &Path, recursive: bool, label: &str| -> Result<bool, String> {
        match fs::symlink_metadata(p) {
            Ok(m) if !m.file_type().is_symlink() && m.file_type().is_dir() => Ok(true),
            Ok(_) => Err(format!(
                "refusing symlink or non-directory {label} {}",
                p.display()
            )),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound && !create => Ok(false),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                let r = if recursive {
                    fs::create_dir_all(p)
                } else {
                    fs::create_dir(p)
                };
                if let Err(ce) = r && ce.kind() != std::io::ErrorKind::AlreadyExists {
                    return Err(format!("create {label} {}: {ce}", p.display()));
                }
                match fs::symlink_metadata(p) {
                    Ok(m) if !m.file_type().is_symlink() && m.file_type().is_dir() => Ok(true),
                    Ok(_) => Err(format!(
                        "refusing symlink or non-directory {label} {}",
                        p.display()
                    )),
                    Err(se) => Err(format!("stat {label} {}: {se}", p.display())),
                }
            }
            Err(e) => Err(format!("stat {label} {}: {e}", p.display())),
        }
    };
    let root: PathBuf = data_dir.components().collect();
    if !check_or_make(&root, true, "data_dir")? {
        return Ok(None);
    }
    let harv = root.join("harvester");
    if !check_or_make(&harv, false, "harvester dir")? {
        return Ok(None);
    }
    let Some(child) = sub else {
        return Ok(Some(harv));
    };
    let mut cc = Path::new(child).components();
    if !matches!((cc.next(), cc.next()), (Some(Component::Normal(_)), None)) {
        return Err(format!("invalid harvester subdir '{child}'"));
    }
    let target = harv.join(child);
    if !check_or_make(&target, false, child)? {
        return Ok(None);
    }
    Ok(Some(target))
}

/// Load or atomically publish `ops/lane_secret.key` (`0600`, no-symlink open, non-degenerate).
pub fn load_or_create_lane_secret(
    ops_dir: &Path,
    session_secret: &[u8; 32],
) -> Result<[u8; 32], String> {
    let om = fs::symlink_metadata(ops_dir).map_err(|e| format!("stat ops dir: {e}"))?;
    if om.file_type().is_symlink() || !om.file_type().is_dir() {
        return Err(format!(
            "refusing symlink or non-directory ops dir {}",
            ops_dir.display()
        ));
    }
    let key_path = ops_dir.join("lane_secret.key");
    let mut os_fs = OsDurableFs::new();
    let read_valid = |_fs_ref: &mut OsDurableFs| -> Result<Option<[u8; 32]>, String> {
        #[cfg(unix)]
        let bytes = {
            use std::io::Read as _;
            use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
            let mut opts = fs::OpenOptions::new();
            opts.read(true)
                .custom_flags(crate::storage::unix_nofollow_nonblock_flags());
            let file = match opts.open(&key_path) {
                Ok(f) => f,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
                Err(e) => return Err(format!("open lane_secret.key: {e}")),
            };
            let meta = file
                .metadata()
                .map_err(|e| format!("fstat lane_secret.key: {e}"))?;
            if !meta.file_type().is_file() {
                return Err("refusing symlink or non-file ops/lane_secret.key".into());
            }
            let mode = meta.permissions().mode();
            if mode & 0o7177 != 0 {
                return Err(format!(
                    "ops/lane_secret.key has insecure permissions {:04o}; expected 0600",
                    mode & 0o7777
                ));
            }
            let mut buf = Vec::with_capacity(33);
            file.take(33)
                .read_to_end(&mut buf)
                .map_err(|e| format!("read lane_secret.key: {e}"))?;
            buf
        };
        #[cfg(not(unix))]
        let Some(bytes) = _fs_ref
            .read_bytes_bounded_opt(&key_path, 64)
            .map_err(|e| format!("read lane_secret.key: {e}"))?
        else {
            return Ok(None);
        };
        let arr: [u8; 32] = bytes
            .try_into()
            .map_err(|_| "corrupt ops/lane_secret.key: expected 32 bytes".to_owned())?;
        if arr.iter().all(|&b| b == arr[0]) {
            return Err("degenerate constant-byte ops/lane_secret.key".into());
        }
        Ok(Some(arr))
    };
    if let Some(arr) = read_valid(&mut os_fs)? {
        return Ok(arr);
    }
    let mut h = Hasher::new();
    h.update(b"fpline.service.lane_secret.v1");
    h.update(session_secret);
    let mut secret = *h.finalize().as_bytes();
    if secret.iter().all(|&b| b == secret[0]) {
        let mut h2 = Hasher::new();
        h2.update(&secret);
        h2.update(&[1]);
        secret = *h2.finalize().as_bytes();
    }
    static LANE_NONCE: AtomicU64 = AtomicU64::new(1);
    let mut staged = None;
    for _ in 0..64 {
        let cand = ops_dir.join(format!(
            ".lane_secret.{}.{}.tmp",
            std::process::id(),
            LANE_NONCE.fetch_add(1, Ordering::Relaxed)
        ));
        let mut opts = fs::OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        match opts.open(&cand) {
            Ok(f) => {
                staged = Some((cand, f));
                break;
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(format!("stage lane_secret.key: {e}")),
        }
    }
    let (tmp, mut f) =
        staged.ok_or_else(|| "lane_secret.key staging collision after 64 probes".to_owned())?;
    let still_real_dir = || {
        fs::symlink_metadata(ops_dir)
            .ok()
            .is_some_and(|m| !m.file_type().is_symlink() && m.file_type().is_dir())
    };
    let fail_tmp = |f_opt: Option<fs::File>, msg: String| {
        drop(f_opt);
        if still_real_dir() {
            let _ = fs::remove_file(&tmp);
        }
        Err(msg)
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Err(e) = f.set_permissions(fs::Permissions::from_mode(0o600)) {
            return fail_tmp(Some(f), format!("chmod lane_secret.key: {e}"));
        }
    }
    if let Err(e) = f.write_all(&secret).and_then(|()| f.sync_all()) {
        return fail_tmp(Some(f), format!("write lane_secret.key: {e}"));
    }
    drop(f);
    if !still_real_dir() {
        return Err(format!(
            "refusing symlink or replaced ops dir {}",
            ops_dir.display()
        ));
    }
    let link_res = fs::hard_link(&tmp, &key_path);
    if still_real_dir() {
        let _ = fs::remove_file(&tmp);
    }
    match link_res {
        Ok(()) => {
            os_fs
                .flush_dir(ops_dir, FlushMode::for_current_target())
                .map_err(|e| format!("flush ops dir for lane_secret.key: {e}"))?;
            Ok(secret)
        }
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => read_valid(&mut os_fs)?
            .ok_or_else(|| "ops/lane_secret.key vanished during concurrent open".to_owned()),
        Err(e) => Err(format!("publish lane_secret.key: {e}")),
    }
}

/// Atomically persist a private (`0o600`) file inside `dir` via unique staging file, `sync_all`,
/// `rename`, and parent-directory durability flush (`BD-954`).
pub fn write_atomic_private(dir: &Path, filename: &str, content: &[u8]) -> Result<(), String> {
    let mut cc = Path::new(filename).components();
    if !matches!((cc.next(), cc.next()), (Some(Component::Normal(_)), None)) {
        return Err(format!("invalid private filename '{filename}'"));
    }
    fs::create_dir_all(dir).map_err(|e| format!("create dir {}: {e}", dir.display()))?;
    static NONCE: AtomicU64 = AtomicU64::new(1);
    let seq = NONCE.fetch_add(1, Ordering::Relaxed);
    let tag = &hash(content).to_hex()[..12];
    let staging = dir.join(format!(".{filename}.staging.{}.{seq}.{tag}.tmp", std::process::id()));
    let mut opts = fs::OpenOptions::new();
    opts.create_new(true).write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut f = opts
        .open(&staging)
        .map_err(|e| format!("open {filename} staging: {e}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        f.set_permissions(fs::Permissions::from_mode(0o600))
            .map_err(|e| format!("chmod {filename} staging: {e}"))?;
    }
    f.write_all(content)
        .and_then(|()| f.sync_all())
        .map_err(|e| format!("write {filename} staging: {e}"))?;
    drop(f);
    fs::rename(&staging, dir.join(filename)).map_err(|e| format!("rename {filename}: {e}"))?;
    OsDurableFs::new()
        .flush_dir(dir, FlushMode::for_current_target())
        .map_err(|e| format!("sync dir after {filename} rename: {e}"))
}
