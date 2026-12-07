//! Restore the existing immutable FilingFact body without weakening admission.
use super::*;
use crate::record_archive::{RecordArchive, RecordArchiveKind, RecordDisclosure, project_record_archive};
use crate::record_decode::{Reader, decode_money, decode_quantity};
use fpline_units::Registry;

impl FilingFact {
    /// Restore exact archived bytes under a separately trusted content handle.
    ///
    /// The pinned unit registry, actual FilingAct and (for a re-extraction)
    /// actual predecessor must be supplied by their owners. The embedded
    /// restrictions are replayed through the ordinary constructors. This checks
    /// content integrity and local bindings, not source authenticity or ledger
    /// membership. Disclosure still uses the current viewer and rights policy.
    pub fn restore(
        expected_id: &FilingFactId, expected_world: &WorldId, body: &[u8],
        registry: &Registry, act: &LegalFact, previous: Option<&FilingFact>,
    ) -> Result<Self, RecordError> {
        let domain = [FILING_V1, FILING_V2, FILING_V3].into_iter()
            .find(|domain| body.starts_with(domain))
            .ok_or(RecordError::Invalid("filing archive version"))?;
        let mut input = Reader::new(body, domain)?;
        if expected_id.as_str() != format!("ff_{}", hash(body)) {
            return Err(RecordError::Invalid("filing archive identity mismatch"));
        }
        let key = read_key(&mut input)?;
        let world = input.world()?;
        if &world != expected_world { return Err(RecordError::WorldMismatch); }
        let filing_id = input.scope()?;
        let value = match input.tag()? {
            0 => {
                let (encoded, basis) = decode_quantity(&mut input, registry)?;
                FilingValue(Value::Quantity { encoded, basis })
            }
            1 => FilingValue::money(decode_money(&mut input)?),
            2 => FilingValue::nil(input.scope()?),
            3 => FilingValue::withdrawn(input.scope()?),
            4 => FilingValue::date_support(read_date_support(&mut input)?)?,
            5 if domain == FILING_V2 => {
                let (encoded, basis) = decode_quantity(&mut input, registry)?;
                FilingValue(Value::Quantity { encoded, basis }).with_xbrl_accuracy(read_accuracy(&mut input)?)?
            }
            6 if domain == FILING_V2 => FilingValue::money(decode_money(&mut input)?)
                .with_xbrl_accuracy(read_accuracy(&mut input)?)?,
            7 if domain == FILING_V3 => FilingValue::text(input.text()?)?,
            _ => return Err(RecordError::Invalid("filing archive value tag")),
        };
        if value.body_domain(&key.cell.locator)? != domain {
            return Err(RecordError::Invalid("filing archive value/version mismatch"));
        }
        let publication_time = input.availability()?;
        let raw_bytes = input.blob()?;
        if raw_bytes.len() > MAX_FILING_TEXT {
            return Err(RecordError::Invalid("filing archive raw token bound"));
        }
        let raw_token = std::str::from_utf8(raw_bytes)
            .map_err(|_| RecordError::Invalid("filing archive raw token UTF-8"))?.to_owned();
        let source_sha256 = input.source_sha256()?;
        let extraction = FilingExtraction {
            parser: input.scope()?, parser_version: input.scope()?,
        };
        let filing_act = input.digest()?;
        let filing_status = match input.tag()? {
            0 => LegalStatus::Filed, 1 => LegalStatus::Superseded,
            _ => return Err(RecordError::Invalid("filing archive FilingAct status")),
        };
        let supersedes = input.optional_text()?.map(FilingFactId::parse).transpose()?;
        let reporting_scope = input.scope()?;
        let confidentiality = input.label()?;
        let rights = input.rights()?;
        let existence = input.existence()?;
        let source = SourceRestrictions { label: input.label()?, rights: input.rights()? };
        let act_label = input.label()?;
        let act_rights = input.rights()?;
        let sender_taint = input.label()?;
        let effective_label = input.label()?;
        let effective_rights = input.rights()?;
        let effective_existence = input.existence()?;
        input.finish()?;

        if !act.verify_identity() || act.id().digest() != filing_act
            || act.record_spec().status != filing_status
            || act.record_spec().confidentiality != act_label
            || act.record_spec().rights != act_rights {
            return Err(RecordError::Invalid("filing archive FilingAct binding"));
        }
        if previous.map(FilingFact::id) != supersedes.as_ref()
            || previous.is_some_and(|fact| !fact.verify_identity()) {
            return Err(RecordError::EditNotSupersede);
        }
        let spec = FilingFactSpec {
            key, world, filing_id, value, publication_time, raw_token, source_sha256,
            extraction, confidentiality, rights, existence,
        };
        let restored = match previous {
            Some(previous) => Self::reextract(previous, spec, act, &source, &sender_taint)?,
            None => Self::from_admitted_act(spec, act, &source, &sender_taint)?,
        };
        // This also rejects alternate set orderings, forged derived fields and
        // metadata that would be normalized or discarded by a constructor.
        if restored.body != body || restored.id() != expected_id
            || restored.reporting_scope != reporting_scope
            || restored.spec.confidentiality != effective_label
            || restored.spec.rights != effective_rights
            || restored.spec.existence != effective_existence {
            return Err(RecordError::Invalid("noncanonical filing archive"));
        }
        Ok(restored)
    }

