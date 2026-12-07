//! Bounded stream ingestion through the existing durable chunk/root protocol.
//!
//! Before EOF the final root is unknown. Each received chunk therefore owns a
//! normal live OB-SEAL until the final whole-object obligation durably protects
//! every chunk. No chunk-sized root is published during this handoff.
use super::*;
use std::io::{self, Read};

/// Explicit finite input limits. `expected_bytes` additionally requires exact
/// EOF at that length; a one-byte probe detects an oversized stream rather than
/// publishing a truncated prefix. The optional SHA-256 pin covers exact received
/// bytes. Omitting it still records and re-verifies the computed complete SHA.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StreamWriteOptions {
    /// Hard input ceiling, additionally bounded by the existing manifest format.
    pub max_bytes: u64,
    /// Optional exact length; must not exceed `max_bytes`.
    pub expected_bytes: Option<u64>,
    /// Optional independently supplied digest of the complete raw input.
    pub expected_sha256: Option<[u8; 32]>,
}

/// Input failures may resolve this call's staged obligations. Storage failures
/// must retain recoverable uncertainty; they are never hidden by a cleanup try.
enum StreamFailure { Input(CasError), Storage(CasError) }

impl CasStore {
    /// Store a bounded stream using standard FMT-CAS-1 identities and OS durable
    /// publication. Does not require Seek or retain the complete input payload.
    /// The writer holds one chunk; the shared publisher briefly holds a second
    /// verification chunk. Manifest and journal metadata are separately bounded.
    pub fn put_reader<R: Read + ?Sized>(
        &mut self, reader: &mut R, options: StreamWriteOptions,
    ) -> Result<(CasManifest, String), CasError> {
        self.put_reader_with_fs(&mut OsDurableFs::new(), reader, options, None)
    }

    pub fn put_raw_reader<R: Read + ?Sized>(
        &mut self, reader: &mut R, options: StreamWriteOptions, provenance: RawProvenance,
    ) -> Result<RawObjectReceipt, CasError> {
        let (manifest, obligation_id) = self.put_reader_with_fs(
            &mut OsDurableFs::new(), reader, options, Some(provenance),
        )?;
        Ok(RawObjectReceipt {
            root: manifest.root, raw_sha256: manifest.raw_sha256,
            total_bytes: manifest.total_bytes, chunk_count: manifest.chunks.len(), obligation_id,
            provenance: manifest.provenance.ok_or(CasError::Codec(CodecError::InvalidField("provenance")))?,
        })
    }

    /// Complete bounded staging, then use the unchanged root-last verifier and
    /// durable publisher. A persistence error may leave live obligations or a
    /// complete root whose journal acknowledgement is uncertain; recover using
    /// the same journal/commit/abort APIs as byte-slice ingestion.
    pub fn put_reader_with_fs<F: DurableFs, R: Read + ?Sized>(
        &mut self, fs: &mut F, reader: &mut R, options: StreamWriteOptions,
        provenance: Option<RawProvenance>,
    ) -> Result<(CasManifest, String), CasError> {
        let (manifest, obligation_id) = self.stage_reader_with_fs(fs, reader, options, provenance)?;
        self.commit_root_with_fs(fs, &manifest, &obligation_id)?;
        Ok((manifest, obligation_id))
    }

