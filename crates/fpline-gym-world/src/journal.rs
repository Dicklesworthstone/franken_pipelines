//! Private scorer journal. Admission records preserve first arrivals on
//! infrastructure failure. Only Publish can advance an episode. Reopening
//! replays the inputs and compares the complete candidate bytes, including
//! the actor results, before accepting any saved state.
use crate::{ActionRef, Bytes, Control, Error, Meter, Result, StepRequest, token};
use fpline_core::{Digest, hash::hash};
use fpline_gym_contract::Tier;
use std::collections::BTreeMap;

const HEADER: &[u8] = b"fpline.gym.journal/1";
const MAX_RECORD: usize = 128 * 1024 * 1024;
pub const MAX_JOURNAL_BYTES: usize = MAX_RECORD + 32;
pub(crate) const MAX_REFS: usize = 4096;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Head {
    pub sequence: u64,
    pub root: Digest,
}

impl Head {
    pub const EMPTY: Self = Self {
        sequence: 0,
        root: Digest::from_bytes([0; 32]),
    };

    pub fn next(self, record: &[u8]) -> Result<Self> {
        let sequence = self.sequence.checked_add(1).ok_or(Error::Checkpoint)?;
        Ok(Self {
            sequence,
            root: hash(record),
        })
    }
}

/// The scorer host supplies single-writer storage. A successful return from
/// compare_append guarantees persistence of all bytes and their new head
/// together. On an ambiguous failure, reopen to reconcile the observed head.
pub trait Journal {
    fn head(&self) -> Result<Head>;
    fn read(&self, sequence: u64) -> Result<Vec<u8>>;
    fn compare_append(&mut self, expected: Head, record: &[u8]) -> Result<()>;
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Command {
    Start {
        registration: Digest,
        engine: Digest,
    },
    Submit {
        principal: String,
        request: StepRequest,
        meter: Meter,
    },
    Control {
        principal: String,
        slot: String,
        change: Control,
    },
    Publish {
        slot: String,
    },
    Cutoff {
        slot: String,
    },
    Close,
}

impl Command {
    fn bind(&self, b: &mut Bytes) {
        match self {
            Self::Start {
                registration,
                engine,
            } => {
                b.tag(1);
                b.digest(*registration);
                b.digest(*engine);
            }
            Self::Submit {
                principal,
                request,
                meter,
            } => {
                b.tag(2);
                b.text(principal);
                request.bind(b);
                b.uint(meter.turn_elapsed);
                b.uint(meter.tokens);
                b.uint(meter.tool_calls);
                b.uint(meter.wall_secs);
            }
            Self::Control {
                principal,
                slot,
                change,
            } => {
                b.tag(3);
                b.text(principal);
                b.text(slot);
                match change {
                    Control::Delegate { tier, parameters } => {
                        b.tag(0);
                        b.text(tier.as_str());
                        b.count(parameters.len());
                        for (k, v) in parameters {
                            b.text(k);
                            b.text(v);
                        }
                    }
                    Control::TakeOver { tier } => {
                        b.tag(1);
                        b.text(tier.as_str());
                    }
                }
            }
            Self::Publish { slot } => {
                b.tag(4);
                b.text(slot);
            }
            Self::Close => b.tag(5),
            Self::Cutoff { slot } => {
                b.tag(6);
                b.text(slot);
            }
        }
    }

    pub(crate) fn encode(&self, parent: Head, evidence: &[u8]) -> Result<Vec<u8>> {
        let mut b = Bytes::default();
        b.0.extend(HEADER);
        b.uint(parent.sequence);
        b.digest(parent.root);
        self.bind(&mut b);
        b.blob(evidence);
        if b.0.len() > MAX_RECORD {
            return Err(Error::Storage);
        }
        let seal = b.root();
        b.digest(seal);
        Ok(b.0)
    }

    pub(crate) fn decode(parent: Head, bytes: &[u8]) -> Result<Self> {
        Self::parts(parent, bytes).map(|(command, _)| command)
    }

