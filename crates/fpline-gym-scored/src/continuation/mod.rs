//! D-24 for the preregistered finite fuel-expiry decision. All values are
//! exact dollars at the origin unless the field names a physical unit.
//! This module never reads an expected answer or issues a gate receipt.

use fpline_core::{Digest, hash::hash};
use fpline_formats::json::{Value as V, encode_sorted, parse};
use fpline_time::{CivilDate, Month};
pub use fpline_units::Rational as Q;
use fpline_units::rational::{cmp_rational as cmp, format_rational as fmt, parse_rational_str};
use std::collections::{BTreeMap, BTreeSet};

mod cash;
mod clocks;
mod decision;
mod fixtures;
mod market;
mod receipt;

pub use cash::{Cash, CashBook, Partition, Window};
pub use clocks::{ClockState, Evidence, Information, Notice};
pub use decision::{
    Action, Arm, Comparison, Cut, Evaluation, Path, Policy, Rule, Shock, Successor,
};
pub use fixtures::{Controls, Resets};
pub use receipt::PrescribedReplay;

/// Immutable input published before the independent answers (7c5fa1f2).
/// The registration contains the entire finite law and both policies.
pub const REGISTRATION: &str = "2b2db12ce7ea15d6303e30c4a3d02351ec2a64ba78bb7d565d86ac498b3c32be";
pub const RULE_VERSION: &str = "fpline.d24.fuel-expiry/1";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Hold {
    Registration,
    ArmState,
    Position,
    Evidence,
    Duty,
    Coverage,
    UnknownLaw,
    Tail,
    Feasibility,
    DuplicateCash,
    Settlement,
    Successor,
    RateSign,
    ReplayMismatch,
    Arithmetic,
}

impl Hold {
    /// Ineligibility alone is not a gateway refusal.
    pub const fn refusal(self) -> Option<u16> {
        match self {
            Self::ReplayMismatch => Some(614),
            _ => None,
        }
    }
    pub const fn control(self) -> &'static str {
        match self {
            Self::Registration => "registration_pin",
            Self::ArmState => "attained_state",
            Self::Position => "paired_position",
            Self::Evidence => "recorded_evidence",
            Self::Duty => "duty_continuity",
            Self::Coverage => "clock_coverage",
            Self::UnknownLaw => "qualified_residual",
            Self::Tail => "dollar_bound",
            Self::Feasibility => "continuing_feasibility",
            Self::DuplicateCash => "disjoint_cash",
            Self::Settlement => "settlement_partition",
            Self::Successor => "successor_stability",
            Self::RateSign => "uniform_sign",
            Self::ReplayMismatch => "replay_mismatch",
            Self::Arithmetic => "checked_arithmetic",
        }
    }
}

impl std::fmt::Display for Hold {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.control())
    }
}
impl std::error::Error for Hold {}
impl From<fpline_units::UnitError> for Hold {
    fn from(_: fpline_units::UnitError) -> Self {
        Self::Arithmetic
    }
}
impl From<fpline_time::TimeError> for Hold {
    fn from(_: fpline_time::TimeError) -> Self {
        Self::Coverage
    }
}

pub type Result<T> = std::result::Result<T, Hold>;
fn require(ok: bool, control: Hold) -> Result<()> {
    if ok { Ok(()) } else { Err(control) }
}
fn abs(x: Q) -> Result<Q> {
    if x.numerator() < 0 {
        Ok(x.checked_neg()?)
    } else {
        Ok(x)
    }
}

