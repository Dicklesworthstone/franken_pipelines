//! Canonical, bounded recovery state for the pure governor.
//!
//! The digest detects corruption, not forgery. Only the authority owner's
//! committed checkpoint may be restored; untrusted input is not budget authority.
use super::*;
use fpline_core::hash::hash;

const MAGIC: &[u8; 8] = b"FPLNGOV1";
const MAX_BYTES: usize = 32 * 1024 * 1024;

// Every state accepted by reserve must remain checkpointable. Host names are
// at most 253 bytes, endpoints 4096 and feed/pipeline identifiers 256. Optional
// timestamps and pipeline days are charged at their full encoded sizes. This
// independent-count upper bound is conservative: pending and completed attempts
// actually share MAX_ATTEMPTS. With the current limits it is less than 23 MiB.
const MAX_HOST_ROW_BYTES: usize = 2 + 253 + 8 + 8 + 4 + 9 + 9;
const MAX_DAY_BYTES: usize = 2 + 256 + 32 + 8 + 8;
const MAX_PENDING_ROW_BYTES: usize = 32 + 32 + 2 + 4096 + 2 + 256 + 1 + MAX_DAY_BYTES + 8;
const _: () = assert!(
    8 + 32 + 8 + 4 * 4 + 32
        + MAX_HOSTS * MAX_HOST_ROW_BYTES
        + MAX_PENDING * (MAX_DAY_BYTES + 2 + MAX_PENDING_ROW_BYTES)
        + MAX_ATTEMPTS * 32
        <= MAX_BYTES
);

impl Governor {
    pub fn checkpoint(&self) -> Result<Vec<u8>, GovernorError> {
        let mut out = Vec::new();
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(self.config.fingerprint.as_bytes());
        put_i64(&mut out, self.at.unix_seconds());
        put_u32(&mut out, self.hosts.len() as u32);
        for (host, row) in &self.hosts {
            put_text(&mut out, host)?;
            put_u64(&mut out, row.credits);
            put_i64(&mut out, row.at.unix_seconds());
            put_u32(&mut out, row.consecutive_failures);
            put_time(&mut out, row.cooldown_until);
            put_time(&mut out, row.paused_until);
        }
        put_u32(&mut out, self.days.len() as u32);
        for row in self.days.values() {
            put_day(&mut out, &row.day)?;
            out.extend_from_slice(&row.used.to_le_bytes());
        }
        put_u32(&mut out, self.pending.len() as u32);
        for row in self.pending.values() {
            out.extend_from_slice(row.request.request_id.as_bytes());
            out.extend_from_slice(row.request.binding.as_bytes());
            put_text(&mut out, &row.request.endpoint)?;
            put_text(&mut out, &row.request.feed)?;
            match &row.request.pipeline_day {
                None => out.push(0),
                Some(day) => { out.push(1); put_day(&mut out, day)?; }
            }
            put_i64(&mut out, row.started_at.unix_seconds());
        }
        put_u32(&mut out, self.completed.len() as u32);
        for id in &self.completed { out.extend_from_slice(id.as_bytes()); }
        if out.len() > MAX_BYTES - 32 { return Err(GovernorError::Limit); }
        let checksum = hash(&out);
        out.extend_from_slice(checksum.as_bytes());
        Ok(out)
    }

