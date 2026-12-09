//! World-first key syntax and explicit family/filing-scope admission.
use crate::VerbError;
use fpline_envelope::IdempotencyKey;
use fpline_registry::WorldId;
use std::{collections::{BTreeMap, BTreeSet}, fmt};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum TimeKind { GasDay, NominationMonth, ProductionMonth, FiscalYear, Quarter, Window, None }

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TimeCoordinate { text: String, kind: TimeKind }
impl TimeCoordinate {
    pub fn parse(text: &str) -> Result<Self, VerbError> {
        if !text.is_ascii() || text.len() > 256 { return Err(VerbError::InvalidKey); }
        let kind = if text == "NT" {
            TimeKind::None
        } else if let Some(rest) = text.strip_prefix("GD") {
            let (date, calendar) = rest.split_once('.').ok_or(VerbError::InvalidKey)?;
            if !date_valid(date) || !component(calendar) { return Err(VerbError::InvalidKey); }
            TimeKind::GasDay
        } else if let Some(rest) = text.strip_prefix("NM") {
            if !month_valid(rest) { return Err(VerbError::InvalidKey); }
            TimeKind::NominationMonth
        } else if let Some(rest) = text.strip_prefix("PM") {
            if !month_valid(rest) { return Err(VerbError::InvalidKey); }
            TimeKind::ProductionMonth
        } else if let Some(rest) = text.strip_prefix("FY") {
            if year(rest).is_none() { return Err(VerbError::InvalidKey); }
            TimeKind::FiscalYear
        } else if let Some(rest) = text.strip_prefix('Q') {
            if rest.len() != 6 || year(&rest[..4]).is_none()
                || &rest[4..5] != "Q" || !matches!(rest.as_bytes()[5], b'1'..=b'4')
            { return Err(VerbError::InvalidKey); }
            TimeKind::Quarter
        } else if let Some(rest) = text.strip_prefix('W') {
            let (start, end) = rest.split_once('-').ok_or(VerbError::InvalidKey)?;
            if !compact_date_valid(start) || !compact_date_valid(end) || start > end {
                return Err(VerbError::InvalidKey);
            }
            TimeKind::Window
        } else {
            return Err(VerbError::InvalidKey);
        };
        Ok(Self { text: text.into(), kind })
    }
    pub fn as_str(&self) -> &str { &self.text }
    pub fn kind(&self) -> TimeKind { self.kind }
}
fn year(text: &str) -> Option<u16> {
    if text.len() != 4 || !text.bytes().all(|b| b.is_ascii_digit()) { return None; }
    text.parse::<u16>().ok().filter(|y| *y != 0)
}
fn month_valid(text: &str) -> bool {
    text.len() == 7 && year(&text[..4]).is_some() && &text[4..5] == "-"
        && text[5..].bytes().all(|b| b.is_ascii_digit())
        && text[5..].parse::<u8>().is_ok_and(|m| (1..=12).contains(&m))
}
fn date_valid(text: &str) -> bool {
    if text.len() != 10 || !month_valid(&text[..7]) || &text[7..8] != "-"
        || !text[8..].bytes().all(|b| b.is_ascii_digit()) { return false; }
    let Ok(y) = text[..4].parse::<u16>() else { return false; };
    let Ok(m) = text[5..7].parse::<u8>() else { return false; };
    let Ok(d) = text[8..].parse::<u8>() else { return false; };
    let maximum = match m {
        4 | 6 | 9 | 11 => 30,
        2 if y % 4 == 0 && (y % 100 != 0 || y % 400 == 0) => 29,
        2 => 28,
        _ => 31,
    };
    (1..=maximum).contains(&d)
}
fn compact_date_valid(text: &str) -> bool {
    text.len() == 8 && text.bytes().all(|b| b.is_ascii_digit())
        && date_valid(&format!("{}-{}-{}", &text[..4], &text[4..6], &text[6..]))
}
pub(crate) fn component(text: &str) -> bool {
    !text.is_empty() && text.len() <= 256
        && text.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}
fn family_name(text: &str) -> bool {
    component(text) && text.split('.').all(|part| {
        !part.is_empty() && part.as_bytes()[0].is_ascii_lowercase()
            && part.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
    })
}
fn cid(text: &str) -> bool {
    text.len() == 7 && text.starts_with('C')
        && text[1..].bytes().all(|b| b.is_ascii_digit())
}
fn decimal_identity(text: &str) -> bool {
    !text.is_empty() && !text.starts_with('0')
        && text.bytes().all(|b| b.is_ascii_digit())
        && text.parse::<u32>().is_ok_and(|id| id != 0)
}
fn respondent_syntax(text: &str) -> bool {
    cid(text) || decimal_identity(text)
        || text.len() == 10 && text.bytes().all(|b| b.is_ascii_digit())
}

