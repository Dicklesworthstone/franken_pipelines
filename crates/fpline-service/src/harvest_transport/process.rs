//! Owned finite native processes. A timeout requests termination; only an
//! observed exit plus closed bounded pipes permits a terminal receipt.
use super::{ExecutionStop, TransportError};
use fpline_runtime::{Cx, HarvestCaps};
use std::{io::Read, process::{Child, Command, ExitStatus, Stdio}, sync::mpsc,
    thread, time::{Duration, Instant}};

pub(super) const REAP_GRACE: Duration = Duration::from_secs(2);

#[derive(Debug)]
pub(super) struct StreamBytes {
    pub bytes: Vec<u8>,
    pub overflow: bool,
    pub failed: bool,
}
impl StreamBytes {
    fn missing() -> Self { Self { bytes: vec![], overflow: false, failed: true } }
}

#[derive(Debug)]
pub(super) struct Completed {
    pub pid: u32,
    pub status: ExitStatus,
    pub elapsed_ms: u64,
    pub body: StreamBytes,
    pub headers: StreamBytes,
    pub stop: ExecutionStop,
}

pub(super) struct Running {
    child: Child,
    pid: u32,
    started: Instant,
    maximum: Duration,
    status: Option<ExitStatus>,
    stopped_at: Option<Duration>,
    body: Option<StreamBytes>,
    headers: Option<StreamBytes>,
    messages: mpsc::Receiver<(bool, StreamBytes)>,
    readers: Vec<thread::JoinHandle<()>>,
    stop: ExecutionStop,
    stop_requested: bool,
}

impl Running {
    /// No shell, inherited stdin or unbounded output collector. The capability
    /// argument is available only in the authenticated service's harvest path.
    pub fn spawn(_cx: &Cx<HarvestCaps>, mut command: Command, maximum: Duration,
        body_limit: usize, header_limit: usize,
    ) -> Result<Self, TransportError> {
        let started = Instant::now();
        let mut child = command.stdin(Stdio::null()).stdout(Stdio::piped())
            .stderr(Stdio::piped()).spawn().map_err(|_| TransportError::SpawnFailed)?;
        let pid = child.id();
        let (send, messages) = mpsc::sync_channel(2);
        let mut readers = Vec::new();
        let mut body = None;
        let mut headers = None;
        for (is_body, pipe, limit) in [
            (true, child.stdout.take().map(|pipe| Box::new(pipe) as Box<dyn Read + Send>), body_limit),
            (false, child.stderr.take().map(|pipe| Box::new(pipe) as Box<dyn Read + Send>), header_limit),
        ] {
            let target = if is_body { &mut body } else { &mut headers };
            let Some(pipe) = pipe else { *target = Some(StreamBytes::missing()); continue; };
            let sender = send.clone();
            match thread::Builder::new().name("fpline-harvest-pipe".into()).spawn(move || {
                // Read one extra byte solely to detect overflow, then close the
                // pipe. Neither the collector nor its channel can grow further.
                let mut bytes = Vec::with_capacity(limit.min(65_536));
                let failed = pipe.take(limit as u64 + 1).read_to_end(&mut bytes).is_err();
                let overflow = bytes.len() > limit;
                let _ = sender.send((is_body, StreamBytes { bytes, overflow, failed }));
            }) {
                Ok(reader) => readers.push(reader),
                Err(_) => *target = Some(StreamBytes::missing()),
            }
        }
        drop(send);
        Ok(Self { child, pid, started, maximum, status: None, stopped_at: None,
            body, headers, messages, readers, stop: ExecutionStop::Returned, stop_requested: false })
    }

    /// Returns false without fabricating an exit if kill/reap or pipe closure
    /// could not be observed. The caller keeps this owner and its spent request.
    pub fn poll(&mut self, wait: Duration) -> bool {
        let until = Instant::now() + wait;
        loop {
            while let Ok((body, bytes)) = self.messages.try_recv() {
                if body { self.body = Some(bytes); } else { self.headers = Some(bytes); }
            }
            if self.stop == ExecutionStop::Returned {
                self.stop = if self.headers.as_ref().is_some_and(|v| v.overflow) { ExecutionStop::HeaderLimit }
                    else if self.body.as_ref().is_some_and(|v| v.overflow) { ExecutionStop::BodyLimit }
                    else if self.body.as_ref().is_some_and(|v| v.failed) || self.headers.as_ref().is_some_and(|v| v.failed) { ExecutionStop::PipeFailure }
                    else { ExecutionStop::Returned };
            }
            if self.status.is_none() {
                match self.child.try_wait() {
                    Ok(Some(status)) => { self.status = Some(status); self.stopped_at = Some(self.started.elapsed()); }
                    Ok(None) => {},
                    Err(_) => { if self.stop == ExecutionStop::Returned { self.stop = ExecutionStop::ObservationFailure; } },
                }
            }
            if self.status.is_some() && self.body.is_some() && self.headers.is_some() { return true; }
            if self.status.is_none() && self.started.elapsed() >= self.maximum && self.stop == ExecutionStop::Returned {
                self.stop = ExecutionStop::Deadline;
            }
            if self.status.is_none() && self.stop != ExecutionStop::Returned && !self.stop_requested {
                // Only this Child's owner can signal it. A successful kill is
                // not a terminal observation and never releases the governor.
                self.stop_requested = self.child.kill().is_ok();
            }
            if Instant::now() >= until { return false; }
            thread::sleep(Duration::from_millis(5));
        }
    }

    pub fn complete(mut self) -> Result<Completed, Self> {
        let (Some(status), Some(elapsed)) = (self.status, self.stopped_at) else { return Err(self); };
        if self.body.is_none() || self.headers.is_none() { return Err(self); }
        // The one-shot send is each reader's final operation. Output collection
        // has ended before joining; no child or remote read is awaited here.
        for reader in self.readers.drain(..) { let _ = reader.join(); }
        Ok(Completed { pid: self.pid, status, elapsed_ms: u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX),
            body: self.body.take().expect("checked body"), headers: self.headers.take().expect("checked headers"), stop: self.stop })
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        // Best-effort cancellation on owner loss never manufactures a receipt.
        // Durable pending state survives even if this process cannot be reaped.
        if self.status.is_none() { let _ = self.child.kill(); }
    }
}