    pub fn restore(config: GovernorConfig, bytes: &[u8]) -> Result<Self, GovernorError> {
        if bytes.len() < MAGIC.len() + 32 + 8 + 16 + 32 || bytes.len() > MAX_BYTES {
            return Err(GovernorError::CheckpointInvalid);
        }
        let (body, checksum) = bytes.split_at(bytes.len() - 32);
        if hash(body).as_bytes().as_slice() != checksum { return Err(GovernorError::CheckpointInvalid); }
        let mut reader = Reader { bytes: body, at: 0 };
        if reader.take(8)? != MAGIC { return Err(GovernorError::CheckpointInvalid); }
        if reader.digest()? != config.fingerprint { return Err(GovernorError::ConfigurationChanged); }
        let at = Instant::from_unix_seconds(reader.i64()?);
        let mut hosts = BTreeMap::new();
        for _ in 0..reader.count(MAX_HOSTS)? {
            let host = reader.text(253)?;
            let row = HostState { credits: reader.u64()?, at: Instant::from_unix_seconds(reader.i64()?),
                consecutive_failures: reader.u32()?, cooldown_until: reader.time()?, paused_until: reader.time()? };
            let Some(host_config) = config.hosts.get(&host) else { return Err(GovernorError::CheckpointInvalid); };
            if row.credits > host_config.class.capacity() || row.at > at
                || (row.consecutive_failures >= 6 && row.paused_until.is_none())
                || hosts.insert(host, row).is_some()
            { return Err(GovernorError::CheckpointInvalid); }
        }
        if hosts.keys().ne(config.hosts.keys()) { return Err(GovernorError::CheckpointInvalid); }
        let mut days = BTreeMap::new();
        for _ in 0..reader.count(MAX_PENDING)? {
            let day = reader.day()?;
            let used = reader.u16()?;
            day.validate(day.interval.start()).map_err(|_| GovernorError::CheckpointInvalid)?;
            if !(1..=60).contains(&used) || day.interval.start() > at
                || days.insert(day.pipeline.clone(), DayState { day, used }).is_some()
            { return Err(GovernorError::CheckpointInvalid); }
        }
        let mut pending = BTreeMap::new();
        let mut feeds = BTreeSet::new();
        for _ in 0..reader.count(MAX_PENDING)? {
            let request_id = reader.digest()?;
            let binding = reader.digest()?;
            let endpoint = reader.text(4_096)?;
            let feed = reader.text(256)?;
            bounded(&feed).map_err(|_| GovernorError::CheckpointInvalid)?;
            let pipeline_day = match reader.byte()? {
                0 => None, 1 => Some(reader.day()?), _ => return Err(GovernorError::CheckpointInvalid),
            };
            let started_at = Instant::from_unix_seconds(reader.i64()?);
            let host = host_for(&endpoint).map_err(|_| GovernorError::CheckpointInvalid)?;
            let Some(host_config) = config.hosts.get(&host) else { return Err(GovernorError::CheckpointInvalid); };
            if !nonzero(request_id) || !nonzero(binding) || started_at > at || !feeds.insert(feed.clone()) {
                return Err(GovernorError::CheckpointInvalid);
            }
            match (&pipeline_day, host_config.class) {
                (Some(day), HostClass::Ebb) => {
                    day.validate(started_at).map_err(|_| GovernorError::CheckpointInvalid)?;
                    let Some(last) = days.get(&day.pipeline) else { return Err(GovernorError::CheckpointInvalid); };
                    if last.day.calendar != day.calendar || last.day.interval.start() < day.interval.start() {
                        return Err(GovernorError::CheckpointInvalid);
                    }
                }
                (None, HostClass::Ebb) | (Some(_), _) => return Err(GovernorError::CheckpointInvalid),
                (None, _) => {}
            }
            let row = BudgetReservation { request: BudgetRequest { request_id, binding, endpoint, feed, pipeline_day },
                host, started_at };
            if pending.insert(request_id, row).is_some() { return Err(GovernorError::CheckpointInvalid); }
        }
        let mut completed = BTreeSet::new();
        for _ in 0..reader.count(MAX_ATTEMPTS - pending.len())? {
            let id = reader.digest()?;
            if !nonzero(id) || pending.contains_key(&id) || !completed.insert(id) {
                return Err(GovernorError::CheckpointInvalid);
            }
        }
        if reader.at != body.len() { return Err(GovernorError::CheckpointInvalid); }
        let state = Self { config, at, hosts, pending, completed, days };
        // Reject alternate map order or other noncanonical representations.
        if state.checkpoint()?.as_slice() != bytes { return Err(GovernorError::CheckpointInvalid); }
        Ok(state)
    }
}

