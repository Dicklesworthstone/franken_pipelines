//! BD-162. Read through a retained CELL-MEAS head. Configuration selects
//! the boundary and assumptions, never the measured amounts or vintages.
use crate::daemon::{ServiceNode, ServiceReply};
use crate::session::{ServiceRoleCap, VerifiedSession};
use fpline_core::{
    Digest, WorldId,
    hash::{hash, sha256_bytes},
};
use fpline_envelope::{ExitCode, JsonValue as J, json};
use fpline_formats::trench_m1::MeasVintageDelta;
use fpline_ledger::ContextId;
use fpline_prover::{
    Screen,
    meters::{AXES, Estimate, Parity, UNIDENTIFIED},
};
use fpline_registry::{EvidenceOrigin, HashAlgorithm, Registry, ToleranceKind};
use fpline_units::{
    Rational as Q,
    rational::{cmp_rational, format_rational},
};
use std::collections::{BTreeMap, BTreeSet};

type Map = BTreeMap<String, J>;
mod billing;
mod neutral;
mod plan;
mod ppa;
pub(crate) use plan::{Plan, amount, fields, token};

impl Plan {
    pub(crate) fn digest(&self) -> Digest {
        self.digest
    }

    // Validate the entire ordered boundary. Valid tickets from unrelated
    // systems can have identical amounts and still belong to different trackers.
    pub(crate) fn covers_station(&self, day: &str, basis: &str, points: &[String; 4]) -> bool {
        self.periods.values().any(|p| {
            &p.points == points
                && p.basis == basis
                && p.days.binary_search_by(|d| d.as_str().cmp(day)).is_ok()
        })
    }
}

const TOLERANCES: &str = include_str!("../../../registries/tolerances.toml");
const EXAMPLE: &[u8] = include_bytes!("../../../fixtures/prover/ka_meas_01.json");

fn quantity(q: Q) -> J {
    J::string(format_rational(q))
}
fn vector(v: [Q; 4]) -> J {
    J::Object(
        AXES.into_iter()
            .zip(v)
            .map(|(k, n)| (k.to_owned(), quantity(n)))
            .collect(),
    )
}
fn names(v: &[&str]) -> J {
    J::Array(v.iter().copied().map(J::string).collect())
}

fn calibration(registry: &str, fixture: &[u8]) -> Option<J> {
    let r = Registry::load("tolerances", registry).ok()?;
    let digest = fpline_formats::hex::encode(&sha256_bytes(fixture));
    let mut evidence = Map::new();
    let mut tolerance = |id: &str, qoi: &str, max: Q| {
        let row = r.tolerance(id).ok()?;
        let bound = Q::new(row.value.numerator(), row.value.denominator()).ok()?;
        if row.kind != ToleranceKind::Absolute
            || row.qoi != qoi
            || row.source.reference != "KA-MEAS-01"
            || row.source.origin != EvidenceOrigin::Synthetic
            || row.source.digest.algorithm != HashAlgorithm::Sha256
            || row.source.digest.hex != digest
            || cmp_rational(bound, max).is_gt()
        {
            return None;
        }
        evidence.insert(id.to_owned(), J::string(row.content_digest().to_hex()));
        Some(bound)
    };
    let adjustment = tolerance(
        "TOL-MEAS-01-ADJUSTMENT",
        "meter-adjustment-dth",
        Q::from_integer(1),
    )?;
    let chi = tolerance(
        "TOL-MEAS-01-CHI2",
        "meter-balance-chi-square",
        Q::new(1, 1000).ok()?,
    )?;
    let example = json::parse(fixture).ok()?;
    if example.get("case")?.as_str()? != "KA-MEAS-01" || example.get("axes")? != &names(&AXES) {
        return None;
    }
    let values = |k: &str| -> Option<[Q; 4]> {
        let J::Array(v) = example.get(k)? else {
            return None;
        };
        v.iter()
            .map(plan::amount)
            .collect::<Option<Vec<_>>>()?
            .try_into()
            .ok()
    };
    let fit = Parity::measure(values("observed_dth")?)
        .ok()?
        .reconcile(values("sigma_dth")?)
        .ok()?;
    let within = |actual: Q, expected: Q, tol: Q| {
        let d = actual.checked_sub(expected).ok()?;
        let abs = if d.numerator() < 0 {
            d.checked_neg().ok()?
        } else {
            d
        };
        cmp_rational(abs, tol).is_le().then_some(())
    };
    for (a, b) in fit.adjustment.into_iter().zip(values("adjustment_dth")?) {
        within(a, b, adjustment)?;
    }
    within(
        fit.chi_square,
        plan::amount(example.get("chi_square")?)?,
        chi,
    )?;
    evidence.insert("fixture_sha256".into(), J::string(digest));
    Some(J::Object(evidence))
}

