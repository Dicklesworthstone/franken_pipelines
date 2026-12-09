//! Canonical authority traces, byte-stable serialization, and replay diffing (`BD-029`).
//!
//! Wall-clock metrics (`elapsed_ms`) and independent non-authority no-op tasks are
//! strictly excluded from [`LabTrace`] and its canonical BLAKE3 [`LabTrace::trace_digest`].

use crate::faults::ProtocolBoundary;
use fpline_core::Digest;
use fpline_core::hash::Hasher;

/// Format header magic for canonical serialized lab traces (`serialize -> parse -> serialize` exact).
pub const TRACE_FORMAT_HEADER: &str = "FPLINE-LAB-TRACE/1";

/// One deterministic authority event recorded under virtual time (`vt_ns`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AuthorityEvent {
    pub seq: u64,
    pub vt_ns: u64,
    pub boundary: Option<ProtocolBoundary>,
    pub kind: String,
    pub subject: String,
    pub detail: String,
    pub refusal_code: Option<u16>,
    pub refusal_exit: Option<u8>,
}

/// Ordered sequence of deterministic authority events for one case.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LabTrace {
    pub seed: u64,
    pub protocol_id: String,
    pub schedule_id: String,
    pub fault_recipe_id: String,
    /// Full case-identity digest (binds input/state/code/stack_lock/profile/chaos, W14-LAB-06).
    pub identity_digest: Digest,
    pub events: Vec<AuthorityEvent>,
}

/// First divergent virtual-time step between an expected and observed replay trace.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TraceDivergence {
    pub first_divergent_index: usize,
    pub vt_ns: u64,
    pub reason: String,
    pub expected_event: Option<AuthorityEvent>,
    pub observed_event: Option<AuthorityEvent>,
}

/// Replay mismatch preserving BOTH traces for reviewer inspection (`BD-029`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReplayMismatchError {
    pub expected_digest: Digest,
    pub observed_digest: Digest,
    pub divergence: TraceDivergence,
    pub expected_trace: LabTrace,
    pub observed_trace: LabTrace,
}

impl std::fmt::Display for ReplayMismatchError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "trace_digest mismatch at index {} (vt_ns={}): expected {}, observed {} ({})",
            self.divergence.first_divergent_index,
            self.divergence.vt_ns,
            self.expected_digest.to_hex(),
            self.observed_digest.to_hex(),
            self.divergence.reason,
        )
    }
}

/// Error decoding canonical trace bytes.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TraceDecodeError {
    pub detail: String,
}

impl std::fmt::Display for TraceDecodeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.detail)
    }
}

fn escape_field(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '|' => out.push_str("\\p"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\0' => out.push_str("\\0"),
            other => out.push(other),
        }
    }
    out
}

fn unescape_field(raw: &str) -> Result<String, TraceDecodeError> {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() {
                Some('\\') => out.push('\\'),
                Some('p') => out.push('|'),
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some('0') => out.push('\0'),
                _ => {
                    return Err(TraceDecodeError {
                        detail: "invalid escape sequence in canonical trace".to_owned(),
                    });
                }
            }
        } else {
            out.push(ch);
        }
    }
    Ok(out)
}

fn hash_str(h: &mut Hasher, s: &str) {
    let b = s.as_bytes();
    h.update(&(b.len() as u64).to_le_bytes());
    h.update(b);
}

impl LabTrace {
    /// Start an empty authority trace bound to a case identity.
    #[must_use]
    pub fn new(
        seed: u64,
        protocol_id: impl Into<String>,
        schedule_id: impl Into<String>,
        fault_recipe_id: impl Into<String>,
    ) -> Self {
        Self {
            seed,
            protocol_id: protocol_id.into(),
            schedule_id: schedule_id.into(),
            fault_recipe_id: fault_recipe_id.into(),
            identity_digest: Digest::from_bytes([0u8; 32]),
            events: Vec::new(),
        }
    }

    /// Bind full [`crate::profile::CaseIdentity::identity_digest`] into this trace and its digest.
    #[must_use]
    pub const fn with_identity_digest(mut self, identity_digest: Digest) -> Self {
        self.identity_digest = identity_digest;
        self
    }

    /// Append a deterministic authority event, assigning monotone 1-based sequence numbers.
    pub fn push(
        &mut self,
        vt_ns: u64,
        boundary: Option<ProtocolBoundary>,
        kind: impl Into<String>,
        subject: impl Into<String>,
        detail: impl Into<String>,
        refusal: Option<(u16, u8)>,
    ) {
        let seq = (self.events.len() as u64) + 1;
        self.events.push(AuthorityEvent {
            seq,
            vt_ns,
            boundary,
            kind: kind.into(),
            subject: subject.into(),
            detail: detail.into(),
            refusal_code: refusal.map(|(c, _)| c),
            refusal_exit: refusal.map(|(_, e)| e),
        });
    }

