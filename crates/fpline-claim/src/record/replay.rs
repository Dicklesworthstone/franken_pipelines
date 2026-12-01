//! Restore a persisted Claim only alongside independently replayed numerical
//! execution. The archive never supplies a computed state, qualification,
//! numeric source binding, or a shortcut around the existing record constructor.
use super::*;
use crate::record_decode::Reader;

fn invalid(reason: &'static str) -> RecordError { RecordError::Invalid(reason) }

impl Claim {
    /// Reconstruct an exact persisted Claim using its independently pinned
    /// content identity and world, an actual replayed numerical result, and the
    /// immutable predecessor if this body supersedes another Claim.
    ///
    /// The supplied NumericClaim must come from the original source-owner
    /// admissions and qualified execution at the original cut. This method
    /// serializes that actual value and requires its entire encoded numerical
    /// payload to equal the archive; it does not decode execution state or
    /// qualification receipts into trusted objects. Matching a scalar alone,
    /// changing the decision cut, or reusing a different source receipt fails.
    ///
    /// Only descriptor and restriction fields are decoded. Their authority,
    /// source authenticity and admission to a ledger still depend on the caller
    /// obtaining the expected identity independently. Restoration grants no
    /// current disclosure rights, and public bytes cannot authenticate an
    /// attestation. Every later projection applies current authorization.
    ///
    /// Claim-only v1 and filing-bearing v2 bodies retain their existing exact
    /// identities. Unknown versions, malformed/order-changing encodings,
    /// trailing bytes and missing or different predecessors are rejected.
    pub fn restore_replayed(
        expected_id: &ClaimId, expected_world: &WorldId, body: &[u8],
        replayed: NumericClaim, previous: Option<&Claim>,
    ) -> Result<Self, RecordError> {
        let filing_sources = replayed.record_has_filing_sources();
        let mut input = Reader::new(body, if filing_sources {
            b"fpline.claim-record/2\0"
        } else { b"fpline.claim-record/1\0" })?;
        if expected_id.as_str() != format!("clm_{}", hash(body)) {
            return Err(invalid("Claim archive identity mismatch"));
        }
        if &replayed.record_input().parts().world != expected_world {
            return Err(RecordError::WorldMismatch);
        }

        let subject = read_subject(&mut input)?;
        let mut numerical = Canonical::new(b"");
        replayed.encode_record_payload(&mut numerical)?;
        input.exact(&numerical.finish()?)?;
        let time = QuadTemporalStamp::new(input.interval()?, input.supported()?,
            input.availability()?, input.time_evidence()?);
        let provenance = read_provenance(&mut input)?;
        let authority = read_authority(&mut input)?;
        let forecast = input.optional_text()?.map(|text| {
            RuntimeId::parse(text).map_err(|_| invalid("Claim forecast identity"))
        }).transpose()?;
        let supersedes = input.optional_text()?.map(|text| {
            ClaimId::parse(text).map_err(|_| invalid("superseded Claim identity"))
        }).transpose()?;
        let effective_label = input.label()?;
        let effective_rights = input.rights()?;
        let existence = input.existence()?;
        let additional_label = input.label()?;
        let requested_rights = input.rights()?;
        let sender_taint = input.label()?;
        let source_restrictions = read_input_restrictions(&mut input, filing_sources)?;
        input.finish()?;

        let descriptor = ClaimDescriptor {
            subject, time, provenance, authority, forecast, additional_label,
            rights: requested_rights, existence,
        };
        let restored = match (supersedes.as_ref(), previous) {
            (None, None) => Self::from_numeric(replayed, descriptor, source_restrictions, &sender_taint)?,
            (Some(expected), Some(previous)) => {
                if previous.world() != expected_world { return Err(RecordError::WorldMismatch); }
                if previous.id() != expected || !previous.verify_identity() {
                    return Err(RecordError::EditNotSupersede);
                }
                Self::supersede(previous, replayed, descriptor, source_restrictions, &sender_taint)?
            }
            _ => return Err(RecordError::EditNotSupersede),
        };
        // Reapplication of immutable source floors and predecessor inheritance
        // must reproduce the archive; restoration cannot normalize weaker
        // restrictions, reorder provenance, or repair an edited body silently.
        if restored.id() != expected_id || restored.body != body
            || restored.label != effective_label || restored.rights != effective_rights {
            return Err(invalid("Claim archive does not reproduce its canonical body"));
        }
        Ok(restored)
    }
}

fn read_subject(input: &mut Reader<'_>) -> Result<RecordSubject, RecordError> {
    let kind = match input.tag()? {
        0 => RecordSubjectKind::Segment, 1 => RecordSubjectKind::Node,
        2 => RecordSubjectKind::Point, 3 => RecordSubjectKind::Station,
        4 => RecordSubjectKind::Meter, 5 => RecordSubjectKind::Contract,
        6 => RecordSubjectKind::System, 7 => RecordSubjectKind::Opid,
        8 => RecordSubjectKind::Cid, 9 => RecordSubjectKind::Anomaly,
        10 => RecordSubjectKind::Batch, 11 => RecordSubjectKind::Company,
        _ => return Err(invalid("Claim subject tag")),
    };
    Ok(RecordSubject { kind, identity: input.scope()? })
}

fn read_authority(input: &mut Reader<'_>) -> Result<ClaimAuthority, RecordError> {
    Ok(match input.tag()? {
        0 => ClaimAuthority::Computed,
        1 => ClaimAuthority::Elicited,
        2 => ClaimAuthority::Attested {
            role: input.scope()?, person: input.scope()?, scope: input.scope()?, receipt: input.digest()?,
        },
        _ => return Err(invalid("Claim authority tag")),
    })
}

fn read_legal_id(input: &mut Reader<'_>) -> Result<LegalFactId, RecordError> {
    LegalFactId::parse(&format!("lf_{}", input.digest()?))
}
fn read_claim_id(input: &mut Reader<'_>) -> Result<ClaimId, RecordError> {
    ClaimId::parse(input.text()?).map_err(|_| invalid("input Claim identity"))
}
fn read_provenance(input: &mut Reader<'_>) -> Result<RecordProvenance, RecordError> {
    Ok(RecordProvenance {
        claims: input.set(read_claim_id)?,
        legal_facts: input.set(read_legal_id)?,
        sources: input.set(|input| input.source_sha256())?,
        recipes: input.set(|input| Ok(RecordRecipe {
            transform: TransformId::parse(input.text()?)?,
            code_revision: input.scope()?, parameters: input.digest()?,
            seed_commitment: input.optional_digest()?,
        }))?,
        acts: input.set(|input| input.digest())?,
    })
}

fn read_input(input: &mut Reader<'_>, filing_sources: bool) -> Result<RecordInputId, RecordError> {
    Ok(match input.tag()? {
        0 => RecordInputId::Claim(read_claim_id(input)?),
        1 => RecordInputId::Legal(read_legal_id(input)?),
        2 => RecordInputId::Source(input.source_sha256()?),
        3 => RecordInputId::Act(input.digest()?),
        4 => RecordInputId::Parameters(input.digest()?),
        5 if filing_sources => RecordInputId::Filing(FilingFactId::parse(input.text()?)?),
        _ => return Err(invalid("Claim material input tag")),
    })
}
fn read_input_restrictions(
    input: &mut Reader<'_>, filing_sources: bool,
) -> Result<BTreeMap<RecordInputId, SourceRestrictions>, RecordError> {
    let count = input.count()?;
    let mut values = BTreeMap::new();
    for _ in 0..count {
        let key = read_input(input, filing_sources)?;
        if values.last_key_value().is_some_and(|(last, _)| last >= &key) {
            return Err(invalid("duplicate or unordered Claim input restrictions"));
        }
        values.insert(key, SourceRestrictions { label: input.label()?, rights: input.rights()? });
    }
    Ok(values)
}