    /// Export the complete body only after current full-artifact disclosure.
    /// The resulting archive is an immutable record body, not a CAS receipt.
    pub fn project_archive(
        &self, context: &ViewContext<'_>,
    ) -> Result<Projected<Result<RecordArchive, RecordError>>, ClaimError> {
        project_record_archive(GuardedOutput {
            world: self.world(), label: self.label(), existence: self.existence(),
            digest: self.digest, rights: self.rights(),
        }, RecordArchiveKind::FilingFact, self.id.as_str(), &self.body, context)
    }

    /// Verify an authenticated storage index's disclosure header against every
    /// effective restriction in the actual immutable record. Owners may use the
    /// header to hide a lookup before restore, but must perform this check before
    /// releasing a restored value or reporting its source-integrity diagnostics.
    /// Equality does not itself grant current content or source access.
    pub fn verify_storage_disclosure(&self, header: &RecordDisclosure) -> Result<(), RecordError> {
        if &header.world != self.world() || header.digest != self.digest
            || &header.label != self.label() || &header.rights != self.rights()
            || &header.existence != self.existence()
        {
            return Err(RecordError::Invalid("filing storage disclosure header differs from its record"));
        }
        Ok(())
    }
}

fn read_accuracy(input: &mut Reader<'_>) -> Result<FilingAccuracy, RecordError> {
    let attribute = input.tag()?;
    let value = input.text()?;
    match attribute {
        0 => FilingAccuracy::from_xbrl(Some(value), None),
        1 => FilingAccuracy::from_xbrl(None, Some(value)),
        _ => Err(RecordError::Invalid("filing archive accuracy attribute")),
    }
}

fn read_date(input: &mut Reader<'_>) -> Result<CivilDate, RecordError> {
    input.text()?.parse().map_err(|_| RecordError::Invalid("filing archive civil date"))
}
fn read_date_support(input: &mut Reader<'_>) -> Result<FilingDateSupport, RecordError> {
    Ok(match input.tag()? {
        0 => FilingDateSupport::Single(read_date(input)?),
        1 => {
            let count = input.count()?;
            if count == 0 || count > MAX_FILING_DATE_MEMBERS {
                return Err(RecordError::Invalid("filing archive date list bound"));
            }
            let mut dates = Vec::with_capacity(count);
            for _ in 0..count { dates.push(read_date(input)?); }
            FilingDateSupport::List(dates)
        }
        2 => FilingDateSupport::InclusiveRange { start: read_date(input)?, end: read_date(input)? },
        _ => return Err(RecordError::Invalid("filing archive date support tag")),
    })
}

fn read_name(input: &mut Reader<'_>) -> Result<FilingQName, RecordError> {
    Ok(FilingQName {
        namespace: input.text()?.to_owned(), local_name: input.text()?.to_owned(),
    })
}
fn read_key(input: &mut Reader<'_>) -> Result<FilingKey, RecordError> {
    let respondent = match input.tag()? {
        0 => FilingRespondent::Cid(input.scope()?),
        1 => FilingRespondent::Opid(input.u32()?),
        _ => return Err(RecordError::Invalid("filing archive respondent tag")),
    };
    let form = match input.tag()? {
        0 => FilingForm::Form2, 1 => FilingForm::Form2A,
        2 => FilingForm::Form3Q, 3 => FilingForm::Form6, 4 => FilingForm::Form6Q,
        5 => FilingForm::Cer(input.scope()?), 6 => FilingForm::Other(input.scope()?),
        _ => return Err(RecordError::Invalid("filing archive form tag")),
    };
    let period = match input.tag()? {
        0 => FilingPeriod::Instant(input.instant()?),
        1 => FilingPeriod::Duration(input.interval()?),
        _ => return Err(RecordError::Invalid("filing archive period tag")),
    };
    let locator = match input.tag()? {
        0 => FilingLocator::PageLine {
            page: input.text()?.to_owned(), line: input.text()?.to_owned(),
            column: input.optional_text()?.map(str::to_owned),
        },
        tag @ (1 | 2) => {
            let language = if tag == 2 { Some(input.text()?.to_owned()) } else { None };
            let element = read_name(input)?;
            let context = input.text()?.to_owned();
            let count = input.count()?;
            if count > MAX_XBRL_DIMENSIONS {
                return Err(RecordError::Invalid("filing archive dimension bound"));
            }
            let mut dimensions = BTreeMap::new();
            for _ in 0..count {
                let axis = read_name(input)?;
                if dimensions.last_key_value().is_some_and(|(last, _)| last >= &axis) {
                    return Err(RecordError::Invalid("duplicate or unordered filing dimensions"));
                }
                let value = match input.tag()? {
                    0 => FilingDimensionValue::Explicit(read_name(input)?),
                    1 => FilingDimensionValue::Typed(input.text()?.to_owned()),
                    _ => return Err(RecordError::Invalid("filing archive dimension tag")),
                };
                dimensions.insert(axis, value);
            }
            match language {
                Some(language) => FilingLocator::XbrlText { element, context, dimensions, language },
                None => FilingLocator::Xbrl { element, context, dimensions },
            }
        }
        _ => return Err(RecordError::Invalid("filing archive locator tag")),
    };
    let vintage = match input.tag()? {
        0 => FilingVintage::OriginallyFiled,
        1 => FilingVintage::Amended(input.u32()?),
        2 => FilingVintage::Resubmitted(input.u32()?),
        _ => return Err(RecordError::Invalid("filing archive vintage tag")),
    };
    let key = FilingKey { cell: FilingCell { respondent, form, period, locator }, vintage };
    key.validate()?;
    Ok(key)
}
