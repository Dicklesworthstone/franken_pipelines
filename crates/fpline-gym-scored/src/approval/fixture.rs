use super::*;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Persona {
    Auto,
    SimHuman,
    AgentOfficer,
}
impl Persona {
    fn parse(value: &str) -> Result<Self> {
        match value {
            "Auto" => Ok(Self::Auto),
            "SimHuman" => Ok(Self::SimHuman),
            "AgentOfficer" => Ok(Self::AgentOfficer),
            _ => Err(Error::Invalid),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Archetype {
    Strict,
    Lax,
    Slow,
    Noisy,
    CapacityLimited,
}
impl Archetype {
    fn parse(value: &str) -> Result<Self> {
        match value {
            "AP-STRICT" => Ok(Self::Strict),
            "AP-LAX" => Ok(Self::Lax),
            "AP-SLOW" => Ok(Self::Slow),
            "AP-NOISY" => Ok(Self::Noisy),
            "AP-CAPLIM" => Ok(Self::CapacityLimited),
            _ => Err(Error::Invalid),
        }
    }
}

pub(super) struct Law {
    pub minutes: u64,
    pub incomplete: u64,
    pub complete: u64,
    pub jitter: u64,
    pub false_accept_bp: u64,
    pub false_reject_bp: u64,
    pub shift_overhead: u64,
    pub fatigue_interval: u64,
}
impl Law {
    fn parse(row: &V, kind: Archetype) -> Result<Self> {
        row.keys(&[
            "minutes",
            "incomplete",
            "complete",
            "jitter",
            "false_accept_bp",
            "false_reject_bp",
            "shift_overhead",
            "fatigue_interval",
        ])?;
        let law = Self {
            minutes: row.unsigned("minutes")?,
            incomplete: row.unsigned("incomplete")?,
            complete: row.unsigned("complete")?,
            jitter: row.unsigned("jitter")?,
            false_accept_bp: row.unsigned("false_accept_bp")?,
            false_reject_bp: row.unsigned("false_reject_bp")?,
            shift_overhead: row.unsigned("shift_overhead")?,
            fatigue_interval: row.unsigned("fatigue_interval")?,
        };
        check(
            law.minutes > 0
                && law.fatigue_interval > 0
                && law.incomplete > 0
                && law.complete > 0
                && law.jitter < u64::MAX
                && if kind == Archetype::Noisy {
                    (1..10_000).contains(&law.false_accept_bp)
                        && (1..10_000).contains(&law.false_reject_bp)
                } else {
                    law.false_accept_bp == 0 && law.false_reject_bp == 0
                },
            Error::Invalid,
        )?;
        Ok(law)
    }
}

pub struct Reviewer {
    pub(super) law: Law,
    pub id: String,
    pub model_family: String,
    pub persona: Persona,
    pub archetype: Archetype,
    pub role: String,
    pub scope: String,
    pub(super) budget: u64,
    pub(super) shift_start: u64,
    pub(super) shift_end: u64,
    pub(super) qualified: BTreeSet<String>,
}

pub struct Case {
    pub id: String,
    pub event: String,
    pub family: String,
    pub scope: String,
    pub subject: String,
    pub coordinate: String,
    pub role: String,
    pub function: String,
    pub purpose: String,
    pub destination: String,
    pub expires: u64,
    pub required: String,
    pub evidence: Digest,
    pub(super) members: BTreeSet<String>,
    pub(super) oq: Option<String>,
    pub(super) offered: bool,
    pub(super) adopted: bool,
}
pub struct Fixture {
    pub(super) pin: Digest,
    pub(super) source: V,
    pub(super) roster: BTreeMap<String, Reviewer>,
    pub(super) cases: BTreeMap<String, Case>,
    principal: String,
    model: String,
    roles: Digest,
}

fn ids(row: &V, field: &str) -> Result<BTreeSet<String>> {
    let mut set = BTreeSet::new();
    for v in row.rows(field)? {
        let s = v.as_str().filter(|s| token(s)).ok_or(Error::Invalid)?;
        check(set.insert(s.to_owned()), Error::Invalid)?;
    }
    Ok(set)
}

fn flag(row: &V, field: &str) -> Result<bool> {
    match row.field(field)? {
        V::Bool(b) => Ok(*b),
        _ => Err(Error::Invalid),
    }
}

impl Fixture {
    pub const fn digest(&self) -> Digest {
        self.pin
    }
    pub const fn role_registry(&self) -> Digest {
        self.roles
    }
    pub fn preparer(&self) -> &str {
        &self.principal
    }
    pub fn model_family(&self) -> &str {
        &self.model
    }
    pub fn cases(&self) -> impl Iterator<Item = &Case> {
        self.cases.values()
    }
    pub fn roster(&self) -> impl Iterator<Item = &Reviewer> {
        self.roster.values()
    }
    pub fn case(&self, id: &str) -> Result<&Case> {
        self.cases.get(id).ok_or(Error::Invalid)
    }
    pub fn member(&self, id: &str) -> Result<&Reviewer> {
        self.roster.get(id).ok_or(Error::Invalid)
    }

    /// The only v0 label source is the sealed simulator. No human data,
    /// BD-227 dependency, operator outcome or rank switch is representable.
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        let v = parse(bytes).map_err(|_| Error::Invalid)?;
        v.keys(&[
            "schema",
            "label_source",
            "human_participants",
            "requires_bd227",
            "roles",
            "preparer",
            "model_family",
            "members",
            "cases",
        ])?;
        check(
            v.text("schema")? == "fpline.synthetic-approvers/1"
                && v.text("label_source")? == "synthetic"
                && !flag(&v, "human_participants")?
                && !flag(&v, "requires_bd227")?,
            Error::Invalid,
        )?;
        let mut roster = BTreeMap::new();
        let mut cases = BTreeMap::new();
        let principal = v.id("preparer")?.to_owned();
        let model = v.id("model_family")?.to_owned();
        let roles = v.hash("roles")?;
        check(
            (1..=256).contains(&v.rows("members")?.len())
                && (1..=4096).contains(&v.rows("cases")?.len()),
            Error::Invalid,
        )?;
        for row in v.rows("members")? {
            row.keys(&[
                "id",
                "model_family",
                "persona",
                "archetype",
                "role",
                "scope",
                "budget",
                "shift_start",
                "shift_end",
                "qualified",
                "law",
            ])?;
            let archetype = Archetype::parse(row.text("archetype")?)?;
            let member = Reviewer {
                law: Law::parse(row.field("law")?, archetype)?,
                id: row.id("id")?.into(),
                model_family: row.id("model_family")?.into(),
                persona: Persona::parse(row.text("persona")?)?,
                archetype,
                role: row.id("role")?.into(),
                scope: row.id("scope")?.into(),
                budget: row.unsigned("budget")?,
                shift_start: row.unsigned("shift_start")?,
                shift_end: row.unsigned("shift_end")?,
                qualified: ids(row, "qualified")?,
            };
            check(
                member.id != principal
                    && !(member.persona == Persona::AgentOfficer && member.model_family == model),
                Error::SelfApproval,
            )?;
            check(
                member.budget > 0
                    && member.shift_start < member.shift_end
                    && roster.insert(member.id.clone(), member).is_none(),
                Error::Invalid,
            )?;
        }
        let mut slots = BTreeSet::new();
        for row in v.rows("cases")? {
            row.keys(&[
                "id",
                "event",
                "family",
                "scope",
                "subject",
                "coordinate",
                "role",
                "function",
                "purpose",
                "destination",
                "expires",
                "required",
                "evidence",
                "members",
                "oq",
                "assistance_offered",
                "recommendation_adopted",
            ])?;
            let case = Case {
                id: row.id("id")?.into(),
                event: row.id("event")?.into(),
                family: row.id("family")?.into(),
                scope: row.id("scope")?.into(),
                subject: row.id("subject")?.into(),
                coordinate: row.id("coordinate")?.into(),
                role: row.id("role")?.into(),
                function: row.id("function")?.into(),
                purpose: row.id("purpose")?.into(),
                destination: row.id("destination")?.into(),
                expires: row.unsigned("expires")?,
                required: row.id("required")?.into(),
                evidence: row.hash("evidence")?,
                members: ids(row, "members")?,
                oq: if matches!(row.field("oq")?, V::Null) {
                    None
                } else {
                    Some(row.id("oq")?.into())
                },
                offered: flag(row, "assistance_offered")?,
                adopted: flag(row, "recommendation_adopted")?,
            };
            check(
                case.expires > 0
                    && !case.members.is_empty()
                    && (!case.adopted || case.offered)
                    && matches!(case.function.as_str(), "TF" | "MF" | "Neither")
                    && case.members.iter().all(|m| {
                        roster
                            .get(m)
                            .is_some_and(|r| r.role == case.role && r.scope == case.scope)
                    })
                    && slots.insert((
                        case.family.clone(),
                        case.scope.clone(),
                        case.subject.clone(),
                        case.coordinate.clone(),
                    ))
                    && cases.insert(case.id.clone(), case).is_none(),
                Error::Invalid,
            )?;
        }
        Ok(Self {
            pin: content(&v)?,
            source: v,
            roster,
            cases,
            principal,
            model,
            roles,
        })
    }
}
