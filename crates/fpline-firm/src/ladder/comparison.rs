//! The parent comparison is a record at M1. The document owner reviews
//! meaning and coverage. Exact bytes, offsets and scope survive replay.
use super::ingest::{array, field, get};
use super::*;
use fpline_core::hash::sha256_bytes;
use fpline_units::rational::cmp_rational;
use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Explanation {
    EvergreenTreatment,
    EarlyTermination,
    SeasonalWeighting,
}
impl Explanation {
    fn label(self) -> &'static str {
        match self {
            Self::EvergreenTreatment => "evergreen_treatment",
            Self::EarlyTermination => "early_termination",
            Self::SeasonalWeighting => "seasonal_weighting",
        }
    }
}

/// Private source-owner mapping for a named, independently pinned filing.
/// Offsets are byte ranges [start, end). The years token must be a complete
/// decimal inside the cited statement. None for system denotes wider scope.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParentSelection {
    pub document: SourceSha256,
    pub filing: ScopeId,
    pub entities: BTreeSet<ScopeId>,
    pub system: Option<ScopeId>,
    pub period_end: CivilDate,
    pub measured_at: CivilDate,
    pub mdq_weighted: bool,
    pub statement: Range<usize>,
    pub years: Range<usize>,
    pub explanation: Option<(Explanation, Range<usize>)>,
}
fn span(range: &Range<usize>) -> V {
    V::Array(vec![count(range.start), count(range.end)])
}
fn read_span(v: &V) -> Result<Range<usize>> {
    let V::Array(pair) = v else {
        return Err(Error::Replay);
    };
    let [V::Number(from), V::Number(until)] = pair.as_slice() else {
        return Err(Error::Replay);
    };
    Ok(from.parse().map_err(|_| Error::Replay)?..until.parse().map_err(|_| Error::Replay)?)
}
fn excerpt<'a>(document: &'a [u8], at: &Range<usize>) -> Result<&'a str> {
    let section = document.get(at.clone()).ok_or(Error::Support)?;
    std::str::from_utf8(section)
        .ok()
        .filter(|s| !s.trim().is_empty())
        .ok_or(Error::Support)
}
impl ParentSelection {
    fn value(&self) -> V {
        object([
            ("document", text(self.document.to_hex())),
            ("filing", text(self.filing.as_str())),
            (
                "entities",
                V::Array(self.entities.iter().map(text).collect()),
            ),
            ("system", self.system.as_ref().map_or(V::Null, text)),
            ("period_end", text(self.period_end)),
            ("measured_at", text(self.measured_at)),
            ("mdq_weighted", V::Bool(self.mdq_weighted)),
            ("statement", span(&self.statement)),
            ("years", span(&self.years)),
            (
                "explanation",
                self.explanation.as_ref().map_or(V::Null, |(why, range)| {
                    object([("category", text(why.label())), ("location", span(range))])
                }),
            ),
        ])
    }
    pub fn canonical(&self) -> Result<Vec<u8>> {
        bytes(&self.value())
    }
    pub fn parse(raw: &[u8]) -> Result<Self> {
        let v = fpline_formats::json::parse(raw).map_err(|_| Error::Replay)?;
        let selection = Self {
            document: SourceSha256::parse_hex(field(&v, "document")?).map_err(|_| Error::Replay)?,
            filing: id(field(&v, "filing")?)?,
            entities: array(&v, "entities")?
                .iter()
                .map(|s| id(s.as_str().ok_or(Error::Replay)?))
                .collect::<Result<_>>()?,
            system: match get(&v, "system")? {
                V::Null => None,
                s => Some(id(s.as_str().ok_or(Error::Replay)?)?),
            },
            period_end: field(&v, "period_end")?
                .parse()
                .map_err(|_| Error::Replay)?,
            measured_at: field(&v, "measured_at")?
                .parse()
                .map_err(|_| Error::Replay)?,
            mdq_weighted: match get(&v, "mdq_weighted")? {
                V::Bool(b) => *b,
                _ => return Err(Error::Replay),
            },
            statement: read_span(get(&v, "statement")?)?,
            years: read_span(get(&v, "years")?)?,
            explanation: match get(&v, "explanation")? {
                V::Null => None,
                why => {
                    let category = match field(why, "category")? {
                        "evergreen_treatment" => Explanation::EvergreenTreatment,
                        "early_termination" => Explanation::EarlyTermination,
                        "seasonal_weighting" => Explanation::SeasonalWeighting,
                        _ => return Err(Error::Replay),
                    };
                    Some((category, read_span(get(why, "location")?)?))
                }
            },
        };
        if selection.canonical()? != raw {
            return Err(Error::Replay);
        }
        Ok(selection)
    }
}

