//! HTTP/1 response framing from the pinned client's separate header pipe.
//! Unknown suffixes and trailers never become an invented complete response.
use super::process::StreamBytes;
use fpline_harvest::governor::retry_after_deadline;
use fpline_time::Instant;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) enum Headers {
    Absent,
    Complete { status: u16, fields: Vec<(String, String)> },
    Uncertain,
}

impl Headers {
    pub fn parse(input: &StreamBytes) -> Self {
        if input.overflow || input.failed { return Self::Uncertain; }
        if input.bytes.is_empty() { return Self::Absent; }
        if input.bytes.len() > 65_536 { return Self::Uncertain; }
        let Ok(mut text) = std::str::from_utf8(&input.bytes) else { return Self::Uncertain; };
        let mut blocks = 0;
        loop {
            blocks += 1;
            if blocks > 16 { return Self::Uncertain; }
            let Some((block, remaining)) = text.split_once("\r\n\r\n") else { return Self::Uncertain; };
            let mut lines = block.split("\r\n");
            let Some(line) = lines.next() else { return Self::Uncertain; };
            let mut status = line.splitn(3, ' ');
            if !matches!(status.next(), Some("HTTP/1.0" | "HTTP/1.1")) { return Self::Uncertain; }
            let Some(code) = status.next() else { return Self::Uncertain; };
            if code.len() != 3 || !code.bytes().all(|b| b.is_ascii_digit())
                || line.bytes().any(|b| b < b' ' || b == 127) { return Self::Uncertain; }
            let Ok(code) = code.parse::<u16>() else { return Self::Uncertain; };
            let mut fields = Vec::new();
            for line in lines {
                let Some((name, value)) = line.split_once(':') else { return Self::Uncertain; };
                if !token(name) || value.len() > 8_192
                    || value.bytes().any(|b| b < b' ' && b != b'\t' || b == 127)
                    || fields.len() >= 128 { return Self::Uncertain; }
                fields.push((name.to_owned(), value.trim_matches([' ', '\t']).to_owned()));
            }
            if (100..200).contains(&code) && code != 101 {
                // Provisional fields cannot substitute for the terminal response.
                text = remaining;
                continue;
            }
            if !(200..=599).contains(&code) || !remaining.is_empty() { return Self::Uncertain; }
            return Self::Complete { status: code, fields };
        }
    }

    pub fn status(&self) -> Option<u16> {
        match self { Self::Complete { status, .. } => Some(*status), _ => None }
    }

    /// Persist only the resulting deadline, never an arbitrary header value.
    /// A malformed/duplicated Retry-After or incomplete header suffix prevents
    /// automatic restart reconciliation even when the process definitely ended.
    pub fn recovery_after(&self, observed_at: Instant) -> Option<Instant> {
        match self {
            Self::Absent => Some(observed_at),
            Self::Uncertain => None,
            Self::Complete { fields, .. } => {
                let mut matches = fields.iter().filter(|(name, _)| name.eq_ignore_ascii_case("retry-after"));
                let value = matches.next();
                if matches.next().is_some() { return None; }
                value.map_or(Some(observed_at), |(_, value)| retry_after_deadline(value, observed_at).ok().map(|t| t.max(observed_at)))
            }
        }
    }
}

fn token(value: &str) -> bool {
    !value.is_empty() && value.bytes().all(|b| b.is_ascii_alphanumeric()
        || matches!(b, b'!' | b'#' | b'$' | b'%' | b'&' | b'\'' | b'*' | b'+' | b'-' | b'.' | b'^' | b'_' | b'`' | b'|' | b'~'))
}