fn estimate(fit: Estimate, sigma: [Q; 4], evidence: J) -> J {
    let v = fit.balance_variance;
    J::Object(Map::from([
        ("calibration".into(), evidence),
        ("sigma_dth".into(), vector(sigma)),
        ("balance_variance_dth2".into(), quantity(v)),
        (
            "balance_sigma_floor_dth".into(),
            J::string(
                (v.numerator().unsigned_abs() / v.denominator())
                    .isqrt()
                    .to_string(),
            ),
        ),
        ("chi_square".into(), quantity(fit.chi_square)),
        ("degrees_of_freedom".into(), J::unsigned(1)),
        ("adjustment_dth".into(), vector(fit.adjustment)),
        ("estimate_dth".into(), vector(fit.reconciled)),
        ("axis_order".into(), names(&AXES)),
        (
            "covariance_dth2".into(),
            J::Array(
                fit.covariance
                    .into_iter()
                    .map(|row| J::Array(row.into_iter().map(quantity).collect()))
                    .collect(),
            ),
        ),
        ("binding".into(), J::Bool(false)),
    ]))
}

fn fuel(boundary: &plan::Period, physical: &Parity, pin: Digest) -> Option<J> {
    let mut row = Map::from([
        ("basis_status".into(), J::string("missing_basis")),
        ("fuel_used_dth".into(), quantity(physical.observed()[2])),
        ("lu_dth".into(), quantity(physical.residual)),
        ("actual_dth".into(), quantity(physical.actual)),
        ("filed".into(), J::Null),
        ("rate_ref".into(), J::Null),
        ("true_up_posted".into(), J::Null),
        ("tracker_balance_dth".into(), J::Null),
        ("assumed_tariff".into(), J::Null),
        ("retained_dth".into(), J::Null),
        ("difference_dth".into(), J::Null),
    ]);
    let Some(s) = &boundary.scenario else {
        return Some(J::Object(row));
    };
    let (status, position) = match &s.position {
        None if !s.tracker => ("not_applicable", None),
        None => ("absent", None),
        Some((d, _)) if *d != pin => ("stale", None),
        Some((_, t)) if t.true_up_posted.is_none() => ("missing_true_up", None),
        Some((_, t)) => ("present", Some(t)),
    };
    let a = physical.assess(s.on_receipts, &s.zones, position).ok()?;
    row.insert("basis_status".into(), J::string("synthetic_assumption"));
    row.insert("assumed_tariff".into(), s.source.clone());
    row.insert("determinant_dth".into(), quantity(a.determinant));
    row.insert("retained_dth".into(), quantity(a.retained));
    row.insert("difference_dth".into(), quantity(a.difference));
    row.insert("assumed_position_status".into(), J::string(status));
    row.insert(
        "assumed_beneficiary".into(),
        J::string(if s.tracker { "shippers" } else { "owner" }),
    );
    row.insert(
        "assumed_closing_credit_dth".into(),
        a.credit.map_or(J::Null, quantity),
    );
    if let Some(t) = position {
        let u = t.true_up_posted.as_ref()?;
        row.insert(
            "assumed_position".into(),
            J::Object(Map::from([
                ("opening_credit_dth".into(), quantity(t.opening_credit)),
                ("settled_credit_dth".into(), quantity(t.separately_settled)),
                ("true_up_ref".into(), J::string(u.reference.as_str())),
                ("true_up_dth".into(), quantity(u.dth)),
            ])),
        );
    }
    Some(J::Object(row))
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ReadError {
    Expired,
    Allocation,
    Method,
    Tolerance,
    Support,
    GasDay,
    Superseded,
    Missing,
    Vintage,
    Evidence,
    Basis,
    Arithmetic,
}
use ReadError::*;

// Keep the existing physical pin stable while a correction is under review.
// An adopted replacement changes the ticket itself and therefore the pin.
fn measurement_identity(
    plan: &Plan,
    system: &str,
    period: &str,
    basis: &str,
    mut tickets: J,
) -> Result<(Map, Digest), ReadError> {
    let mut windows = Vec::new();
    if let J::Array(rows) = &mut tickets {
        for (index, row) in rows.iter_mut().enumerate() {
            if let J::Object(ticket) = row
                && let Some(w) = ticket.remove("correction_window")
            {
                windows.push((index, w));
            }
        }
    }
    let identity = J::Object(Map::from([
        ("system".into(), J::string(system)),
        ("period".into(), J::string(period)),
        ("world".into(), J::string(plan.world.to_string())),
        ("basis".into(), J::string(basis)),
        ("tickets".into(), tickets),
    ]));
    let pin = hash(&json::encode(&identity).map_err(|_| Arithmetic)?);
    let J::Object(mut data) = identity else {
        return Err(Evidence);
    };
    let Some(J::Array(rows)) = data.get_mut("tickets") else {
        return Err(Evidence);
    };
    for (i, w) in windows {
        let J::Object(ticket) = &mut rows[i] else {
            return Err(Evidence);
        };
        ticket.insert("correction_window".into(), w);
    }
    Ok((data, pin))
}

impl ServiceNode {
    pub(crate) fn has_verified_meter_source(&self, ticket: &MeasVintageDelta) -> bool {
        self.verify_meter_source(ticket).is_ok()
    }

    fn verify_meter_source(&self, v: &MeasVintageDelta) -> Result<(), ReadError> {
        let (manifest, raw) = self
            .cas
            .get_verified(v.source_cas_digest)
            .map_err(|_| Evidence)?;
        let prov = manifest.provenance.ok_or(Evidence)?;
        if prov.source_key != format!("meas:{}", v.point_id)
            || prov.parser_id != "fpline-meas-writer"
            || raw
                != crate::meas_ep::meter_evidence(
                    &v.claim_id,
                    &v.point_id,
                    &v.gas_day,
                    v.vintage,
                    &v.quantity,
                )
        {
            return Err(Evidence);
        }
        Ok(())
    }

    fn read_tickets(&self, period: &plan::Period, cap: u64) -> Result<(Parity, J), ReadError> {
        let links = period.links.as_ref().map_err(|e| *e)?;
        let mut active = BTreeMap::<(usize, usize), (MeasVintageDelta, Digest)>::new();
        let mut history = BTreeMap::<(usize, usize), Vec<MeasVintageDelta>>::new();
        let mut claims = BTreeSet::new();
        for batch in self
            .ledger
            .batches_for(ContextId::CellMeas)
            .iter()
            .take_while(|b| b.seq <= cap)
        {
            for delta in batch
                .deltas
                .iter()
                .filter(|d| d.kind.starts_with("meas.vintage"))
            {
                let (v, _) = MeasVintageDelta::decode_frame(&delta.payload).map_err(|_| Vintage)?;
                let Some(axis) = period.points.iter().position(|p| *p == v.point_id) else {
                    continue;
                };
                let Ok(day) = period.days.binary_search(&v.gas_day) else {
                    continue;
                };
                let key = (day, axis);
                let prev = active.get(&key).map(|(p, _)| p.vintage);
                if v.supersedes_vintage != prev
                    || v.vintage.checked_sub(1) != prev
                    || delta.subject != v.vintage_subject()
                    || !claims.insert(v.claim_id.clone())
                {
                    return Err(Vintage);
                }
                if delta.cas_root != Some(v.source_cas_digest) {
                    return Err(Evidence);
                }
                if let Some((prior, _)) = active.insert(key, (v, hash(&delta.payload)))
                    && links.contains_key(&key)
                {
                    self.verify_meter_source(&prior)?;
                    history.entry(key).or_default().push(prior);
                }
            }
        }
        if active.len() != period.days.len() * AXES.len() {
            return Err(Missing);
        }
        let mut observed = [Q::ZERO; 4];
        let mut tickets = Vec::with_capacity(active.len());
        let duties = self.measurement_duties_at(cap)?;
        for ((day, axis), (v, record)) in active {
            let neutral = match links.get(&(day, axis)) {
                None => J::Null,
                Some(link) => link.replay(
                    history.get(&(day, axis)).map_or(&[], Vec::as_slice),
                    &v,
                    self.allocation_window(&v)?,
                )?,
            };
            let q = &v.quantity;
            if q.kind != "Dth"
                || q.basis != period.basis
                || q.currency.is_some()
                || (axis != 3 && q.mantissa < 0)
            {
                return Err(Basis);
            }
            self.verify_meter_source(&v)?;
            let amount = Q::from_decimal(q.mantissa, q.scale).map_err(|_| Arithmetic)?;
            observed[axis] = observed[axis].checked_add(amount).map_err(|_| Arithmetic)?;
            let window = self.meter_window(&v, &duties)?;
            let mut ticket = Map::from([
                ("neutral".into(), neutral),
                ("axis".into(), J::string(AXES[axis])),
                ("day".into(), J::string(v.gas_day)),
                ("point".into(), J::string(v.point_id)),
                ("vintage".into(), J::unsigned(u64::from(v.vintage))),
                ("claim_id".into(), J::string(v.claim_id)),
                ("dth".into(), quantity(amount)),
                ("record_digest".into(), J::string(record.to_hex())),
                (
                    "source_root".into(),
                    J::string(v.source_cas_digest.to_hex()),
                ),
            ]);
            if let Some(w) = window {
                ticket.insert("correction_window".into(), w);
            }
            tickets.push(J::Object(ticket));
        }
        Ok((
            Parity::measure(observed).map_err(|_| Arithmetic)?,
            J::Array(tickets),
        ))
    }

    pub(crate) fn run_meters(
        &self,
        session: &VerifiedSession,
        verb: &str,
        args: &Map,
    ) -> ServiceReply {
        if let Err(e) = self
            .sessions
            .require_role(session, ServiceRoleCap::OperatorRead)
        {
            return self.reply_auth_err(verb, &e);
        }
        let deny =
            |code, title, msg, exit| self.reply_refusal(verb, code, title, msg, exit, vec![]);
        let invalid = || {
            deny(
                201,
                "InvalidMeterQuery",
                "Select a configured synthetic system and period. Only E0 and E1 are available.",
                ExitCode::Usage,
            )
        };
        let arithmetic = || {
            deny(
                201,
                "InvalidMeterAmount",
                "Check rates, zone shares and the exact quantity range.",
                ExitCode::DomainLaw,
            )
        };
        let tolerance = || {
            deny(
                187,
                "ToleranceUnregistered",
                "KA-MEAS-01 requires pinned, passing adjustment and chi-square tolerances.",
                ExitCode::DomainLaw,
            )
        };
        let is_fuel = verb == "prover.fuel.show";
        if args.contains_key("tolerance") {
            return tolerance();
        }
        if args.contains_key("vintage") {
            return deny(
                141,
                "ClosedVintageMutation",
                "A diagnostic cannot replace the selected vintage. Commit a correction to CELL-MEAS.",
                ExitCode::DomainLaw,
            );
        }
        if args.keys().any(|k| {
            !matches!(k.as_str(), "system" | "period" | "as_of")
                && (is_fuel || !matches!(k.as_str(), "level" | "use"))
        }) || args.values().any(|v| v.as_str().is_none())
        {
            return invalid();
        }
        let arg = |k: &str| args.get(k).and_then(J::as_str);
        let (Some(system), Some(period)) = (arg("system"), arg("period")) else {
            return invalid();
        };
        let level = if is_fuel {
            "E0"
        } else {
            arg("level").unwrap_or("")
        };
        if !matches!(level, "E0" | "E1") {
            return invalid();
        }
        match arg("use") {
            Some("attribute") => {
                return deny(
                    104,
                    "NonIdentifiable",
                    "One balance cannot separate physical_loss, receipt_bias, delivery_bias, fuel_bias or inventory_error.",
                    ExitCode::DomainLaw,
                );
            }
            Some("allocate") => {
                return deny(
                    144,
                    "PosteriorAsBinding",
                    "An estimate cannot be used as a ticket or allocation.",
                    ExitCode::DomainLaw,
                );
            }
            Some("adjust") => {
                return deny(
                    146,
                    "CloseSeekingAction",
                    "A residual cannot justify adjusting a ticket or allocation to close a balance.",
                    ExitCode::DomainLaw,
                );
            }
            Some("sealed") => {
                return deny(
                    650,
                    "SealedMeasurementQuery",
                    "Only observed measurements are available.",
                    ExitCode::Authorization,
                );
            }
            None | Some("diagnostic") => {}
            _ => return invalid(),
        }
        let Some(plan) = self
            .meter_plan
            .as_ref()
            .filter(|p| p.world == session.world)
        else {
            return deny(
                201,
                "MissingMeterPlan",
                "No synthetic boundary is installed for this world.",
                ExitCode::DomainLaw,
            );
        };
        let Some(boundary) = plan.periods.get(&(system.to_owned(), period.to_owned())) else {
            return deny(
                201,
                "MissingMeterBoundary",
                "No such system and period in the pinned plan.",
                ExitCode::DomainLaw,
            );
        };
        let stale = || {
            deny(
                561,
                "StaleAnchor",
                "Choose a retained measurement anchor.",
                ExitCode::Conflict,
            )
        };
        if arg("as_of").is_none() && self.anchor_lags_context(ContextId::CellMeas) {
            return stale();
        }
        let Some(id) = arg("as_of").or(self.latest_anchor_id.as_deref()) else {
            return stale();
        };
        let Some(anchor) = self.anchor_at(id) else {
            return stale();
        };
        let cap = anchor
            .contexts
            .get(&ContextId::CellMeas)
            .map_or(0, |h| h.seq);
        let (physical, tickets) = match self.read_tickets(boundary, cap) {
            Err(Superseded) => {
                return deny(
                    561,
                    "StaleAnchor",
                    "The allocation cites a different measurement vintage or source root.",
                    ExitCode::Conflict,
                );
            }
            Err(Support) => {
                return deny(
                    103,
                    "SupportMismatch",
                    "The cited records cover a different measurement point or system.",
                    ExitCode::DomainLaw,
                );
            }
            Err(GasDay) => {
                return deny(
                    186,
                    "GasDayBoundaryMismatch",
                    "The cited records cross a gas-day boundary.",
                    ExitCode::DomainLaw,
                );
            }
            Err(Expired) => {
                return deny(
                    206,
                    "Stale",
                    "The meter verification expired at this cut.",
                    ExitCode::DomainLaw,
                );
            }
            Err(Method) => {
                return deny(
                    145,
                    "MethodNotInPda",
                    "Check the rule, determinants and authorized ranks of the synthetic allocation.",
                    ExitCode::DomainLaw,
                );
            }
            Err(Tolerance) => {
                return deny(
                    187,
                    "ToleranceUnregistered",
                    "The allocation identity requires its registered exact comparison.",
                    ExitCode::DomainLaw,
                );
            }
            Err(Allocation) => {
                return deny(
                    101,
                    "AllocationIncomplete",
                    "The cited measurement and binding allocation do not cover the selected ticket vintage.",
                    ExitCode::DomainLaw,
                );
            }
            Err(Vintage) => {
                return deny(
                    141,
                    "ClosedVintageMutation",
                    "Expected an ordered, unbroken chain of distinct measurement claims.",
                    ExitCode::DomainLaw,
                );
            }
            Err(Missing) => {
                return deny(
                    201,
                    "MissingMeterBasis",
                    "All four meter readings are required for every gas day.",
                    ExitCode::DomainLaw,
                );
            }
            Err(Basis) => {
                return deny(
                    180,
                    "InconsistentMeterBasis",
                    "Expected Dth on the designated basis. Only inventory change may be negative.",
                    ExitCode::DomainLaw,
                );
            }
            Err(Evidence) => {
                return deny(
                    542,
                    "InvalidMeterEvidence",
                    "The measurement does not match its source object.",
                    ExitCode::Degraded,
                );
            }
            Err(Arithmetic) => return arithmetic(),
            Ok(v) => v,
        };
        // Independent of the requested diagnostic level, assumptions, and
        // unrelated ledger traffic. A new vintage invalidates a position.
        let Ok((mut data, pin)) =
            measurement_identity(plan, system, period, &boundary.basis, tickets)
        else {
            return arithmetic();
        };
        let negative = physical.screen == Screen::MeasurementDominated;
        let screen = if negative {
            "measurement-dominated"
        } else {
            "nonnegative"
        };
        data.extend([
            ("plan_digest".into(), J::string(plan.digest.to_hex())),
            ("tickets_digest".into(), J::string(pin.to_hex())),
            ("knowledge_state".into(), J::string("derived")),
            ("evidence_class".into(), J::string("synthetic")),
            ("binding".into(), J::Bool(false)),
            ("observed_dth".into(), vector(physical.observed())),
            ("residual_dth".into(), quantity(physical.residual)),
            ("actual_dth".into(), quantity(physical.actual)),
            ("screen".into(), J::string(screen)),
            (
                "investigation".into(),
                if negative {
                    J::string(format!("inv_{}", pin.to_hex()))
                } else {
                    J::Null
                },
            ),
            ("level".into(), J::string(level)),
            ("balance_rank".into(), J::unsigned(1)),
            ("unsupported_directions".into(), names(&UNIDENTIFIED)),
        ]);
        let mut human = format!(
            "Synthetic {system} {period} {level} residual {} Dth ({screen}), actual {} Dth.",
            format_rational(physical.residual),
            format_rational(physical.actual)
        );
        if is_fuel {
            let Some(row) = fuel(boundary, &physical, pin) else {
                return arithmetic();
            };
            if let Some(retained) = row.get("retained_dth").and_then(J::as_str) {
                human.push_str(&format!(" Assumed retention {retained} Dth."));
            } else {
                human.push_str(" Retention basis missing.");
            }
            data.insert("fuel_retention".into(), row);
        } else if level == "E1" {
            let Some(sigma) = boundary.sigma else {
                return deny(
                    201,
                    "MissingMeterUncertainty",
                    "Independent positive meter uncertainties are required for E1.",
                    ExitCode::DomainLaw,
                );
            };
            if self.measured_k_failure("KA-MEAS-01") {
                return deny(
                    614,
                    "ReplayMismatch",
                    "KA-MEAS-01 failed. A matching measured pass is required before serving adjustments.",
                    ExitCode::Authorization,
                );
            }
            let Some(evidence) = calibration(TOLERANCES, EXAMPLE) else {
                return tolerance();
            };
            let Ok(fit) = physical.reconcile(sigma) else {
                return arithmetic();
            };
            human.push_str(&format!(
                " Nonbinding chi-square {} with one degree of freedom.",
                format_rational(fit.chi_square)
            ));
            data.insert("reconciliation".into(), estimate(fit, sigma, evidence));
        }
        self.reply_ok(verb, Some(id.into()), data, human)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn adjustment_requires_both_ka_rows_and_the_pinned_example() {
        assert!(calibration(TOLERANCES, EXAMPLE).is_some());
        for (a, b) in [
            ("TOL-MEAS-01-CHI2", "TOL-MISSING"),
            ("meter-adjustment-dth", "wrong"),
            ("denominator = \"1000\"", "denominator = \"100\""),
            ("numerator = \"1\"", "numerator = \"0\""),
        ] {
            assert!(calibration(&TOLERANCES.replace(a, b), EXAMPLE).is_none());
        }
        let mut drift = EXAMPLE.to_vec();
        drift.push(b' ');
        assert!(calibration(TOLERANCES, &drift).is_none());
    }
}
