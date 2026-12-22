//! Caller-side composition of the pinned synthetic PDA and CELL-MEAS chain.
//! No authority, allocation or accounting effects are written by this reader.
use super::*;
use fpline_core::{ContractId, MeasurementVintageId, ReceiptId};
use fpline_prover::allocation::{
    self as calc, By, Method as Rule, Prepared, Remainder, Selection, Settlement, Weight,
};

pub(super) struct Scenario {
    initial: Settlement,
    preview: Digest,
    sources: Vec<Digest>,
    method: String,
}

fn refusal(e: calc::Error) -> ReadError {
    use calc::Error as E;
    match e {
        E::Basis => Basis,
        E::Arithmetic => Arithmetic,
        E::StaleAnchor => Superseded,
        E::MethodNotInPda => Method,
        E::GasDayBoundaryMismatch => GasDay,
        E::ToleranceUnregistered => Tolerance,
        E::Support | E::OutOfScope | E::Custody => Support,
        _ => Allocation,
    }
}

fn text(j: &J) -> Result<&str, ReadError> {
    j.as_str().ok_or(Method)
}
fn rank(j: &J) -> Result<u32, ReadError> {
    let J::Number(n) = j else {
        return Err(Method);
    };
    n.parse().map_err(|_| Method)
}
fn digest(j: &J) -> Result<Digest, ReadError> {
    Digest::parse_hex(text(j)?).map_err(|_| Support)
}

fn rule(name: &str, owner: &J) -> Result<Rule, ReadError> {
    Ok(match name {
        "oba" => Rule::Oba {
            account: text(owner)?.to_owned(),
        },
        "swing" => Rule::Swing { rank: rank(owner)? },
        "confirmed" | "scheduled" => Rule::ProRata {
            by: if name == "confirmed" {
                By::Confirmed
            } else {
                By::FinalScheduled
            },
            remainder: if owner.as_str() == Some("largest") {
                Remainder::Largest
            } else {
                Remainder::Rank(rank(owner)?)
            },
        },
        "ranked" if owner == &J::Null => Rule::Ranked,
        "percentage" if owner == &J::Null => Rule::Percentage,
        "theoretical" if owner == &J::Null => Rule::Theoretical,
        "well-test" if owner == &J::Null => Rule::WellTest,
        _ => return Err(Method),
    })
}

fn weight(method: &Rule, value: &J) -> Result<Weight, ReadError> {
    Ok(match method {
        Rule::Percentage => Weight::Share(plan::amount(value).ok_or(Method)?),
        Rule::ProRata {
            by: By::Confirmed, ..
        }
        | Rule::Theoretical
        | Rule::WellTest => {
            let fields = plan::fields(value, &["value", "receipt", "digest"]).ok_or(Method)?;
            let q = plan::amount(&fields["value"]).ok_or(Method)?;
            let receipt = wire::ReceiptRef {
                receipt_id: ReceiptId::parse(text(&fields["receipt"])?).map_err(|_| Support)?,
                digest: *digest(&fields["digest"])?.as_bytes(),
            };
            match method {
                Rule::Theoretical => Weight::Theoretical(q, receipt),
                Rule::WellTest => Weight::WellTest(q, receipt),
                _ => Weight::Confirmed(q, receipt),
            }
        }
        _ if value == &J::Null => Weight::Scheduled,
        _ => return Err(Method),
    })
}

fn selection(book: &Prepared, ms: &MeasurementVintage) -> Result<Selection, ReadError> {
    Ok(Selection {
        method: book.policy().method.clone(),
        book: book.book(),
        measurement: ms.id.clone(),
        vintage: ms.vintage,
        measurement_digest: ms.canonical_digest().map_err(|_| Support)?,
    })
}

pub(super) fn prepare(
    input: &J,
    ms: &MeasurementVintage,
    mut posted: BTreeMap<String, wire::ScheduledQuantity>,
    binding: &[wire::Allocation],
) -> Result<Scenario, ReadError> {
    let f = plan::fields(
        input,
        &[
            "method",
            "remainder",
            "zero_weight_rank",
            "members",
            "correction_roots",
        ],
    )
    .ok_or(Method)?;
    let name = text(&f["method"])?;
    let method = rule(name, &f["remainder"])?;
    let zero_weight_rank = match &f["zero_weight_rank"] {
        J::Null => None,
        v => Some(rank(v)?),
    };
    let mut members = Vec::new();
    for row in rows(&f["members"])? {
        let m = plan::fields(row, &["rank", "shipper", "contract", "schedule", "weight"])
            .ok_or(Method)?;
        let party = wire::AllocationParty::ShipperContract {
            shipper_id: text(&m["shipper"])?.to_owned(),
            contract_id: ContractId::parse(text(&m["contract"])?).map_err(|_| Support)?,
        };
        members.push(calc::Member {
            rank: rank(&m["rank"])?,
            party,
            schedule: posted.remove(text(&m["schedule"])?).ok_or(Support)?,
            weight: weight(&method, &m["weight"])?,
        });
    }
    if !posted.is_empty() {
        return Err(Allocation);
    }
    let J::Array(roots) = &f["correction_roots"] else {
        return Err(Support);
    };
    let sources = roots.iter().map(digest).collect::<Result<Vec<_>, _>>()?;
    if sources.iter().collect::<BTreeSet<_>>().len() != sources.len() {
        return Err(Superseded);
    }
    let scope = "scope:public-tariff-curtailment";
    let policy = calc::Policy {
        point: ms.point.clone(),
        day: ms.gas_day,
        basis: ms.measured_qty.basis.clone(),
        basis_ref: ms.basis_ref.clone(),
        scale: ms.measured_qty.scale,
        scope: scope.into(),
        method,
        zero_weight_rank,
        members,
    };
    // Correction pins are independent of the original clause and day lock.
    let clause = policy.commitment().map_err(refusal)?;
    let book = Prepared::synthetic(policy, clause, scope, calc::IDENTITY).map_err(refusal)?;
    let pin = selection(&book, ms)?;
    let preview = book.preview(ms, &pin).map_err(refusal)?;
    let initial = book.bind(ms, &pin).map_err(refusal)?;
    initial.verify(binding).map_err(refusal)?;
    Ok(Scenario {
        initial,
        preview: preview.digest(),
        sources,
        method: name.into(),
    })
}

