//! Private storage with a single process lease and immutable records.
//! Publication is an exclusive link, then a directory sync. A failed
//! acknowledgement invalidates the in-memory engine until reopen.
use super::*;
use fpline_core::hash::hash;
use fpline_runtime::storage::HeldLock;
use std::fs::{File, OpenOptions};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};

fn name(sequence: u64) -> String {
    format!("{sequence:020}.seal")
}

// The name binds a completed but unpublished page to its intended length
// and digest. A short write can never be mistaken for a complete draw.
fn stage(seq: u64, len: usize, pin: Digest, attempt: u32) -> String {
    format!(".stage-{seq:020}-{len}-{pin}-{attempt}")
}

fn staged_page(root: &Path, entry: &str, uid: u32) -> Result<Option<u64>> {
    let mut parts = entry
        .strip_prefix(".stage-")
        .ok_or(Error::Replay)?
        .split('-');
    let seq = parts
        .next()
        .and_then(|s| s.parse().ok())
        .ok_or(Error::Replay)?;
    let len = parts
        .next()
        .and_then(|s| s.parse().ok())
        .ok_or(Error::Replay)?;
    let pin = parts
        .next()
        .and_then(|s| Digest::parse_hex(s).ok())
        .ok_or(Error::Replay)?;
    let attempt = parts
        .next()
        .and_then(|s| s.parse().ok())
        .ok_or(Error::Replay)?;
    if len == 0 || len > MAX_BYTES || stage(seq, len, pin, attempt) != entry {
        return Err(Error::Replay);
    }
    let data = private_file(&root.join(entry), uid, len)?;
    if data.len() < len {
        return Ok(None);
    }
    if hash(&data) != pin {
        return Err(Error::Replay);
    }
    Ok(Some(seq))
}

pub(super) fn owner_dir(path: &Path, uid: u32, private: bool) -> Result<()> {
    let meta = fs::symlink_metadata(path).map_err(io_error)?;
    if !path.is_absolute()
        || path.canonicalize().map_err(io_error)? != path
        || !meta.is_dir()
        || meta.uid() != uid
        || meta.mode() & 0o777 != if private { 0o700 } else { 0o750 }
    {
        return Err(Error::Storage);
    }
    Ok(())
}

