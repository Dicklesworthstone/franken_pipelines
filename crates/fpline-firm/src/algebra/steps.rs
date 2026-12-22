//! Piecewise-constant daily quantities on the instant axis.
use super::*;

/// A daily quantity that changes only at instants, and is zero outside its
/// pieces. The pieces are ordered, disjoint and nonzero, and touching pieces
/// differ, so equal functions are equal values.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Steps(Vec<(TimeInterval, Q)>);

impl Steps {
    pub fn flat(over: TimeInterval, daily: Q) -> Self {
        Self::tidy(vec![(over, daily)])
    }

    /// Seasonal quantities: ordered or not, but never overlapping.
    pub fn seasonal(mut pieces: Vec<(TimeInterval, Q)>) -> Result<Self> {
        pieces.sort_by_key(|(over, _)| over.start());
        if pieces.windows(2).any(|w| w[0].0.end() > w[1].0.start()) {
            return Err(Error::Support);
        }
        Ok(Self::tidy(pieces))
    }

    fn tidy(pieces: Vec<(TimeInterval, Q)>) -> Self {
        let mut out: Vec<(TimeInterval, Q)> = Vec::with_capacity(pieces.len());
        for (over, q) in pieces.into_iter().filter(|(_, q)| *q != Q::ZERO) {
            if let Some((last, same)) = out.last_mut()
                && *same == q
                && last.end() == over.start()
                && let Ok(joined) = TimeInterval::new(last.start(), over.end())
            {
                *last = joined;
            } else {
                out.push((over, q));
            }
        }
        Self(out)
    }

    pub fn pieces(&self) -> &[(TimeInterval, Q)] {
        &self.0
    }

    pub fn at(&self, t: Instant) -> Q {
        let i = self.0.partition_point(|(over, _)| over.end() <= t);
        self.0
            .get(i)
            .filter(|(over, _)| over.contains(t))
            .map_or(Q::ZERO, |(_, q)| *q)
    }

    /// Combine two functions on the partition both of them induce.
    fn merge(&self, other: &Self, f: impl Fn(Q, Q) -> Result<Q>) -> Result<Self> {
        let cuts: BTreeSet<Instant> = self
            .0
            .iter()
            .chain(&other.0)
            .flat_map(|(over, _)| [over.start(), over.end()])
            .collect();
        let mut out = Vec::with_capacity(cuts.len());
        for (from, until) in cuts.iter().zip(cuts.iter().skip(1)) {
            out.push((span(*from, *until)?, f(self.at(*from), other.at(*from))?));
        }
        Ok(Self::tidy(out))
    }
    pub fn plus(&self, other: &Self) -> Result<Self> {
        self.merge(other, plus)
    }
    pub fn minus(&self, other: &Self) -> Result<Self> {
        self.merge(other, minus)
    }
    /// The larger quantity at each instant.
    pub fn larger(&self, other: &Self) -> Result<Self> {
        self.merge(other, |a, b| Ok(larger(a, b)))
    }

    /// The same function inside `over`, zero outside it.
    pub fn within(&self, over: TimeInterval) -> Self {
        Self::tidy(
            self.0
                .iter()
                .filter_map(|(piece, q)| Some((piece.intersection(over)?, *q)))
                .collect(),
        )
    }

    /// The lowest quantity anywhere in `over`, counting uncovered time as zero.
    pub fn least(&self, over: TimeInterval) -> Q {
        let inside = self.within(over);
        let covered: i64 = inside.0.iter().map(|(piece, _)| piece.seconds()).sum();
        let gap = (covered < over.seconds()).then_some(Q::ZERO);
        inside
            .0
            .iter()
            .map(|(_, q)| *q)
            .chain(gap)
            .reduce(smaller)
            .unwrap_or(Q::ZERO)
    }

    /// The highest quantity at any instant.
    pub fn most(&self) -> Q {
        self.0.iter().map(|(_, q)| *q).fold(Q::ZERO, larger)
    }

    pub fn is_negative_anywhere(&self) -> bool {
        self.0.iter().any(|(_, q)| q.numerator() < 0)
    }

    /// The gas day's total, each piece contributing its share of the day.
    pub fn on(&self, day: &GasDay) -> Result<Q> {
        let length = whole(day.duration_seconds());
        self.within(day.span())
            .0
            .iter()
            .try_fold(Q::ZERO, |total, (piece, q)| {
                plus(total, ratio(times(*q, whole(piece.seconds()))?, length)?)
            })
    }

    pub(crate) fn value(&self) -> V {
        V::Array(
            self.0
                .iter()
                .map(|(over, q)| {
                    object([
                        ("from", instant(over.start())),
                        ("until", instant(over.end())),
                        ("daily", number(*q)),
                    ])
                })
                .collect(),
        )
    }
}