    /// Stage an input stream without publishing any root. Successful staging
    /// returns one live whole-object obligation, ready for commit or abort.
    /// Each temporary chunk obligation is resolved only after this whole-object
    /// obligation is durable, so interruption cannot expose unprotected chunks.
    ///
    /// Read, size and SHA-pin rejection abort only obligations created by this
    /// invocation. No chunk or existing object is deleted or rewritten. If an
    /// abort itself fails, its storage error takes precedence and remaining live
    /// obligations stay recoverable. Transport deadlines belong to the caller;
    /// this API bounds bytes and handles Interrupted reads, not wall-clock I/O.
    pub fn stage_reader_with_fs<F: DurableFs, R: Read + ?Sized>(
        &mut self, fs: &mut F, reader: &mut R, options: StreamWriteOptions,
        provenance: Option<RawProvenance>,
    ) -> Result<(CasManifest, String), CasError> {
        let ceiling = self.validate_stream_options(options, provenance.as_ref())?;
        let mut children = Vec::new();
        let manifest = match self.stage_stream_chunks(fs, reader, options, ceiling, provenance, &mut children) {
            Ok(manifest) => manifest,
            Err(StreamFailure::Storage(error)) => return Err(error),
            Err(StreamFailure::Input(error)) => {
                for obligation_id in children { self.abort_seal_with_fs(fs, &obligation_id)?; }
                return Err(error);
            }
        };
        // All input validations have completed, including exact EOF and SHA.
        // Preflight reserves room for every child plus this final obligation.
        let obligation_id = format!("obseal_{:08}", self.next_obligation_seq);
        self.next_obligation_seq += 1;
        let live = ObSealRecord {
            obligation_id: obligation_id.clone(), root: manifest.root,
            chunks: manifest.chunks.iter().map(|chunk| chunk.digest).collect(), status: ObSealStatus::Live,
        };
        self.write_obligation_with_fs(fs, &live)?;
        self.obligations.insert(obligation_id.clone(), live);
        // Linear handoff: the final record protects all chunks before any child
        // loses its live status. A fault leaves the remaining records intact.
        for child in children { self.abort_seal_with_fs(fs, &child)?; }
        Ok((manifest, obligation_id))
    }

    fn validate_stream_options(
        &self, options: StreamWriteOptions, provenance: Option<&RawProvenance>,
    ) -> Result<u64, CasError> {
        // Fixed FMT-CAS-1 body: root(32), size(8), levels(1), SHA(32),
        // chunk count(4), provenance tag(1). Each ChunkRef consumes 40 bytes.
        let mut fixed = 78_usize;
        if let Some(provenance) = provenance {
            for text in [&provenance.source_key, &provenance.parser_id, &provenance.parser_version,
                &provenance.locator, &provenance.retrieved_at_utc] {
                if text.len() > u32::MAX as usize {
                    return Err(CasError::Codec(CodecError::InvalidField("stream.provenance")));
                }
                fixed = fixed.checked_add(4).and_then(|size| size.checked_add(text.len()))
                    .ok_or(CasError::Codec(CodecError::InvalidField("stream.provenance")))?;
            }
        }
        let max_chunks = MAX_MANIFEST_BYTES.checked_sub(fixed).map(|remaining| remaining / 40)
            .filter(|count| *count > 0)
            .ok_or(CasError::Codec(CodecError::InvalidField("stream.provenance")))?;
        let representable = (max_chunks as u64).checked_mul(self.chunk_size as u64)
            .ok_or(CasError::Codec(CodecError::InvalidField("stream.max_bytes")))?;
        if options.max_bytes > representable {
            return Err(CasError::Codec(CodecError::InvalidField("stream.max_bytes")));
        }
        if let Some(expected) = options.expected_bytes
            && expected > options.max_bytes {
            return Err(CasError::Codec(CodecError::InvalidField("stream.expected_bytes")));
        }
        let ceiling = options.expected_bytes.unwrap_or(options.max_bytes);
        let count = ceiling.div_ceil(self.chunk_size as u64).max(1);
        self.next_obligation_seq.checked_add(count + 1)
            .ok_or(CasError::Codec(CodecError::InvalidField("stream.obligation_sequence")))?;
        Ok(ceiling)
    }

