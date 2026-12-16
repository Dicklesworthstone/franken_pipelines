//! Read a guarded Form 2 fuel panel. The annual roster and its release
//! assignment are the same ones used by the Page 520 census.
mod wire;

use crate::census_inputs::CensusRelease;
use crate::fuel_inputs::{FuelInputError, codec::atoms::*};
use crate::tariff_capture::{CaptureRead, Input, fuel_key};
use crate::{ServiceNode, ServiceReply, VerifiedSession};
use fpline_claim::{
    FilingAccuracyDeclaration, FilingLocator, FilingQName, FilingSelection, FilingValueView, Label,
    Projected, RecordError, ViewContext, project_filing_calculation,
};
use fpline_envelope::{ExitCode, JsonValue, json};
use fpline_prover::{Annual, ClauseReview, Error, Filed, FuelRetentionLedger, Slice, TariffBasis};
use fpline_ratebase::census::{
    CensusKey, CensusResult,
    source::{Page520Concepts, Page520Snapshot},
};
use fpline_tariff::capture::{CaptureSchedule, Rule};
use fpline_units::{BasisRow, Rational};
use std::collections::{BTreeMap, BTreeSet};

const VERB: &str = "prover.fuel.show";
type Mapping = [(String, FilingQName); 3];
pub(crate) type Mappings = BTreeMap<Option<String>, Mapping>;
const NAMES: [&str; 3] = ["fuel_used", "retained_fuel", "retained_lauf"];

/// An extension of the pinned snapshot, never a CLI argument. Each release
/// needs its own mapping. An old snapshot cannot prove a supplementary absence.
pub(crate) fn read_mappings(
    snapshot: &JsonValue,
    releases: &BTreeMap<String, CensusRelease>,
    canonical: &Page520Concepts,
    axis: &FilingQName,
) -> Result<Mappings, FuelInputError> {
    let mut maps = Mappings::new();
    let Some(entries) = snapshot.get("fuel_concepts") else {
        return Ok(maps);
    };
    let read = |value: &JsonValue, concepts: &Page520Concepts, system_axis: &FilingQName| {
        fields(value, &NAMES)?;
        let mut names = [
            system_axis,
            &concepts.receipts_16,
            &concepts.deliveries_30,
            &concepts.lauf_32,
            &concepts.filed_total_34,
        ]
        .into_iter()
        .cloned()
        .collect::<BTreeSet<_>>();
        let mut lines = ["16", "30", "32", "34"]
            .map(str::to_owned)
            .into_iter()
            .collect::<BTreeSet<_>>();
        let mut entry = |id: &str| {
            let item = get(value, id)?;
            fields(item, &["line", "concept"])?;
            let line = field(item, "line")?;
            let concept = read_name(get(item, "concept")?)?;
            if line.len() > 32
                || !line
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
                || !names.insert(concept.clone())
                || !lines.insert(line.to_owned())
            {
                return Err(FuelInputError::Invalid(
                    "ambiguous Page 520 fuel concept or line",
                ));
            }
            Ok((line.to_owned(), concept))
        };
        Ok::<_, FuelInputError>([entry(NAMES[0])?, entry(NAMES[1])?, entry(NAMES[2])?])
    };
    if releases.is_empty() {
        maps.insert(None, read(entries, canonical, axis)?);
    } else {
        fields(
            entries,
            &releases.keys().map(String::as_str).collect::<Vec<_>>(),
        )?;
        for (id, release) in releases {
            maps.insert(
                Some(id.clone()),
                read(
                    get(entries, id)?,
                    &release.taxonomy.concepts,
                    &release.taxonomy.system_axis,
                )?,
            );
        }
    }
    Ok(maps)
}

struct Evidence {
    selection: FilingSelection,
    address: JsonValue,
    coordinate: JsonValue,
}

pub(crate) struct Row {
    mapping: Option<Mapping>,
    // Map order, followed by deliveries (30) and the signed LAUF (32).
    cells: [Option<Evidence>; 5],
}

impl Row {
    pub(crate) fn slot(
        &self,
        element: &FilingQName,
        deliveries: &FilingQName,
        lu: &FilingQName,
    ) -> Option<usize> {
        if element == deliveries {
            return Some(3);
        }
        if element == lu {
            return Some(4);
        }
        self.mapping
            .as_ref()?
            .iter()
            .position(|(_, name)| name == element)
    }