    /// True if every consecutive event satisfies `prev.vt_ns <= next.vt_ns`.
    #[must_use]
    pub fn is_vt_monotone(&self) -> bool {
        self.events.windows(2).all(|w| w[0].vt_ns <= w[1].vt_ns)
    }

    /// Final virtual timestamp observed (`0` if empty).
    #[must_use]
    pub fn final_vt_ns(&self) -> u64 {
        self.events.last().map_or(0, |e| e.vt_ns)
    }

    /// Canonical length-prefixed BLAKE3 digest over the authority trace (excludes wall-clock metrics).
    #[must_use]
    pub fn trace_digest(&self) -> Digest {
        let mut h = Hasher::new();
        h.update(b"fpline.lab.trace.v1\0");
        h.update(&self.seed.to_le_bytes());
        hash_str(&mut h, &self.protocol_id);
        hash_str(&mut h, &self.schedule_id);
        hash_str(&mut h, &self.fault_recipe_id);
        h.update(self.identity_digest.as_bytes());
        h.update(&(self.events.len() as u64).to_le_bytes());
        for ev in &self.events {
            h.update(&ev.seq.to_le_bytes());
            h.update(&ev.vt_ns.to_le_bytes());
            hash_str(&mut h, ev.boundary.map_or("-", ProtocolBoundary::as_str));
            hash_str(&mut h, &ev.kind);
            hash_str(&mut h, &ev.subject);
            hash_str(&mut h, &ev.detail);
            match (ev.refusal_code, ev.refusal_exit) {
                (None, None) => {
                    h.update(&[0]);
                }
                (Some(c), Some(e)) => {
                    h.update(&[1]);
                    h.update(&c.to_le_bytes());
                    h.update(&[e]);
                }
                (Some(c), None) => {
                    h.update(&[2]);
                    h.update(&c.to_le_bytes());
                }
                (None, Some(e)) => {
                    h.update(&[3]);
                    h.update(&[e]);
                }
            }
        }
        h.finalize()
    }

    /// Serialize to canonical LF-terminated UTF-8 bytes (`parse -> serialize` is byte-identical).
    #[must_use]
    pub fn to_canonical_bytes(&self) -> Vec<u8> {
        use std::fmt::Write as _;
        let mut out = String::new();
        let _ = writeln!(
            &mut out,
            "{}|{}|{}|{}|{}|{}|{}",
            TRACE_FORMAT_HEADER,
            self.seed,
            escape_field(&self.protocol_id),
            escape_field(&self.schedule_id),
            escape_field(&self.fault_recipe_id),
            self.identity_digest.to_hex(),
            self.events.len(),
        );
        for ev in &self.events {
            let rc = ev
                .refusal_code
                .map_or_else(|| "-".to_owned(), |c| c.to_string());
            let re = ev
                .refusal_exit
                .map_or_else(|| "-".to_owned(), |e| e.to_string());
            let _ = writeln!(
                &mut out,
                "{}|{}|{}|{}|{}|{}|{}|{}",
                ev.seq,
                ev.vt_ns,
                ev.boundary.map_or("-", ProtocolBoundary::as_str),
                escape_field(&ev.kind),
                escape_field(&ev.subject),
                escape_field(&ev.detail),
                rc,
                re,
            );
        }
        out.into_bytes()
    }