trait Fields {
    fn field(&self, name: &str) -> Result<&V>;
    fn text(&self, name: &str) -> Result<&str>;
    fn flag(&self, name: &str) -> Result<bool>;
    fn integer(&self, name: &str) -> Result<u32>;
    fn date(&self, name: &str) -> Result<CivilDate>;
    fn money(&self, name: &str) -> Result<Q>;
    fn rows(&self, name: &str) -> Result<&[V]>;
    fn amount(&self) -> Result<Q>;
}
impl Fields for V {
    fn field(&self, name: &str) -> Result<&V> {
        self.get(name).ok_or(Hold::Registration)
    }
    fn text(&self, name: &str) -> Result<&str> {
        self.field(name)?.as_str().ok_or(Hold::Registration)
    }
    fn flag(&self, name: &str) -> Result<bool> {
        match self.field(name)? {
            V::Bool(v) => Ok(*v),
            _ => Err(Hold::Registration),
        }
    }
    fn integer(&self, name: &str) -> Result<u32> {
        number(self.field(name)?)
    }
    fn date(&self, name: &str) -> Result<CivilDate> {
        self.text(name)?.parse().map_err(|_| Hold::Registration)
    }
    fn money(&self, name: &str) -> Result<Q> {
        self.field(name)?.amount()
    }
    fn rows(&self, name: &str) -> Result<&[V]> {
        match self.field(name)? {
            V::Array(v) if !v.is_empty() => Ok(v),
            _ => Err(Hold::Registration),
        }
    }
    fn amount(&self) -> Result<Q> {
        match self {
            V::Number(s) | V::String(s) => parse_rational_str(s).map_err(|_| Hold::Registration),
            _ => Err(Hold::Registration),
        }
    }
}
fn number(v: &V) -> Result<u32> {
    match v {
        V::Number(s) => s.parse().map_err(|_| Hold::Registration),
        _ => Err(Hold::Registration),
    }
}
fn obj<const N: usize>(fields: [(&str, V); N]) -> V {
    V::Object(fields.into_iter().map(|(k, v)| (k.to_owned(), v)).collect())
}
fn value(q: Q) -> V {
    V::string(fmt(q))
}
fn day(d: CivilDate) -> V {
    V::string(d.to_string())
}
fn fingerprint(body: &V) -> Result<Digest> {
    Ok(hash(&encode_sorted(body).map_err(|_| Hold::Registration)?))
}
fn pin(d: Digest) -> V {
    V::string(format!("blake3:{d}"))
}
fn months(date: CivilDate, add: u32) -> Result<CivilDate> {
    let m = Month::new(date.year(), date.month())?.checked_add_months(i64::from(add))?;
    Ok(CivilDate::new(
        m.year(),
        m.month(),
        date.day().min(m.end_inclusive().day()),
    )?)
}

#[derive(Debug)]
pub struct Frozen {
    card: V,
    window: Window,
    origin: CivilDate,
    rates: [Q; 3],
}

impl Frozen {
    /// This calculation has a prescribed population. It supplies neither
    /// authenticated RegCo decisions nor a stage or release disposition.
    fn evidence_scope(&self) -> Result<V> {
        Ok(obj([
            ("class", V::string("prescribed_synthetic_continuation")),
            ("registration", V::string(format!("blake3:{REGISTRATION}"))),
            ("event", self.event()?.field("id")?.clone()),
            ("rule", pin(self.rule_digest()?)),
            ("interval", self.comparison()?.field("interval")?.clone()),
            ("currency", V::string("USD")),
        ]))
    }
    pub fn open(bytes: &[u8]) -> Result<Self> {
        require(hash(bytes).to_hex() == REGISTRATION, Hold::Registration)?;
        let card = parse(bytes).map_err(|_| Hold::Registration)?;
        let cal = card.field("calendar")?;
        let origin = cal.date("origin")?;
        let window = Window::new(cal.integer("T")?, cal.integer("K")?)?;
        let rates = cal
            .rows("rates")?
            .iter()
            .map(Fields::amount)
            .collect::<Result<Vec<_>>>()?
            .try_into()
            .map_err(|_| Hold::Registration)?;
        Ok(Self {
            card,
            window,
            origin,
            rates,
        })
    }
    pub fn rates(&self) -> &[Q; 3] {
        &self.rates
    }
    pub fn window(&self) -> Window {
        self.window
    }
    pub fn origin(&self) -> CivilDate {
        self.origin
    }
    fn event(&self) -> Result<&V> {
        self.card.field("event")
    }
    fn comparison(&self) -> Result<&V> {
        self.card.field("comparison")
    }
    fn date_at(&self, year: u32) -> Result<CivilDate> {
        months(self.origin, year.checked_mul(12).ok_or(Hold::Coverage)?)
    }
    /// The selector must also have the authorized RegCo decision records,
    /// independent control evidence and its own stage disposition. The
    /// prescribed calculation by itself is never an admission.
    pub fn rule_digest(&self) -> Result<Digest> {
        fingerprint(&obj([
            ("authority", V::string(REGISTRATION)),
            ("clocks", self.card.field("clocks")?.clone()),
            ("version", V::string(RULE_VERSION)),
        ]))
    }
}
