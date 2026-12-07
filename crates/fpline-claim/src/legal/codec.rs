//! Restoration of immutable v1 legal bodies through the existing constructors.
use super::*;
use crate::{RecordArchive, RecordArchiveKind, RecordDisclosure, RecordRecipe, TransformId};
use crate::record_decode::{Reader, decode_money, decode_price, decode_quantity};
use fpline_units::Registry;

fn invalid(reason: &'static str) -> RecordError { RecordError::Invalid(reason) }

impl LegalFact {
    /// Compare an authenticated storage index with this restored immutable
    /// record. A persistence owner guards the header before opening the body,
    /// then checks all effective fields before exposing content or diagnostics.
    /// Equality supplies no current grant or issuer authentication.
    pub fn verify_storage_disclosure(&self, header: &RecordDisclosure) -> Result<(), RecordError> {
        if &header.world != self.world() || header.digest != self.id.digest()
            || header.label != self.spec.confidentiality || header.rights != self.spec.rights
            || header.existence != self.spec.existence {
            return Err(invalid("legal storage disclosure header differs from its record"));
        }
        Ok(())
    }

    /// Export the complete body only after current content, artifact-rights and
    /// naming checks. This is a value archive, never a durability acknowledgement.
    pub fn project_archive(
        &self, context: &ViewContext<'_>,
    ) -> Result<Projected<Result<RecordArchive, RecordError>>, ClaimError> {
        crate::record_archive::project_record_archive(GuardedOutput {
            world: self.world(), label: &self.spec.confidentiality,
            existence: &self.spec.existence, digest: self.id.digest(), rights: &self.spec.rights,
        }, RecordArchiveKind::LegalFact, &self.id.to_string(), &self.body, context)
    }

    /// Restore one exact body against independently supplied identity, world,
    /// pinned units and (for a correction/transition) the immutable predecessor.
    /// An archive supplies no issuer authentication, current disclosure grant,
    /// ledger membership, availability receipt or statutory-clock proof. The
    /// caller independently pins the rate-denominator registry: a v1 rate body
    /// stores kind/basis names, not a complete denominator basis row.
    ///
    /// Rebuilding uses the same constructors as new admission and must reproduce
    /// every byte. Unknown versions, trailing bytes, duplicate/reordered sets,
    /// changed basis definitions and forged status-history links refuse.
    pub fn restore(
        expected_id: LegalFactId, expected_world: &WorldId, body: &[u8],
        registry: &Registry, previous: Option<&LegalFact>,
    ) -> Result<Self, RecordError> {
        let mut input = Reader::new(body, b"fpline.legal-record/1\0")?;
        if hash(body) != expected_id.digest() { return Err(invalid("legal archive identity mismatch")); }
        let kind = read_kind(&mut input)?;
        let issuer = read_issuer(&mut input)?;
        let instrument = LegalInstrument {
            identity: input.scope()?, version: input.scope()?, locator: input.text()?.to_owned(),
        };
        let act = read_act(&mut input)?;
        if act.world() != expected_world { return Err(RecordError::WorldMismatch); }
        let payload = read_payload(&mut input, registry)?;
        let time = LegalTime::new(input.supported()?, input.interval()?,
            input.availability()?, input.time_evidence()?);
        let status = read_status(&mut input)?;
        let retroactivity = read_retroactivity(&mut input)?;
        let jurisdiction = read_jurisdiction(&mut input)?;
        let record_support = if input.boolean()? {
            Some(LegalRecordSupport { traceable: read_truth(&mut input)?,
                verifiable: read_truth(&mut input)?, complete: read_truth(&mut input)? })
        } else { None };
        let conditions = input.set(|input| input.scope())?;
        let refund_conditions = input.set(|input| input.scope())?;
        let count = input.count()?;
        if count > MAX_LEGAL_VERSIONS { return Err(invalid("legal history length")); }
        let mut history = Vec::new();
        for _ in 0..count { history.push(LegalFactId(input.digest()?)); }
        let revision = if input.boolean()? {
            let change = match input.tag()? {
                0 => LegalChange::Correction, 1 => LegalChange::StatusTransition,
                _ => return Err(invalid("legal change tag")),
            };
            Some((change, input.interval()?))
        } else { None };
        let resolutions = input.set(|input| Ok(RefundResolution {
            condition: input.scope()?, order: LegalFactId(input.digest()?),
        }))?;
        let provenance = read_provenance(&mut input)?;
        let input_restrictions = read_input_restrictions(&mut input)?;
        let confidentiality = input.label()?;
        let rights = input.rights()?;
        let existence = input.existence()?;
        let sender_taint = input.label()?;
        input.finish()?;
        let spec = LegalFactSpec {
            kind, issuer, instrument, act, payload, time, status, retroactivity,
            jurisdiction, record_support, conditions, refund_conditions, provenance,
            input_restrictions, confidentiality, rights, existence,
        };
        let restored = if history.is_empty() {
            if previous.is_some() || revision.is_some() || !resolutions.is_empty() {
                return Err(RecordError::EditNotSupersede);
            }
            Self::from_admitted_act(spec, &sender_taint)?
        } else {
            let previous = previous.ok_or(invalid("legal archive requires its predecessor"))?;
            if previous.world() != expected_world { return Err(RecordError::WorldMismatch); }
            if !previous.verify_identity()
                || history.last() != Some(&previous.id)
                || history.len() != previous.history.len() + 1
                || &history[..history.len() - 1] != previous.history.as_slice() {
                return Err(RecordError::EditNotSupersede);
            }
            let (change, _) = revision.ok_or(RecordError::EditNotSupersede)?;
            Self::supersede(previous, spec, change, resolutions, &sender_taint)?
        };
        if restored.id != expected_id || restored.body != body {
            return Err(invalid("noncanonical or inconsistent legal archive"));
        }
        Ok(restored)
    }
}

fn read_kind(input: &mut Reader<'_>) -> Result<LegalKind, RecordError> {
    Ok(match input.tag()? {
        0 => LegalKind::TariffRecord, 1 => LegalKind::RateComponent, 2 => LegalKind::RateCase,
        3 => LegalKind::Order, 4 => LegalKind::Certificate, 5 => LegalKind::Settlement,
        6 => LegalKind::ContractTerm, 7 => LegalKind::CapacityRight, 8 => LegalKind::ScheduledQuantity,
        9 => LegalKind::ConfirmedQuantity, 10 => LegalKind::AllocatedQuantity,
        11 => LegalKind::Notice, 12 => LegalKind::MaopOfRecord, 13 => LegalKind::Designation,
        14 => LegalKind::IndexCeiling, 15 => LegalKind::FilingAct,
        _ => return Err(invalid("legal kind tag")),
    })
}
fn read_issuer(input: &mut Reader<'_>) -> Result<Issuer, RecordError> {
    Ok(match input.tag()? {
        0 => Issuer::Ferc, 1 => Issuer::Phmsa, 2 => Issuer::Cer,
        3 => Issuer::StateCommission(input.scope()?), 4 => Issuer::Court(input.scope()?),
        5 => Issuer::Operator(input.scope()?), 6 => Issuer::Transporter(input.scope()?),
        7 => Issuer::Shipper(input.scope()?),
        8 => Issuer::ContractParties(input.set(|input| input.scope())?),
        _ => return Err(invalid("legal issuer tag")),
    })
}
fn read_act(input: &mut Reader<'_>) -> Result<RecordedIssuerAct, RecordError> {
    let actor = input.scope()?;
    let role = input.scope()?;
    let supported = input.supported()?;
    let at = input.instant()?;
    let world = input.world()?;
    let receipt = input.digest()?;
    let origin = match input.tag()? {
        0 => crate::IssuerActOrigin::Ingested, 1 => crate::IssuerActOrigin::Simulated,
        _ => return Err(invalid("legal issuer act origin")),
    };
    RecordedIssuerAct::from_admitted(crate::IssuerAct { actor, role, world, at, receipt, origin }, supported)
}
fn read_payload(input: &mut Reader<'_>, registry: &Registry) -> Result<LegalPayload, RecordError> {
    match input.tag()? {
        0 => {
            let (encoded, basis) = decode_quantity(input, registry)?;
            Ok(LegalPayload(Payload::Quantity { encoded, basis }))
        }
        1 => Ok(LegalPayload::money(decode_money(input)?)),
        2 => {
            let schedule = input.scope()?;
            let component = input.scope()?;
            let value = decode_price(input, registry)?;
            let minimum = if input.boolean()? { Some(decode_price(input, registry)?) } else { None };
            let maximum = if input.boolean()? { Some(decode_price(input, registry)?) } else { None };
            LegalPayload::rate(schedule, component, value, minimum, maximum)
        }
        3 => LegalPayload::clause(input.text()?.to_owned(), input.source_sha256()?),
        4 => LegalPayload::right(input.scope()?, input.digest()?),
        5 => Ok(LegalPayload::designation(input.scope()?, input.scope()?)),
        _ => Err(invalid("legal payload tag")),
    }
}
fn read_status(input: &mut Reader<'_>) -> Result<LegalStatus, RecordError> {
    Ok(match input.tag()? {
        0 => LegalStatus::Filed, 1 => LegalStatus::Suspended, 2 => LegalStatus::EffectiveSubjectToRefund,
        3 => LegalStatus::Final { judicial_review_pending: input.boolean()? },
        4 => LegalStatus::VacatedOrRemanded { vacatur: input.boolean()? },
        5 => LegalStatus::Rejected, 6 => LegalStatus::Withdrawn,
        7 => LegalStatus::Superseded, 8 => LegalStatus::Expired,
        _ => return Err(invalid("legal status tag")),
    })
}
fn read_retroactivity(input: &mut Reader<'_>) -> Result<Retroactivity, RecordError> {
    Ok(match input.tag()? {
        0 => Retroactivity::None,
        1 => Retroactivity::RefundWithInterest { rule: input.scope()? },
        2 => Retroactivity::ProspectiveOnly,
        3 => Retroactivity::PpaToProductionMonth { clause: input.scope()? },
        4 => Retroactivity::TrueUp { period: input.scope()? },
        _ => return Err(invalid("legal retroactivity tag")),
    })
}
fn read_jurisdiction(input: &mut Reader<'_>) -> Result<Jurisdiction, RecordError> {
    Ok(match input.tag()? {
        0 => Jurisdiction::Undetermined, 1 => Jurisdiction::Nga4, 2 => Jurisdiction::Nga5,
        3 => Jurisdiction::Nga7, 4 => Jurisdiction::Ngpa311, 5 => Jurisdiction::Hinshaw,
        6 => Jurisdiction::Ica, 7 => Jurisdiction::State(input.scope()?),
        _ => return Err(invalid("legal jurisdiction tag")),
    })
}
fn read_truth(input: &mut Reader<'_>) -> Result<RecordTruth, RecordError> {
    match input.tag()? {
        0 => Ok(RecordTruth::Yes), 1 => Ok(RecordTruth::No), 2 => Ok(RecordTruth::Unknown),
        _ => Err(invalid("legal support truth tag")),
    }
}
fn read_provenance(input: &mut Reader<'_>) -> Result<RecordProvenance, RecordError> {
    Ok(RecordProvenance {
        claims: input.set(|input| ClaimId::parse(input.text()?).map_err(|_| invalid("provenance Claim identity")))?,
        legal_facts: input.set(|input| Ok(LegalFactId(input.digest()?)))?,
        sources: input.set(|input| input.source_sha256())?,
        recipes: input.set(|input| Ok(RecordRecipe {
            transform: TransformId::parse(input.text()?)?,
            code_revision: input.scope()?, parameters: input.digest()?, seed_commitment: input.optional_digest()?,
        }))?,
        acts: input.set(|input| input.digest())?,
    })
}
fn read_input(input: &mut Reader<'_>) -> Result<RecordInputId, RecordError> {
    Ok(match input.tag()? {
        0 => RecordInputId::Claim(ClaimId::parse(input.text()?).map_err(|_| invalid("input Claim identity"))?),
        1 => RecordInputId::Legal(LegalFactId(input.digest()?)),
        2 => RecordInputId::Source(input.source_sha256()?),
        3 => RecordInputId::Act(input.digest()?),
        4 => RecordInputId::Parameters(input.digest()?),
        _ => return Err(invalid("record input tag")),
    })
}
fn read_input_restrictions(
    input: &mut Reader<'_>,
) -> Result<BTreeMap<RecordInputId, SourceRestrictions>, RecordError> {
    let count = input.count()?;
    let mut values = BTreeMap::new();
    for _ in 0..count {
        let key = read_input(input)?;
        if values.last_key_value().is_some_and(|(last, _)| last >= &key) {
            return Err(invalid("duplicate or unordered input restrictions"));
        }
        values.insert(key, SourceRestrictions { label: input.label()?, rights: input.rights()? });
    }
    Ok(values)
}