    /// Parse canonical trace bytes produced by [`Self::to_canonical_bytes`].
    pub fn from_canonical_bytes(bytes: &[u8]) -> Result<Self, TraceDecodeError> {
        let err = |msg: &str| TraceDecodeError {
            detail: msg.to_owned(),
        };
        let text = std::str::from_utf8(bytes).map_err(|_| err("trace is not valid UTF-8"))?;
        let body = text
            .strip_suffix('\n')
            .ok_or_else(|| err("trace missing trailing LF"))?;
        let mut lines = body.split('\n');
        let hdr = lines.next().ok_or_else(|| err("empty trace"))?;
        let hp: Vec<&str> = hdr.split('|').collect();
        if hp.len() != 7 || hp[0] != TRACE_FORMAT_HEADER {
            return Err(err("invalid trace header"));
        }
        let seed: u64 = hp[1].parse().map_err(|_| err("invalid header seed"))?;
        let protocol_id = unescape_field(hp[2])?;
        let schedule_id = unescape_field(hp[3])?;
        let fault_recipe_id = unescape_field(hp[4])?;
        let identity_digest = Digest::parse_hex(hp[5]).map_err(|_| err("invalid identity digest"))?;
        let declared_len: usize = hp[6].parse().map_err(|_| err("invalid header count"))?;
        if declared_len > body.len() {
            return Err(err("declared trace event count exceeds input size"));
        }
        let mut events = Vec::with_capacity(declared_len.min(body.len() / 16));
        for line in lines {
            let p: Vec<&str> = line.split('|').collect();
            if p.len() != 8 {
                return Err(err("invalid trace event column count"));
            }
            let seq: u64 = p[0].parse().map_err(|_| err("invalid event seq"))?;
            let vt_ns: u64 = p[1].parse().map_err(|_| err("invalid event vt_ns"))?;
            let boundary = if p[2] == "-" {
                None
            } else {
                Some(ProtocolBoundary::parse(p[2]).ok_or_else(|| err("invalid boundary"))?)
            };
            let kind = unescape_field(p[3])?;
            let subject = unescape_field(p[4])?;
            let detail = unescape_field(p[5])?;
            let refusal_code = if p[6] == "-" {
                None
            } else {
                Some(p[6].parse().map_err(|_| err("invalid refusal_code"))?)
            };
            let refusal_exit = if p[7] == "-" {
                None
            } else {
                Some(p[7].parse().map_err(|_| err("invalid refusal_exit"))?)
            };
            if refusal_code.is_some() != refusal_exit.is_some() {
                return Err(err("refusal code and exit must both be set or both '-'"));
            }
            events.push(AuthorityEvent {
                seq,
                vt_ns,
                boundary,
                kind,
                subject,
                detail,
                refusal_code,
                refusal_exit,
            });
        }
        if events.len() != declared_len {
            return Err(err("trace event count does not match header"));
        }
        let trace = Self {
            seed,
            protocol_id,
            schedule_id,
            fault_recipe_id,
            identity_digest,
            events,
        };
        if trace.to_canonical_bytes() != bytes {
            return Err(err("trace bytes are non-canonical"));
        }
        Ok(trace)
    }

    /// Find the first divergent step compared with `other`, if any.
    #[must_use]
    pub fn first_divergence(&self, other: &Self) -> Option<TraceDivergence> {
        if self.seed != other.seed
            || self.protocol_id != other.protocol_id
            || self.schedule_id != other.schedule_id
            || self.fault_recipe_id != other.fault_recipe_id
            || self.identity_digest != other.identity_digest
        {
            return Some(TraceDivergence {
                first_divergent_index: 0,
                vt_ns: 0,
                reason: "trace header metadata differs".to_owned(),
                expected_event: self.events.first().cloned(),
                observed_event: other.events.first().cloned(),
            });
        }
        let shared = self.events.len().min(other.events.len());
        for i in 0..shared {
            if self.events[i] != other.events[i] {
                return Some(TraceDivergence {
                    first_divergent_index: i,
                    vt_ns: self.events[i].vt_ns.min(other.events[i].vt_ns),
                    reason: format!("event {} differs", i + 1),
                    expected_event: Some(self.events[i].clone()),
                    observed_event: Some(other.events[i].clone()),
                });
            }
        }
        if self.events.len() != other.events.len() {
            let vt_ns = self
                .events
                .get(shared)
                .or_else(|| other.events.get(shared))
                .map_or(0, |e| e.vt_ns);
            return Some(TraceDivergence {
                first_divergent_index: shared,
                vt_ns,
                reason: format!(
                    "trace length differs: expected {}, observed {}",
                    self.events.len(),
                    other.events.len()
                ),
                expected_event: self.events.get(shared).cloned(),
                observed_event: other.events.get(shared).cloned(),
            });
        }
        None
    }
}

/// Compare two traces for exact replay reproducibility, preserving BOTH traces on mismatch.
pub fn verify_replay(expected: &LabTrace, observed: &LabTrace) -> Result<Digest, Box<ReplayMismatchError>> {
    let expected_digest = expected.trace_digest();
    let observed_digest = observed.trace_digest();
    if expected_digest == observed_digest && expected == observed {
        return Ok(expected_digest);
    }
    let divergence = expected.first_divergence(observed).unwrap_or(TraceDivergence {
        first_divergent_index: 0,
        vt_ns: 0,
        reason: "canonical trace digest differs".to_owned(),
        expected_event: None,
        observed_event: None,
    });
    Err(Box::new(ReplayMismatchError {
        expected_digest,
        observed_digest,
        divergence,
        expected_trace: expected.clone(),
        observed_trace: observed.clone(),
    }))
}