    pub(crate) fn insert(
        &mut self,
        slot: usize,
        selection: FilingSelection,
        provenance: &JsonValue,
    ) -> Option<()> {
        let cell = self.cells.get_mut(slot)?;
        if cell.is_some() {
            return None;
        }
        *cell = Some(Evidence {
            selection,
            address: provenance.get("address")?.clone(),
            coordinate: provenance.get("coordinate")?.clone(),
        });
        Some(())
    }

    fn term(&self, index: usize, expected: &BasisRow) -> Result<Filed, Error> {
        let Some(source) = &self.cells[index] else {
            return Ok(if index < 3 && self.mapping.is_none() {
                Filed::Unmapped
            } else {
                Filed::Absent
            });
        };
        let fact = source.selection.fact();
        let (mantissa, scale, unit, basis) = match fact.value() {
            FilingValueView::ReportedQuantity {
                quantity,
                unit,
                basis,
                accuracy,
            } => {
                if accuracy.declaration() == FilingAccuracyDeclaration::Precision(0) {
                    return Err(Error::InvalidAmount);
                }
                (quantity.mantissa, quantity.scale, unit, basis)
            }
            FilingValueView::Quantity {
                quantity,
                unit,
                basis,
            } => (quantity.mantissa, quantity.scale, unit, basis),
            FilingValueView::Nil { .. } => return Ok(Filed::Nil(fact.id().clone())),
            _ => return Err(Error::InvalidAmount),
        };
        Filed::reported(
            fact.id().clone(),
            Rational::from_decimal(mantissa, scale)?,
            unit,
            basis,
            expected,
        )
    }

    fn annual(&self, basis: &BasisRow, synthetic: bool) -> Result<Annual, Error> {
        let retained = |index| {
            if !synthetic && self.mapping.is_some() {
                Ok(Filed::Withheld)
            } else {
                self.term(index, basis)
            }
        };
        Ok(Annual {
            fuel_used: self.term(0, basis)?,
            retained_fuel: retained(1)?,
            retained_lauf: retained(2)?,
            deliveries: self.term(3, basis)?,
            lu: self.term(4, basis)?,
        })
    }
}

#[derive(Default)]
pub(crate) struct Panel {
    pub(crate) review: Option<crate::fuel_manifest::handoff::Review>,
    pub(crate) synthetic_replay: bool,
    evidence: BTreeMap<CensusKey, Row>,
    projected: Option<Result<BTreeMap<CensusKey, Annual>, Error>>,
    basis: Option<BasisRow>,
}

impl Panel {
    pub(crate) fn start(&mut self, key: &CensusKey, mapping: Option<&Mapping>) -> &mut Row {
        self.evidence.entry(key.clone()).or_insert_with(|| Row {
            mapping: mapping.cloned(),
            cells: std::array::from_fn(|_| None),
        })
    }

    pub(crate) fn project(
        &mut self,
        snapshot: &Page520Snapshot,
        measured: &CensusResult,
        sender: &Label,
        context: &ViewContext<'_>,
    ) -> Option<()> {
        let mut selected = Vec::new();
        for (key, row) in &measured.rows {
            for cell in self.evidence.get(key)?.cells.iter().flatten() {
                let selection = &cell.selection;
                if selection.scope() != &snapshot.decision
                    || selection.cut() != &snapshot.cut
                    || selection.mode() != snapshot.read_mode
                    || selection.fact().source_sha256() != row.filing.source
                    || selection.fact().filing_id() != &row.filing.filing_id
                {
                    return None;
                }
                selected.push(selection);
            }
        }
        let Projected::Visible(Ok(annual)) = project_filing_calculation(
            &snapshot.decision.world,
            &selected,
            &[&snapshot.restrictions],
            sender,
            context,
            || {
                Ok::<_, RecordError>(
                    measured
                        .rows
                        .keys()
                        .map(|key| {
                            self.evidence[key]
                                .annual(&snapshot.basis, self.synthetic_replay)
                                .map(|value| (key.clone(), value))
                        })
                        .collect(),
                )
            },
        )
        .ok()?
        else {
            return None;
        };
        self.projected = Some(annual);
        self.basis = Some(snapshot.basis.clone());
        Some(())
    }
}