    fn stage_stream_chunks<F: DurableFs, R: Read + ?Sized>(
        &mut self, fs: &mut F, reader: &mut R, options: StreamWriteOptions, ceiling: u64,
        provenance: Option<RawProvenance>, children: &mut Vec<String>,
    ) -> Result<CasManifest, StreamFailure> {
        let buffer_len = ceiling.min(self.chunk_size as u64) as usize;
        let mut buffer = Vec::new();
        buffer.try_reserve_exact(buffer_len).map_err(|error| StreamFailure::Input(CasError::Io {
            detail: format!("cannot allocate bounded CAS input chunk: {error}"),
        }))?;
        buffer.resize(buffer_len, 0);
        let mut used = 0_usize;
        let mut total = 0_u64;
        let mut chunks = Vec::new();
        let mut sha = hash::Sha256Hasher::new();
        loop {
            if total == ceiling {
                let mut extra = [0_u8; 1];
                if read_input(reader, &mut extra)? != 0 {
                    return Err(StreamFailure::Input(match options.expected_bytes {
                        Some(expected) => CasError::StreamLengthMismatch { expected, observed: total + 1 },
                        None => CasError::StreamLimitExceeded { maximum: options.max_bytes, observed_at_least: total + 1 },
                    }));
                }
                break;
            }
            let count = (buffer.len() - used).min((ceiling - total).min(self.chunk_size as u64) as usize);
            let read = read_input(reader, &mut buffer[used..used + count])?;
            if read == 0 { break; }
            sha.update(&buffer[used..used + read]).map_err(|error| StreamFailure::Input(CasError::Io {
                detail: format!("CAS input exceeds SHA-256 message bound: {error}"),
            }))?;
            total += read as u64;
            used += read;
            if used == self.chunk_size {
                self.stage_stream_chunk(fs, &buffer[..used], &mut chunks, children)?;
                used = 0;
            }
        }
        if let Some(expected) = options.expected_bytes
            && total != expected {
            return Err(StreamFailure::Input(CasError::StreamLengthMismatch { expected, observed: total }));
        }
        let raw_sha256 = sha.finalize();
        if let Some(expected) = options.expected_sha256
            && expected != raw_sha256 {
            return Err(StreamFailure::Input(CasError::RawSha256Mismatch {
                expected_hex: bytes_to_hex(&expected), observed_hex: bytes_to_hex(&raw_sha256),
            }));
        }
        if used != 0 || total == 0 {
            self.stage_stream_chunk(fs, &buffer[..used], &mut chunks, children)?;
        }
        // Drop payload before Merkle/manifest work and the complete object
        // verification pass. Only ordered bounded metadata survives this point.
        drop(buffer);
        let (root, levels) = compute_root_from_chunks(&chunks);
        Ok(CasManifest { root, total_bytes: total, levels, raw_sha256, chunks, provenance })
    }

    fn stage_stream_chunk<F: DurableFs>(
        &mut self, fs: &mut F, bytes: &[u8], chunks: &mut Vec<ChunkRef>, children: &mut Vec<String>,
    ) -> Result<(), StreamFailure> {
        // Reserve metadata before the durable write so an allocation failure
        // cannot lose the identity of a successfully created child obligation.
        chunks.try_reserve(1).map_err(|error| StreamFailure::Input(CasError::Io {
            detail: format!("cannot allocate bounded CAS chunk metadata: {error}"),
        }))?;
        children.try_reserve(1).map_err(|error| StreamFailure::Input(CasError::Io {
            detail: format!("cannot allocate bounded CAS staging metadata: {error}"),
        }))?;
        let (child, obligation_id) = self.stage_bytes_with_fs(fs, bytes, None)
            .map_err(StreamFailure::Storage)?;
        children.push(obligation_id);
        let mut chunk = child.chunks[0];
        chunk.index = chunks.len() as u32; // bounded by the 16 MiB manifest preflight
        chunks.push(chunk);
        Ok(())
    }
}

fn read_input<R: Read + ?Sized>(reader: &mut R, out: &mut [u8]) -> Result<usize, StreamFailure> {
    loop {
        match reader.read(out) {
            Ok(count) if count <= out.len() => return Ok(count),
            Ok(_) => return Err(StreamFailure::Input(CasError::Io {
                detail: "CAS input reader reported more bytes than its supplied buffer".into(),
            })),
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(StreamFailure::Input(CasError::Io {
                detail: format!("CAS input read failed: {error}"),
            })),
        }
    }
}