#[derive(Clone, Copy)]
pub struct ParentProvenance {
    pub sha256: SourceSha256,
    pub receipt: Digest,
    pub terms: Digest,
    pub admission: Digest,
}
pub struct Disclosure {
    scope: ParentSelection,
    years: Rational,
    evidence: V,
}
impl Disclosure {
    /// The storage owner verifies acquisition, disclosure and availability
    /// at every read. This checks the corresponding extraction, not a grant.
    pub fn extract(doc: &[u8], review: &ParentSelection, pins: ParentProvenance) -> Result<Self> {
        if review.document != pins.sha256 || &sha256_bytes(doc) != pins.sha256.as_bytes() {
            return Err(Error::Replay);
        }
        for d in [pins.receipt, pins.terms, pins.admission] {
            nonzero(d)?;
        }
        let statement = excerpt(doc, &review.statement)?;
        let token = excerpt(doc, &review.years)?;
        let continuation = |b: &u8| b.is_ascii_digit() || matches!(*b, b'.' | b',' | b'-' | b'+');
        if review.statement.start > review.years.start
            || review.statement.end < review.years.end
            || review.statement == review.years
            || review
                .years
                .start
                .checked_sub(1)
                .and_then(|i| doc.get(i))
                .is_some_and(continuation)
            || doc.get(review.years.end).is_some_and(continuation)
        {
            return Err(Error::Support);
        }
        let years = decimal(token)?;
        let explanation = if let Some((_, range)) = &review.explanation {
            let why = excerpt(doc, range)?;
            if range.start < review.years.end && range.end > review.years.start {
                return Err(Error::Support);
            }
            text(hash(why.as_bytes()))
        } else {
            V::Null
        };
        let evidence = object([
            ("review", review.value()),
            ("years", number(years)),
            ("receipt", text(pins.receipt)),
            ("terms", text(pins.terms)),
            ("admission", text(pins.admission)),
            ("scope_evidence", text(hash(statement.as_bytes()))),
            ("explanation_evidence", explanation),
        ]);
        Ok(Self {
            scope: review.clone(),
            years,
            evidence,
        })
    }
}

impl Ladder {
    /// The denominator is one only for a like-for-like comparison.
    /// This never awards a gate, including for a small or perfect sample.
    pub fn compare(&self, parent: Option<&Disclosure>) -> Result<V> {
        let end = add_months(self.scope.quarter, 3)?
            .checked_add_days(-1)
            .map_err(|_| Error::Support)?;
        let mut result = None;
        let reason = match parent {
            None => "disclosure_unavailable",
            Some(p)
                if p.scope.system.as_ref() != Some(&self.scope.system)
                    || p.scope.entities.len() != 1
                    || !p
                        .scope
                        .entities
                        .iter()
                        .any(|e| e.as_str() == self.scope.entity()) =>
            {
                "entity_scope"
            }
            Some(p) if p.scope.period_end != end || p.scope.measured_at != self.scope.quarter => {
                "reporting_period"
            }
            Some(p) if !p.scope.mdq_weighted => "weighting",
            Some(_) if !self.complete => "incomplete_ladder",
            Some(p) => {
                let delta = self
                    .warcl
                    .checked_sub(p.years)
                    .map_err(|_| Error::Support)?;
                let delta = if delta.numerator() < 0 {
                    delta.checked_neg().map_err(|_| Error::Support)?
                } else {
                    delta
                };
                let within =
                    !cmp_rational(delta, Rational::new(3, 2).map_err(|_| Error::Support)?).is_gt();
                let over = cmp_rational(delta, Rational::from_integer(3)).is_gt();
                result = Some((delta, within, over && p.scope.explanation.is_none()));
                "aligned"
            }
        };
        Ok(object([
            ("gate", text("GATE-CAP-01")),
            ("class", text("record")),
            ("gating_from", text("M4")),
            (
                "thresholds",
                object([
                    ("minimum_pipelines", V::unsigned(10)),
                    ("minimum_within_pct", V::unsigned(70)),
                    ("kill_above_unexplained_pct", V::unsigned(50)),
                ]),
            ),
            ("snapshot", text(self.snapshot)),
            ("ladder_digest", text(pin(self.value())?)),
            ("period_end", text(end)),
            (
                "status",
                text(if result.is_some() {
                    "compared"
                } else {
                    "undecidable"
                }),
            ),
            ("reason", text(reason)),
            ("denominator", V::unsigned(u64::from(result.is_some()))),
            ("disclosure", parent.map_or(V::Null, |p| p.evidence.clone())),
            ("delta_years", result.map_or(V::Null, |r| number(r.0))),
            ("within_1_5", result.map_or(V::Null, |r| V::Bool(r.1))),
            (
                "over_3_unexplained",
                result.map_or(V::Null, |r| V::Bool(r.2)),
            ),
        ]))
    }
}