fn put_u32(out: &mut Vec<u8>, value: u32) { out.extend_from_slice(&value.to_le_bytes()); }
fn put_u64(out: &mut Vec<u8>, value: u64) { out.extend_from_slice(&value.to_le_bytes()); }
fn put_i64(out: &mut Vec<u8>, value: i64) { out.extend_from_slice(&value.to_le_bytes()); }
fn put_text(out: &mut Vec<u8>, value: &str) -> Result<(), GovernorError> {
    let length = u16::try_from(value.len()).map_err(|_| GovernorError::Limit)?;
    out.extend_from_slice(&length.to_le_bytes());
    out.extend_from_slice(value.as_bytes());
    Ok(())
}
fn put_time(out: &mut Vec<u8>, value: Option<Instant>) {
    match value { Some(value) => { out.push(1); put_i64(out, value.unix_seconds()); }, None => out.push(0) }
}
fn put_day(out: &mut Vec<u8>, day: &PipelineDay) -> Result<(), GovernorError> {
    put_text(out, &day.pipeline)?;
    out.extend_from_slice(day.calendar.as_bytes());
    put_i64(out, day.interval.start().unix_seconds());
    put_i64(out, day.interval.end().unix_seconds());
    Ok(())
}
struct Reader<'a> { bytes: &'a [u8], at: usize }
impl<'a> Reader<'a> {
    fn take(&mut self, length: usize) -> Result<&'a [u8], GovernorError> {
        let end = self.at.checked_add(length).ok_or(GovernorError::CheckpointInvalid)?;
        let bytes = self.bytes.get(self.at..end).ok_or(GovernorError::CheckpointInvalid)?;
        self.at = end; Ok(bytes)
    }
    fn array<const N: usize>(&mut self) -> Result<[u8; N], GovernorError> {
        self.take(N)?.try_into().map_err(|_| GovernorError::CheckpointInvalid)
    }
    fn byte(&mut self) -> Result<u8, GovernorError> { Ok(self.array::<1>()?[0]) }
    fn u16(&mut self) -> Result<u16, GovernorError> { Ok(u16::from_le_bytes(self.array()?)) }
    fn u32(&mut self) -> Result<u32, GovernorError> { Ok(u32::from_le_bytes(self.array()?)) }
    fn u64(&mut self) -> Result<u64, GovernorError> { Ok(u64::from_le_bytes(self.array()?)) }
    fn i64(&mut self) -> Result<i64, GovernorError> { Ok(i64::from_le_bytes(self.array()?)) }
    fn digest(&mut self) -> Result<Digest, GovernorError> { Ok(Digest::from_bytes(self.array()?)) }
    fn count(&mut self, max: usize) -> Result<usize, GovernorError> {
        let count = self.u32()? as usize;
        if count > max { Err(GovernorError::CheckpointInvalid) } else { Ok(count) }
    }
    fn text(&mut self, max: usize) -> Result<String, GovernorError> {
        let length = self.u16()? as usize;
        if length == 0 || length > max { return Err(GovernorError::CheckpointInvalid); }
        std::str::from_utf8(self.take(length)?).map(str::to_owned).map_err(|_| GovernorError::CheckpointInvalid)
    }
    fn time(&mut self) -> Result<Option<Instant>, GovernorError> {
        match self.byte()? { 0 => Ok(None), 1 => Ok(Some(Instant::from_unix_seconds(self.i64()?))),
            _ => Err(GovernorError::CheckpointInvalid) }
    }
    fn day(&mut self) -> Result<PipelineDay, GovernorError> {
        let pipeline = self.text(256)?;
        let calendar = self.digest()?;
        let start = Instant::from_unix_seconds(self.i64()?);
        let end = Instant::from_unix_seconds(self.i64()?);
        let interval = TimeInterval::new(start, end).map_err(|_| GovernorError::CheckpointInvalid)?;
        Ok(PipelineDay { pipeline, calendar, interval })
    }
}