fn period(value: &str) -> Option<(i32, Slice)> {
    let (year, slice) = match value.split_once('-') {
        None => (value, Slice::Annual),
        Some((year, month))
            if month.len() == 2
                && month.bytes().all(|c| c.is_ascii_digit())
                && (1..=12).contains(&month.parse::<u8>().ok()?) =>
        {
            (year, Slice::Month)
        }
        _ => return None,
    };
    let year = year
        .parse::<i32>()
        .ok()
        .filter(|n| (2021..=2025).contains(n))?;
    (value == year.to_string() || value.starts_with(&format!("{year}-"))).then_some((year, slice))
}

pub(crate) struct AnnualReview {
    pub(crate) citation: Option<JsonValue>,
    pub(crate) synthetic: bool,
}

/// The aggregate retains only the mechanism of each fully supported
/// in-kind year. Detailed legal citations belong to the requested CID.
#[derive(Default)]
struct AnnualCaptures {
    requested: Option<CaptureSchedule>,
    classified: BTreeMap<String, Mechanism>,
}

#[derive(Clone, Copy)]
enum Mechanism {
    Fixed,
    Tracker,
    Mixed,
}

impl AnnualCaptures {
    fn resolve<'a>(
        panel: &Panel,
        measured: &CensusResult,
        requested: &str,
        year: i32,
        principal: &fpline_claim::ScopeId,
        mappings: &BTreeMap<(fpline_claim::ScopeId, fpline_claim::ScopeId), Input>,
        open: impl FnOnce() -> Option<CaptureRead<'a>>,
    ) -> Option<Self> {
        let mut result = Self::default();
        let roster: BTreeSet<_> = measured
            .rows
            .keys()
            .filter(|k| k.year == year)
            .map(|k| k.cid.as_str())
            .collect();
        if !roster.contains(requested) {
            return None;
        }
        let candidates = mappings.iter().filter_map(|((reader, term), input)| {
            let (cid, y) = fuel_key(term.as_str())?;
            (reader == principal && y == year && roster.contains(cid)).then_some((cid, term, input))
        });
        let mut candidates = candidates.peekable();
        if candidates.peek().is_none() {
            return Some(result);
        }
        let authority = open();
        for (cid, term, input) in candidates {
            let basis = panel.review.as_ref().and_then(|r| r.basis(cid, year));
            let in_kind = matches!(
                basis,
                Some(TariffBasis::Reviewed {
                    disposition: ClauseReview::Captured,
                    ..
                })
            );
            if !in_kind && cid != requested {
                continue;
            }
            let resolved = authority.as_ref().and_then(|read| {
                let citation = panel.review.as_ref()?.citation(cid, year)?;
                read.resolve(input, term, Some(&citation))?.ok()
            });
            let Some(schedule) = resolved else {
                // An unreadable peer remains in the full unknown denominator.
                // The requested row must never fall back past a failed mapping.
                if cid == requested {
                    return None;
                }
                continue;
            };
            if in_kind {
                let parts = schedule.periods();
                let class = if parts.iter().all(|cat| cat.rule() == Rule::FixedRetention) {
                    Mechanism::Fixed
                } else if parts.iter().all(|cat| cat.rule() == Rule::Tracker) {
                    Mechanism::Tracker
                } else {
                    Mechanism::Mixed
                };
                result.classified.insert(cid.to_owned(), class);
            }
            if cid == requested {
                result.requested = Some(schedule);
            }
        }
        Some(result)
    }
}

/// Resolve a single annual ledger row under the caller's existing clock,
/// disclosure grants and anchor. Reuse the full denominator and basis checks.
pub(crate) fn annual_review(
    node: &ServiceNode,
    input: &crate::census_capture::Page520KnownAnswer,
    anchor: &fpline_ledger::Anchor,
    registry: &fpline_units::Registry,
    context: &ViewContext<'_>,
    cid: &str,
    year: i32,
) -> Option<AnnualReview> {
    let mut panel = Panel::default();
    let (measured, comparison) = crate::census_resolve::resolve_with(
        node,
        input,
        anchor,
        registry,
        context,
        Some(&mut panel),
    )?;
    let synthetic = panel.synthetic_replay;
    let (mut data, _) = wire::render(
        panel,
        &measured,
        &comparison,
        cid,
        year,
        &year.to_string(),
        Slice::Annual,
        &AnnualCaptures::default(),
    )?
    .ok()?;
    Some(AnnualReview {
        citation: data.remove("tariff_review"),
        synthetic,
    })
}

