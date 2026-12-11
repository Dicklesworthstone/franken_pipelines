//! Bounded reads from an already verified FMT-CAS-1 object.

use std::io::{self, Read};

use fpline_core::Digest;
use fpline_runtime::storage::{DurableFs, OsDurableFs};

use crate::cas::{CasError, CasManifest, CasStore};

pub(crate) enum ReaderFs<'a> {
    Os(OsDurableFs),
    Borrowed(&'a dyn DurableFs),
}

impl ReaderFs<'_> {
    fn as_fs(&self) -> &dyn DurableFs {
        match self {
            Self::Os(fs) => fs,
            Self::Borrowed(fs) => *fs,
        }
    }
}

/// Streaming reader for an object that passed complete Merkle, chunk and raw
/// SHA-256 verification before this reader was returned.
///
/// The second pass checks each chunk again before returning any of its bytes.
/// A subsequent storage failure never releases that chunk's unverified bytes,
/// and remains an error on later reads instead of turning into an early EOF.
/// A successful partial read is still only a prefix: consumers must read to EOF
/// and handle errors before acknowledging a complete copy or parsed object.
///
/// The reader borrows the store, preventing concurrent mutation or GC through
/// that store, and holds at most one chunk plus the bounded manifest. It does
/// not buffer a second complete object and does not make a durability claim.
pub struct VerifiedObjectReader<'a> {
    store: &'a CasStore,
    fs: ReaderFs<'a>,
    manifest: CasManifest,
    next_chunk: usize,
    buffer: Vec<u8>,
    offset: usize,
    remaining: u64,
    failure: Option<CasError>,
}

impl<'a> VerifiedObjectReader<'a> {
    pub(crate) fn open(
        store: &'a CasStore,
        fs: ReaderFs<'a>,
        root: Digest,
    ) -> Result<Self, CasError> {
        let manifest = store.verify_object_with_fs(fs.as_fs(), root)?;
        let remaining = manifest.total_bytes;
        Ok(Self {
            store,
            fs,
            manifest,
            next_chunk: 0,
            buffer: Vec::new(),
            offset: 0,
            remaining,
            failure: None,
        })
    }

    /// The immutable manifest whose full payload was verified at open time.
    pub fn manifest(&self) -> &CasManifest {
        &self.manifest
    }

    /// Bytes remaining in the stream, including the buffered suffix.
    pub const fn remaining_bytes(&self) -> u64 {
        self.remaining
    }

    fn refuse(&mut self, error: CasError) -> io::Error {
        self.failure = Some(error.clone());
        io::Error::new(io::ErrorKind::InvalidData, error)
    }
}

impl Read for VerifiedObjectReader<'_> {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if out.is_empty() {
            return Ok(0);
        }
        if let Some(error) = &self.failure {
            return Err(io::Error::new(io::ErrorKind::InvalidData, error.clone()));
        }
        while self.offset == self.buffer.len() {
            let Some(chunk) = self.manifest.chunks.get(self.next_chunk) else {
                return Ok(0);
            };
            // Drop the prior chunk before allocating the next, including on a
            // read failure. A verified empty chunk never causes a premature EOF.
            self.buffer = Vec::new();
            self.offset = 0;
            self.buffer = match self.store.read_verified_chunk(
                self.fs.as_fs(), self.manifest.root, chunk,
            ) {
                Ok(bytes) => bytes,
                Err(error) => return Err(self.refuse(error)),
            };
            self.next_chunk += 1;
        }
        let count = out.len().min(self.buffer.len() - self.offset);
        out[..count].copy_from_slice(&self.buffer[self.offset..self.offset + count]);
        self.offset += count;
        self.remaining -= count as u64;
        Ok(count)
    }
}
