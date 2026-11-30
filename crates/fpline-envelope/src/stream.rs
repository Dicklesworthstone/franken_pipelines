use crate::{Envelope, EnvelopeError, Mode, json};

pub const MAX_STREAM_BYTES: usize = 32 * json::MAX_BYTES;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Completion {
    Exited(i32),
    Signalled(i32),
    TransportLost,
    WriteUnacknowledged,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InvocationKind { ReadOrCompute, KeyedWrite }
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Recovery {
    RetryReadOrCompute,
    /// Replay exactly the original key AND body, or use an authorized status read.
    ReconcileSameKeyAndBody,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum InvocationOutcome {
    Terminal(Box<Envelope>),
    Unknown {
        completion: Completion,
        recovery: Recovery,
        protocol_error: Option<EnvelopeError>,
    },
}

/// Incremental framing retains one terminal and no progress payloads. A rejected
/// frame poisons the stream: later input cannot turn it into a valid outcome.
#[derive(Default)]
pub struct TerminalStream {
    terminal: Option<Envelope>,
    context: Option<(String, Mode)>,
    anchor: Option<String>,
    error: Option<EnvelopeError>,
}
impl TerminalStream {
    /// Validate a standalone stream without an originating request.
    pub fn new() -> Self { Self::default() }
    /// Bind a response to the request that actually produced it. An absent
    /// anchor may resolve on the first anchored frame; once resolved it cannot
    /// change or disappear. A pinned request requires its anchor immediately.
    pub fn for_request(verb: impl Into<String>, mode: Mode, anchor: Option<String>)
        -> Result<Self, EnvelopeError>
    {
        let verb=verb.into();
        crate::action::verb_name(&verb)?;
        if let Some(anchor)=&anchor{crate::anchored(anchor)?;}
        Ok(Self{context:Some((verb,mode)),anchor,..Self::default()})
    }
    pub fn push_line(&mut self, bytes: &[u8]) -> Result<(), EnvelopeError> {
        if let Some(error)=&self.error{return Err(error.clone());}
        let result=Envelope::decode_line(bytes).and_then(|envelope|self.accept(envelope));
        if let Err(error)=&result{self.error=Some(error.clone());}
        result
    }
    fn accept(&mut self, envelope: Envelope) -> Result<(), EnvelopeError> {
        if self.terminal.is_some(){return Err(EnvelopeError::FrameAfterTerminal);}
        if let Some((verb,mode))=&self.context {
            if verb!=envelope.verb() || *mode!=envelope.mode() {
                return Err(EnvelopeError::StreamContextChanged);
            }
        } else {self.context=Some((envelope.verb().into(),envelope.mode()));}
        if let Some(anchor)=&self.anchor {
            if envelope.anchor()!=Some(anchor.as_str()) {
                return Err(EnvelopeError::StreamContextChanged);
            }
        } else {self.anchor=envelope.anchor().map(str::to_owned);}
        if envelope.event().is_terminal(){self.terminal=Some(envelope);}
        Ok(())
    }
    /// Strict evidence framing: zero or multiple terminal lines are errors.
    pub fn finish_valid(self) -> Result<Envelope, EnvelopeError> {
        if let Some(error)=self.error{return Err(error);}
        self.terminal.ok_or(EnvelopeError::MissingTerminal)
    }
    /// Client outcome classification never turns exit 0 into success without a
    /// terminal, nor turns any abnormal end into evidence that a write was absent.
    pub fn finish(self, completion: Completion, invocation: InvocationKind) -> InvocationOutcome {
        if self.error.is_none()
            && let Some(envelope)=self.terminal
        {return InvocationOutcome::Terminal(Box::new(envelope));}
        InvocationOutcome::Unknown {
            completion,
            recovery:match invocation {
                InvocationKind::ReadOrCompute=>Recovery::RetryReadOrCompute,
                InvocationKind::KeyedWrite=>Recovery::ReconcileSameKeyAndBody,
            },
            protocol_error:self.error,
        }
    }
}
pub fn validate_ndjson(bytes: &[u8]) -> Result<Envelope, EnvelopeError> {
    if bytes.len()>MAX_STREAM_BYTES{return Err(EnvelopeError::Limit);}
    let mut stream=TerminalStream::new();
    for line in bytes.split_inclusive(|byte|*byte==b'\n') {
        stream.push_line(line)?;
    }
    stream.finish_valid()
}