    pub(crate) fn parts(parent: Head, bytes: &[u8]) -> Result<(Self, &[u8])> {
        let n = bytes
            .len()
            .checked_sub(32)
            .filter(|&n| n <= MAX_RECORD)
            .ok_or(Error::Checkpoint)?;
        let (body, footer) = bytes.split_at(n);
        let mut r = Read(body);
        if r.take(HEADER.len())? != HEADER
            || r.uint()? != parent.sequence
            || r.digest()? != parent.root
            || hash(body).as_bytes().as_slice() != footer
        {
            return Err(Error::Checkpoint);
        }
        let cmd = match r.tag()? {
            1 => Self::Start {
                registration: r.digest()?,
                engine: r.digest()?,
            },
            2 => {
                let principal = r.name()?;
                let key = r.text(1024)?;
                let slot = r.name()?;
                let view = r.digest()?;
                let mut refs = Vec::new();
                for _ in 0..r.bounded(MAX_REFS)? {
                    refs.push(ActionRef {
                        id: r.name()?,
                        digest: r.digest()?,
                    });
                }
                Self::Submit {
                    principal,
                    request: StepRequest {
                        key,
                        slot,
                        view,
                        refs,
                    },
                    meter: Meter {
                        turn_elapsed: r.uint()?,
                        tokens: r.uint()?,
                        tool_calls: r.uint()?,
                        wall_secs: r.uint()?,
                    },
                }
            }
            3 => {
                let principal = r.name()?;
                let slot = r.name()?;
                let variant = r.tag()?;
                let tier = Tier::parse(&r.name()?).map_err(|_| Error::Checkpoint)?;
                let change = match variant {
                    0 => {
                        let mut parameters = BTreeMap::new();
                        for _ in 0..r.bounded(MAX_REFS)? {
                            if parameters.insert(r.name()?, r.name()?).is_some() {
                                return Err(Error::Checkpoint);
                            }
                        }
                        Control::Delegate { tier, parameters }
                    }
                    1 => Control::TakeOver { tier },
                    _ => return Err(Error::Checkpoint),
                };
                Self::Control {
                    principal,
                    slot,
                    change,
                }
            }
            4 => Self::Publish { slot: r.name()? },
            5 => Self::Close,
            6 => Self::Cutoff { slot: r.name()? },
            _ => return Err(Error::Checkpoint),
        };
        let len = r.bounded(MAX_RECORD)?;
        let evidence = r.take(len)?;
        if !r.0.is_empty() {
            return Err(Error::Checkpoint);
        }
        Ok((cmd, evidence))
    }
}

pub(crate) struct Read<'a>(pub(crate) &'a [u8]);
impl<'a> Read<'a> {
    pub(crate) fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        let (prefix, rest) = self.0.split_at_checked(n).ok_or(Error::Checkpoint)?;
        self.0 = rest;
        Ok(prefix)
    }
    fn tag(&mut self) -> Result<u8> {
        self.take(1)?.first().copied().ok_or(Error::Checkpoint)
    }
    pub(crate) fn uint(&mut self) -> Result<u64> {
        Ok(u64::from_le_bytes(
            self.take(8)?.try_into().map_err(|_| Error::Checkpoint)?,
        ))
    }
    pub(crate) fn digest(&mut self) -> Result<Digest> {
        Ok(Digest::from_bytes(
            self.take(32)?.try_into().map_err(|_| Error::Checkpoint)?,
        ))
    }
    fn bounded(&mut self, max: usize) -> Result<usize> {
        usize::try_from(self.uint()?)
            .ok()
            .filter(|&n| n <= max)
            .ok_or(Error::Checkpoint)
    }
    fn text(&mut self, max: usize) -> Result<String> {
        let n = self.bounded(max)?;
        std::str::from_utf8(self.take(n)?)
            .map(str::to_owned)
            .map_err(|_| Error::Checkpoint)
    }
    pub(crate) fn name(&mut self) -> Result<String> {
        let name = self.text(256)?;
        if !token(&name) {
            return Err(Error::Checkpoint);
        }
        Ok(name)
    }
}