fn allocations(rows: &[wire::Allocation]) -> Result<J, ReadError> {
    let mut out = Map::new();
    for row in rows {
        out.insert(
            row.id.as_str().into(),
            J::string(row.canonical_digest().map_err(|_| Allocation)?.to_hex()),
        );
    }
    Ok(J::Object(out))
}

fn details(s: &Settlement) -> J {
    let rows = s
        .rows()
        .iter()
        .enumerate()
        .map(|(i, row)| {
            let member = s.prepared().policy().members.get(i);
            let delta = s.deltas().get(i);
            let (party, contract) = match &row.party {
                wire::AllocationParty::ShipperContract {
                    shipper_id,
                    contract_id,
                } => (shipper_id, J::string(contract_id.as_str())),
                wire::AllocationParty::ObaOperatorAccount {
                    operator_account_id,
                } => (operator_account_id, J::Null),
            };
            J::Object(Map::from([
                ("party".into(), J::string(party)),
                ("contract".into(), contract),
                (
                    "rank".into(),
                    member.map_or(J::Null, |m| J::unsigned(m.rank.into())),
                ),
                (
                    "schedule".into(),
                    member.map_or(J::Null, |m| J::string(m.schedule.id.as_str())),
                ),
                ("allocation".into(), J::string(row.id.as_str())),
                ("quanta".into(), J::string(row.qty.mantissa.to_string())),
                ("residue".into(), J::string(s.residues()[i].to_string())),
                (
                    "delta".into(),
                    delta.map_or(J::Null, |a| J::string(a.qty.mantissa.to_string())),
                ),
                (
                    "supersedes".into(),
                    delta
                        .and_then(|a| a.supersedes.as_ref())
                        .map_or(J::Null, |id| J::string(id.as_str())),
                ),
                (
                    "origin".into(),
                    row.curtailment_ref.as_ref().map_or(J::Null, |c| {
                        J::string(encode(&c.originating_receipt.digest))
                    }),
                ),
            ]))
        })
        .collect();
    J::Array(rows)
}

impl Scenario {
    pub(super) fn replay<'a>(
        &self,
        base: J,
        corrections: impl Iterator<Item = &'a MeasVintageDelta>,
        window: calc::Window,
    ) -> Result<J, ReadError> {
        let J::Object(mut out) = base else {
            return Err(Allocation);
        };
        let mut current = self.initial.clone();
        let mut history = Vec::new();
        for (i, ticket) in corrections.enumerate() {
            if self.sources.get(i) != Some(&ticket.source_cas_digest)
                || ticket.vintage != current.measurement().vintage
            {
                return Err(Superseded);
            }
            // The verified CAS object commits to claim, day, point, quantity
            // and vintage. Preserve its identity even for equal-value edits.
            let root = ticket.source_cas_digest;
            let mut ms = current.measurement().clone();
            ms.id = MeasurementVintageId::parse(&format!("ms_{}", root.to_hex()))
                .map_err(|_| Support)?;
            ms.vintage = ticket.vintage.checked_add(1).ok_or(Vintage)?;
            ms.measured_qty = ticket.quantity.clone();
            ms.source_receipt = wire::ReceiptRef {
                receipt_id: ReceiptId::parse(&format!("rcpt_{}", root.to_hex()))
                    .map_err(|_| Support)?,
                digest: *root.as_bytes(),
            };
            let pin = selection(current.prepared(), &ms)?;
            let predecessor = current.digest();
            current = current
                .correct(predecessor, &ms, &pin, window)
                .map_err(refusal)?;
            history.push(J::Object(Map::from([
                ("source_root".into(), J::string(root.to_hex())),
                ("predecessor".into(), J::string(predecessor.to_hex())),
                ("result".into(), J::string(current.digest().to_hex())),
                (
                    "subject".into(),
                    J::string(current.ppa_subject().ok_or(Allocation)?),
                ),
                ("deltas".into(), allocations(current.deltas())?),
                ("rows".into(), details(&current)),
            ])));
        }
        if !history.is_empty() {
            let ms = current.measurement();
            out.insert("measurement".into(), J::string(ms.id.as_str()));
            out.insert(
                "measurement_digest".into(),
                J::string(ms.canonical_digest().map_err(|_| Support)?.to_hex()),
            );
            out.insert("allocations".into(), allocations(current.rows())?);
        }
        out.insert(
            "pda".into(),
            J::Object(Map::from([
                ("authority".into(), J::string("synthetic")),
                ("method".into(), J::string(&self.method)),
                ("book".into(), J::string(current.prepared().book().to_hex())),
                ("tolerance_id".into(), J::string(calc::IDENTITY)),
                (
                    "tolerance_digest".into(),
                    J::string(current.prepared().tolerance_digest().to_hex()),
                ),
                ("preview".into(), J::string(self.preview.to_hex())),
                ("original".into(), J::string(self.initial.digest().to_hex())),
                ("effective".into(), J::string(current.digest().to_hex())),
                (
                    "production_month".into(),
                    J::string(current.production_month()),
                ),
                ("rows".into(), details(&current)),
                ("corrections".into(), J::Array(history)),
            ])),
        );
        Ok(J::Object(out))
    }
}
