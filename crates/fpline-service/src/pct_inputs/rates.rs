//! Exact eTariff text-token bindings for already selected issuer-backed rates.
//! Viewer status fields are never promoted into legal authority here.
use super::*;
use std::{collections::{BTreeMap, BTreeSet}, io::Read};
use fpline_claim::{LegalPayloadView, LegalView};
use fpline_core::hash::hash;
use fpline_filing::{etariff::{EtariffLimits, decode_etariff}, lexical::parse_decimal};
use fpline_money::Ccy;
use fpline_units::{LiquidVolume, Rational};

const MAX_RATE_BYTES: usize = 64 * 1024 * 1024;

fn mismatch(role: PctRole) -> PctInputError {
    PctSourceError::SourceOutsideMapping(role).into()
}

/// The caller has completed the metadata guard for the whole mapping, filing
/// and legal scopes before any legal archive or source bytes were opened.
pub(crate) fn verify_rate_tokens(
    cas: &fpline_object::CasStore,
    declaration: &PctRateSpec,
    stored: &StoredLegalSelection,
    role: PctRole,
    registry: &Registry,
    bytes_read: &mut usize,
) -> Result<Vec<PctRateToken>, PctInputError> {
    if registry.basis::<LiquidVolume>(declaration.denominator.id())
        .map_err(PctSourceError::from)? != &declaration.denominator
    { return Err(PctSourceError::PriceBasisMismatch.into()); }
    let mut seen = BTreeSet::new();
    let mut sources: BTreeMap<Digest, Vec<(&LegalView, &EtariffRateSelector, &RetainedSourceInput)>> = BTreeMap::new();
    for segment in stored.selection.segments() {
        let fact = segment.view();
        if !seen.insert(fact.id()) { continue; }
        if seen.len() > MAX_PCT_RATE_SOURCES { return Err(PctInputError::Invalid("PCT selected legal rates exceed the source bound")); }
        let selector = declaration.sources.get(&fact.id())
            .ok_or_else(|| mismatch(role))?;
        let material = stored.material.get(&fact.id()).ok_or_else(|| mismatch(role))?;
        let mut matching = material.sources.iter().filter(|source| source.raw.source_sha256 == selector.source);
        let source = matching.next().ok_or_else(|| mismatch(role))?;
        if matching.next().is_some()
            || !stored.sources.iter().any(|evidence| evidence.fact == fact.id()
                && !evidence.authority_witness && evidence.source_sha256 == selector.source
                && evidence.cas_root == source.raw.cas_root && evidence.content_digest == source.raw.content_digest
                && evidence.committed == source.committed)
        { return Err(mismatch(role)); }
        sources.entry(source.raw.cas_root).or_default().push((fact, selector, source));
    }
    let mut tokens = Vec::new();
    for (root, selected) in sources {
        let mut reader = cas.open_verified(root).map_err(CaptureError::from)?;
        let size = usize::try_from(reader.manifest().total_bytes)
            .ok().filter(|size| *size <= EtariffLimits::default().xml.max_input_bytes)
            .ok_or(PctInputError::Invalid("PCT eTariff source exceeds its parser byte bound"))?;
        *bytes_read = bytes_read.checked_add(size).filter(|size| *size <= MAX_RATE_BYTES)
            .ok_or(PctInputError::Invalid("PCT rate sources exceed the aggregate byte bound"))?;
        if selected.iter().any(|(_, selector, _)| reader.manifest().raw_sha256 != *selector.source.as_bytes()) {
            return Err(mismatch(role));
        }
        let mut bytes = Vec::with_capacity(size);
        reader.read_to_end(&mut bytes)
            .map_err(|_| CaptureError::Integrity("cannot read the retained PCT tariff source"))?;
        let digest = hash(&bytes);
        if selected.iter().any(|(_, _, source)| source.raw.content_digest != digest) {
            return Err(mismatch(role));
        }
        let document = decode_etariff(&bytes)?;
        for (fact, selector, source) in selected {
            if document.source_sha256() != *selector.source.as_bytes() {
                return Err(mismatch(role));
            }
            let mut matching = Vec::new();
            for tariff in document.tariffs() {
                if tariff.company_id() != Some(selector.record.company_id.as_str()) { continue; }
                for record in tariff.records() {
                    if tariff.record_key(record)? == selector.record { matching.push(record); }
                }
            }
            if matching.len() != 1 { return Err(mismatch(role)); }
            let record = matching[0];
            let field = record.field("record_plain_text").ok_or_else(|| mismatch(role))?;
            let text = field.value().ok_or_else(|| mismatch(role))?;
            let (token, amount) = source_amount(text, selector.token_start, selector.token_end, selector.unit)?;
            let LegalPayloadView::Rate { schedule, component, value, .. } = fact.payload()
                else { return Err(PctSourceError::UndeclaredUnit.into()); };
            if schedule != &declaration.schedule || component != &declaration.component {
                return Err(PctSourceError::SelectionMismatch(role).into());
            }
            if value.ccy() != Ccy::Usd { return Err(PctSourceError::CurrencyMismatch.into()); }
            if value.per().kind != "liq_volume" || &value.per().basis != declaration.denominator.id() {
                return Err(PctSourceError::PriceBasisMismatch.into());
            }
            if Rational::from_decimal(value.mantissa(), value.scale()).map_err(PctSourceError::from)? != amount {
                return Err(mismatch(role));
            }
            tokens.push(PctRateToken {
                role, fact: fact.id(), source_sha256: selector.source, cas_root: root,
                content_digest: source.raw.content_digest, source_committed: source.committed,
                record: selector.record.clone(), record_locator: record.locator().clone(),
                field_locator: field.locator().clone(), record_content_sha256: record.content_sha256(),
                token_start: selector.token_start, token_end: selector.token_end, token,
                unit: selector.unit,
            });
        }
    }
    tokens.sort_by_key(|token| (token.role, token.fact));
    Ok(tokens)
}