pub(super) fn private_file(path: &Path, uid: u32, limit: usize) -> Result<Vec<u8>> {
    let before = fs::symlink_metadata(path).map_err(io_error)?;
    if !before.is_file()
        || before.uid() != uid
        || before.mode() & 0o077 != 0
        || before.len() > limit as u64
    {
        return Err(Error::Storage);
    }
    let file = File::open(path).map_err(io_error)?;
    let after = file.metadata().map_err(io_error)?;
    if (before.dev(), before.ino(), before.uid(), before.mode())
        != (after.dev(), after.ino(), after.uid(), after.mode())
    {
        return Err(Error::Storage);
    }
    let mut bytes = Vec::new();
    file.take(limit as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(io_error)?;
    if bytes.len() > limit || bytes.len() as u64 != before.len() {
        return Err(Error::Storage);
    }
    Ok(bytes)
}

pub struct PrivateJournal {
    root: PathBuf,
    owner: u32,
    count: u64,
    _lease: HeldLock,
}
impl PrivateJournal {
    pub fn open(root: &Path) -> Result<Self> {
        let uid = unix_peer::current_process_uid().map_err(io_error)?;
        owner_dir(root, uid, true)?;
        let path = root.join(".writer");
        match fs::symlink_metadata(&path) {
            Ok(m) if m.is_file() && m.nlink() == 1 && m.uid() == uid && m.mode() & 0o077 == 0 => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            _ => return Err(Error::Storage),
        }
        let lease = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .mode(0o600)
            .open(&path)
            .map_err(io_error)?;
        let lease = HeldLock::exclusive(lease).map_err(|_| Error::Busy)?;
        let mut count = 0u64;
        let mut end = 0u64;
        let mut pending = BTreeMap::new();
        for file in fs::read_dir(root).map_err(io_error)? {
            let file = file.map_err(io_error)?;
            let entry = file.file_name().into_string().map_err(|_| Error::Storage)?;
            if entry == ".writer" {
                continue;
            }
            if entry.starts_with(".stage-") {
                if let Some(id) = staged_page(root, &entry, uid)?
                    && pending.insert(id, entry).is_some()
                {
                    return Err(Error::Replay);
                }
                continue;
            }
            let id = entry
                .strip_suffix(".seal")
                .and_then(|n| n.parse::<u64>().ok())
                .filter(|&n| name(n) == entry)
                .ok_or(Error::Replay)?;
            count = count.checked_add(1).ok_or(Error::Replay)?;
            end = end.max(id.checked_add(1).ok_or(Error::Replay)?);
        }
        if end != count || (0..count).any(|id| !pending.contains_key(&id)) {
            return Err(Error::Replay);
        }
        // Preserve the same page and nonce if the process died after the
        // write but before the directory link. Two contenders, a missing
        // published predecessor or a replacement inode are indeterminate.
        for (id, entry) in pending {
            let src = root.join(entry);
            let dst = root.join(name(id));
            if id > count {
                return Err(Error::Replay);
            }
            if id == count {
                File::open(&src)
                    .and_then(|f| f.sync_all())
                    .map_err(io_error)?;
                fs::hard_link(&src, &dst).map_err(io_error)?;
                count = count.checked_add(1).ok_or(Error::Replay)?;
            }
            let a = fs::symlink_metadata(&src).map_err(io_error)?;
            let b = fs::symlink_metadata(&dst).map_err(io_error)?;
            if (a.dev(), a.ino()) != (b.dev(), b.ino()) || a.nlink() != 2 {
                return Err(Error::Replay);
            }
        }
        // A writer may have lost its ACK after linking the page.
        File::open(root)
            .and_then(|d| d.sync_all())
            .map_err(io_error)?;
        Ok(Self {
            root: root.into(),
            count,
            owner: uid,
            _lease: lease,
        })
    }
}

impl Journal for PrivateJournal {
    fn len(&self) -> Result<u64> {
        Ok(self.count)
    }
    fn read(&self, seq: u64) -> Result<Vec<u8>> {
        if seq >= self.count {
            return Err(Error::Storage);
        }
        private_file(&self.root.join(name(seq)), self.owner, MAX_BYTES)
    }
    fn append(&mut self, seq: u64, bytes: &[u8]) -> Result<()> {
        if self.count != seq || bytes.is_empty() || bytes.len() > MAX_BYTES {
            return Err(Error::Storage);
        }
        // Preserve incomplete writes. Reopen recovers any complete
        // unpublished page before the engine can draw more entropy.
        let mut attempt = 0u32;
        let digest = hash(bytes);
        let (path, mut file) = loop {
            let path = self.root.join(stage(seq, bytes.len(), digest, attempt));
            match OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o400)
                .open(&path)
            {
                Ok(file) => break (path, file),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                    attempt = attempt.checked_add(1).ok_or(Error::Storage)?;
                }
                Err(_) => return Err(Error::Storage),
            }
        };
        file.write_all(bytes)
            .and_then(|()| file.sync_all())
            .map_err(io_error)?;
        if private_file(&path, self.owner, MAX_BYTES)? != bytes {
            return Err(Error::Storage);
        }
        fs::hard_link(path, self.root.join(name(seq))).map_err(io_error)?;
        File::open(&self.root)
            .and_then(|d| d.sync_all())
            .map_err(io_error)?;
        self.count = self.count.checked_add(1).ok_or(Error::Storage)?;
        Ok(())
    }
}

/// The one paired window is persisted *before* deriving any PRF output.
/// Its authentication tag binds the exact frozen attempt, charged debit,
/// request and entropy. The main log also records the consumed bytes.
/// No file is read from this directory until admission succeeds.
pub struct DurableEntropy {
    source: OsEntropy,
    directory: PathBuf,
    key: [u8; 32],
}

impl DurableEntropy {
    pub fn open(directory: &Path, signing: &[u8; 32]) -> Result<Self> {
        Ok(Self {
            source: OsEntropy::open()?,
            directory: directory.into(),
            key: fpline_core::hash::derive_key("fpline.gym.pending_window.v1", signing),
        })
    }
}

impl Entropy for DurableEntropy {
    fn next(&mut self) -> Result<[u8; 32]> {
        self.source.next()
    }
    fn window(&mut self, request: Digest, count: usize) -> Result<Vec<[u8; 32]>> {
        use fpline_core::hash::keyed_hash;
        if !(8..=773).contains(&count) {
            return Err(Error::Invalid);
        }
        let mut store = PrivateJournal::open(&self.directory)?;
        match store.len()? {
            0 => {
                let mut page = Vec::with_capacity(64 + count * 32);
                page.extend_from_slice(request.as_bytes());
                for _ in 0..count {
                    page.extend_from_slice(&self.source.next()?);
                }
                let tag = keyed_hash(&self.key, &page);
                page.extend_from_slice(tag.as_bytes());
                store.append(0, &page)?;
            }
            1 => {}
            _ => return Err(Error::Replay),
        }
        let page = store.read(0)?;
        if page.len() != 64 + count * 32 {
            return Err(Error::Replay);
        }
        let (data, tag) = page.split_at(32 + count * 32);
        if !keyed_hash(&self.key, data).matches_tag(tag.try_into().map_err(|_| Error::Replay)?) {
            return Err(Error::Replay);
        }
        if !data.starts_with(request.as_bytes()) {
            return Err(Error::Freeze);
        }
        data[32..]
            .chunks_exact(32)
            .map(|chunk| chunk.try_into().map_err(|_| Error::Replay))
            .collect()
    }
}