impl ServiceNode {
    pub(crate) fn run_retention(
        &self,
        session: &VerifiedSession,
        args: &BTreeMap<String, JsonValue>,
    ) -> ServiceReply {
        let invalid = || {
            self.reply_refusal_for(Some(session),Some("CELL-FIL"),VERB,201,"InvalidFuelSelection",
            "Use --system C followed by six digits and --period YYYY or YYYY-MM within 2021 through 2025. Only evidence selectors are accepted.",
            ExitCode::Usage,vec![])
        };
        let Some(cid) = args.get("system").and_then(JsonValue::as_str) else {
            return invalid();
        };
        let Some(requested) = args.get("period").and_then(JsonValue::as_str) else {
            return invalid();
        };
        let Some((year, slice)) = period(requested) else {
            return invalid();
        };
        if !cid
            .strip_prefix('C')
            .is_some_and(|s| s.len() == 6 && s.bytes().all(|b| b.is_ascii_digit()))
            || args.keys().any(|k| {
                !matches!(
                    k.as_str(),
                    "system" | "period" | "as_of" | "allow_older_cut"
                )
            })
        {
            return invalid();
        }
        let older = match args.get("allow_older_cut") {
            None | Some(JsonValue::Null) => false,
            Some(JsonValue::Bool(b)) => *b,
            _ => return invalid(),
        };
        let cut = match self.filing_read_cut(session, VERB, args, older) {
            Ok(value) => value,
            Err(reply) => return *reply,
        };
        let unavailable = || {
            self.filing_reply_at_cut(self.reply_refusal_for(Some(session),Some("CELL-FIL"),VERB,270,
            "IndependentReceiptRequired","The selected annual filing evidence and matching Page 520 panel are unavailable under the current policy at this cut.",
            ExitCode::DomainLaw,vec![]),&cut)
        };
        let Some(anchor) = self.anchor_at(&cut.anchor_id) else {
            return unavailable();
        };
        let run =
            self.with_filing_read_context(session, VERB, |registry, reader, context, _, _| {
                let input = self
                    .filing_reads
                    .as_ref()?
                    .census_panels
                    .iter()
                    .find(|i| i.scope == reader.scope)?;
                let mut panel = Panel::default();
                let (measured, comparison) = crate::census_resolve::resolve_with(
                    self,
                    input,
                    anchor,
                    registry,
                    context,
                    Some(&mut panel),
                )?;
                let principal = fpline_claim::ScopeId::parse(&session.principal_id).ok()?;
                let captures = AnnualCaptures::resolve(
                    &panel,
                    &measured,
                    cid,
                    year,
                    &principal,
                    &self.filing_reads.as_ref()?.tariff_captures,
                    || CaptureRead::new(self, anchor, registry, &reader.scope, context),
                )?;
                wire::render(
                    panel,
                    &measured,
                    &comparison,
                    cid,
                    year,
                    requested,
                    slice,
                    &captures,
                )
            });
        let (mut data, mut human) = match run {
            Err(reply) => return self.filing_reply_at_cut(*reply, &cut),
            Ok(None) => return unavailable(),
            Ok(Some(Err(error))) => {
                let (code, name) = match error {
                    Error::UnknownUnit => (184, "UndeclaredUnit"),
                    Error::NeedsHeatingValue => (181, "HeatingValueOrEosMismatch"),
                    Error::BasisMismatch => (180, "BasisMismatch"),
                    _ => return unavailable(),
                };
                return self.filing_reply_at_cut(
                    self.reply_refusal_for(
                        Some(session),
                        Some("CELL-FIL"),
                        VERB,
                        code,
                        name,
                        "Fuel evidence requires integral Dth on the pinned energy basis.",
                        ExitCode::DomainLaw,
                        vec![],
                    ),
                    &cut,
                );
            }
            Ok(Some(Ok(data))) => data,
        };
        let term = format!("fuel.{cid}.{year}");
        human.push_str(&format!(
            "\nAnnual entitlement · fpline tariff capture show --term {term} --as-of {} --allow-older-cut",
            cut.anchor_id
        ));
        data.insert("tariff_capture_term".into(), text(term));
        if !json::encode_object(&data).is_ok_and(|b| b.len() <= 768 * 1024) {
            return self.filing_reply_at_cut(invalid(), &cut);
        }
        self.reply_ok(VERB, Some(cut.anchor_id), data, human)
    }
}