/// Interpret one complete printed decimal token. The owner supplies the unit,
/// never the numeric value. A substring of another number is not a rate token.
fn source_amount(
    text: &str, start: usize, end: usize, unit: EtariffRateUnit,
) -> Result<(String, Rational), PctInputError> {
    let invalid = || PctInputError::Invalid("PCT rate requires one complete bounded decimal token at exact UTF-8 text offsets");
    if start >= end || end - start > 128 { return Err(invalid()); }
    let token = text.get(start..end).ok_or_else(invalid)?;
    let numeric_neighbor = |value: char| value.is_alphanumeric() || matches!(value, '.' | ',' | '+' | '-');
    if text.get(..start).and_then(|prefix| prefix.chars().next_back()).is_some_and(numeric_neighbor)
        || text.get(end..).and_then(|suffix| suffix.chars().next()).is_some_and(numeric_neighbor)
    { return Err(invalid()); }
    let decimal = parse_decimal(token).map_err(|_| invalid())?;
    let value = decimal.as_rational().map_err(|_| invalid())?;
    let value = match unit {
        EtariffRateUnit::DollarsPerBarrel => value,
        EtariffRateUnit::CentsPerBarrel => value.checked_div(Rational::from_integer(100)).map_err(PctSourceError::from)?,
    };
    Ok((token.to_owned(), value))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_rates_keep_scientific_spelling_and_exact_cent_conversion() {
        let text = "[I] 1.1000e2 cents/bbl";
        let (token, value) = source_amount(text, 4, 12, EtariffRateUnit::CentsPerBarrel).unwrap();
        assert_eq!(token, "1.1000e2");
        assert_eq!(value, Rational::new(11, 10).unwrap());
        let (_, dollars) = source_amount("$1.10/bbl", 1, 5, EtariffRateUnit::DollarsPerBarrel).unwrap();
        assert_eq!(dollars, value);
    }

    #[test]
    fn partial_numbers_nondecimals_and_invalid_utf8_offsets_are_refused() {
        for (text, start, end) in [
            ("100.50", 1, 6), ("100.50", 0, 3), ("1,000.50", 2, 8),
            ("1.5e2", 0, 3), ("NaN", 0, 3), ("1,000", 0, 5), ("é1.00", 1, 6),
        ] {
            assert!(source_amount(text, start, end, EtariffRateUnit::DollarsPerBarrel).is_err());
        }
    }
}