/// Namespace stays explicit even where two authorities use decimal identities.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum RespondentKind { FercCid, PhmsaOpid, SecCik }
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct Respondent { kind: RespondentKind, id: String }
impl Respondent {
    pub fn new(kind: RespondentKind, id: impl Into<String>) -> Result<Self, VerbError> {
        let id = id.into();
        let valid = match kind {
            RespondentKind::FercCid => cid(&id),
            RespondentKind::PhmsaOpid => decimal_identity(&id),
            RespondentKind::SecCik => id.len() == 10 && id.bytes().all(|b| b.is_ascii_digit())
                && id.bytes().any(|b| b != b'0'),
        };
        if !valid { return Err(VerbError::InvalidFamily); }
        Ok(Self { kind, id })
    }
    pub fn id(&self) -> &str { &self.id }
    pub fn kind(&self) -> &RespondentKind { &self.kind }
    pub(crate) fn namespace(&self) -> &'static str {
        match self.kind {
            RespondentKind::FercCid => "ferc_cid",
            RespondentKind::PhmsaOpid => "phmsa_opid",
            RespondentKind::SecCik => "sec_cik",
        }
    }
}
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum ScopeRule { Prefix(String), Respondent }
impl ScopeRule {
    fn accepts(&self, value: &str) -> bool {
        match self {
            Self::Prefix(prefix) => value.starts_with(prefix) && value.len() > prefix.len(),
            Self::Respondent => respondent_syntax(value),
        }
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FamilyRule {
    name: String, scopes: BTreeSet<ScopeRule>, subject_prefix: Option<String>,
    times: BTreeSet<TimeKind>,
}
impl FamilyRule {
    /// Rows are supplied by the owning registry. This validates the row; it
    /// neither loads a production catalog nor authenticates the registry source.
    pub fn new(name: impl Into<String>, scopes: Vec<ScopeRule>,
        subject_prefix: Option<String>, times: Vec<TimeKind>) -> Result<Self, VerbError>
    {
        let name = name.into();
        if !family_name(&name) || scopes.is_empty() || times.is_empty()
            || subject_prefix.as_ref().is_some_and(|s| !component(s))
            || scopes.iter().any(|s| matches!(s, ScopeRule::Prefix(p) if !component(p)))
        { return Err(VerbError::InvalidFamily); }
        let scope_count = scopes.len();
        let time_count = times.len();
        let scopes: BTreeSet<_> = scopes.into_iter().collect();
        let times: BTreeSet<_> = times.into_iter().collect();
        if scope_count != scopes.len() || time_count != times.len() {
            return Err(VerbError::InvalidFamily);
        }
        Ok(Self { name, scopes, subject_prefix, times })
    }
    pub fn forecast() -> Self { Self::filing("fc", None) }
    pub fn packet() -> Self { Self::filing("pkt", Some("rsc_".into())) }
    /// Prior-period adjustment family (§9.5, §44.4): commercial scope, `<point-or-meter>.<correction-vintage>`
    /// subject binding immutable source correction identity, and original production-month coordinate.
    pub fn ppa() -> Self {
        Self {
            name: "ppa".into(),
            scopes: BTreeSet::from([ScopeRule::Prefix("CTR-".into())]),
            subject_prefix: None,
            times: BTreeSet::from([TimeKind::ProductionMonth]),
        }
    }
    fn filing(name: &str, subject_prefix: Option<String>) -> Self {
        Self {
            name: name.into(),
            scopes: BTreeSet::from([ScopeRule::Prefix("SYS-".into()), ScopeRule::Respondent]),
            subject_prefix,
            times: BTreeSet::from([TimeKind::FiscalYear, TimeKind::Quarter, TimeKind::ProductionMonth]),
        }
    }
    fn accepts(&self, scope: &str, subject: &str, time: &TimeCoordinate) -> bool {
        if !self.scopes.iter().any(|rule| rule.accepts(scope))
            || !self.times.contains(&time.kind)
            || self.subject_prefix.as_ref().is_some_and(|p| !subject.starts_with(p) || subject.len() == p.len())
        { return false; }
        // The normative filing and FA restrictions cannot be weakened by a row.
        if matches!(self.name.as_str(), "fc" | "pkt")
            && (!(scope.starts_with("SYS-") && scope.len() > 4) && !respondent_syntax(scope)
                || !matches!(time.kind, TimeKind::FiscalYear | TimeKind::Quarter | TimeKind::ProductionMonth))
        { return false; }
        if self.name == "pkt" && (!subject.starts_with("rsc_") || subject.len() == 4) { return false; }
        if self.name.starts_with("fa.")
            && (!(scope.starts_with("BK-") && scope.len() > 3)
                || time.kind != TimeKind::ProductionMonth
                || !subject.split_once('.').is_some_and(|(a, b)| !a.is_empty() && !b.is_empty()))
        { return false; }
        // Normative §9.5 / §44.4 PPA guard: commercial CTR- scope, immutable correction-vintage segment, and original production month.
        if self.name == "ppa"
            && (!(scope.starts_with("CTR-") && scope.len() > 4)
                || time.kind != TimeKind::ProductionMonth
                || !subject.contains('.')
                || subject.split('.').any(str::is_empty))
        { return false; }
        true
    }
}
#[derive(Clone, Debug)]
pub struct KeyFamilies(BTreeMap<String, FamilyRule>);
impl KeyFamilies {
    pub fn new(rows: Vec<FamilyRule>) -> Result<Self, VerbError> {
        let mut result = BTreeMap::new();
        for row in rows {
            if result.insert(row.name.clone(), row).is_some() { return Err(VerbError::InvalidFamily); }
        }
        Ok(Self(result))
    }
    pub fn parse(&self, text: &str) -> Result<Key, VerbError> {
        let wire = IdempotencyKey::parse(text).map_err(|_| VerbError::InvalidKey)?;
        let parts: Vec<_> = text.split(':').collect();
        let [_, _, family, scope, subject, time, generation] = parts.as_slice() else {
            return Err(VerbError::InvalidKey);
        };
        let time = TimeCoordinate::parse(time)?;
        let generation = generation.strip_prefix('g').and_then(|v| v.parse::<u64>().ok())
            .ok_or(VerbError::InvalidKey)?;
        let row = self.0.get(*family).ok_or(VerbError::UnregisteredFamily)?;
        if !row.accepts(scope, subject, &time) { return Err(VerbError::InvalidFamily); }
        Ok(Key { wire, scope: (*scope).into(), subject: (*subject).into(), time, generation })
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Key {
    wire: IdempotencyKey, scope: String, subject: String,
    time: TimeCoordinate, generation: u64,
}
impl Key {
    pub fn world(&self) -> &WorldId { self.wire.world() }
    pub fn family(&self) -> &str { self.wire.family() }
    pub fn scope(&self) -> &str { &self.scope }
    pub fn subject(&self) -> &str { &self.subject }
    pub fn time(&self) -> &TimeCoordinate { &self.time }
    pub fn generation(&self) -> u64 { self.generation }
    pub fn wire(&self) -> &IdempotencyKey { &self.wire }
    pub(crate) fn succeeds(&self, previous: &Self) -> bool {
        self.world() == previous.world() && self.family() == previous.family()
            && self.scope == previous.scope && self.subject == previous.subject
            && self.time == previous.time
            && previous.generation.checked_add(1) == Some(self.generation)
    }
}
impl fmt::Display for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { self.wire.fmt(f) }
}

/// An immutable identity cut supplied by the identity/slot owner. Admission is
/// exact; no alias search or respondent fallback is performed for a SYS filer.
#[derive(Clone, Debug)]
pub struct FilingRoster {
    world: WorldId, epoch: u64, rows: BTreeMap<Respondent, Option<String>>,
}
impl FilingRoster {
    pub fn new(world: WorldId, epoch: u64,
        rows: Vec<(Respondent, Option<String>)>) -> Result<Self, VerbError>
    {
        if epoch == 0 { return Err(VerbError::InvalidFamily); }
        let mut result = BTreeMap::new();
        let mut scopes = BTreeSet::new();
        for (respondent, slot) in rows {
            if slot.as_ref().is_some_and(|s| !component(s) || !s.starts_with("SYS-") || s.len() == 4) {
                return Err(VerbError::InvalidFamily);
            }
            let scope = slot.as_deref().unwrap_or(respondent.id());
            if !scopes.insert(scope.to_owned()) || result.insert(respondent, slot).is_some() {
                return Err(VerbError::InvalidFamily);
            }
        }
        Ok(Self { world, epoch, rows: result })
    }
    pub fn epoch(&self) -> u64 { self.epoch }
    /// The caller revalidates this cut under current authorization before lookup.
    pub fn validate(&self, key: &Key, respondent: &Respondent) -> Result<(), VerbError> {
        if key.world() != &self.world { return Err(VerbError::WorldMismatch); }
        if !matches!(key.family(), "fc" | "pkt") { return Err(VerbError::InvalidFamily); }
        let slot = self.rows.get(respondent).ok_or(VerbError::NoClaimInDomain)?;
        if key.scope() != slot.as_deref().unwrap_or(respondent.id()) {
            return Err(VerbError::NoClaimInDomain);
        }
        Ok(())
    }
}
