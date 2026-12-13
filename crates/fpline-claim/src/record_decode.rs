//! Strict readers for the existing versioned record bodies.
//!
//! Domain owners rebuild records through their checked constructors and compare
//! the result with these bytes. No reader authenticates source or authority.
use crate::{
    Existence, Label, RecordError, Restriction, RightsManifest, ScopeId,
    SourceRights, SourceSha256, MAX_LABEL_RESTRICTIONS, MAX_RIGHTS_SOURCES,
};
use crate::record::{Canonical, MAX_RECORD_BYTES, MAX_RECORD_ITEMS};
use fpline_money::{Ccy, Money, Price};
use fpline_time::{AvailabilityTime, Instant, SupportedTime, TimeEvidence, TimeInterval, TimeSource};
use fpline_units::{BasisId, BasisRow, Digest, ExactQty, Kind, KindAndBasis, KindId, Registry, WorldId, formats};
use std::collections::BTreeSet;

fn invalid(reason: &'static str) -> RecordError { RecordError::Invalid(reason) }

/// Borrow before allocating. A count cannot exceed either the owner bound or
/// the remaining bytes; every encoded set member occupies at least one byte.
pub(crate) struct Reader<'a> {
    bytes: &'a [u8],
    position: usize,
}
impl<'a> Reader<'a> {
    pub(crate) fn new(bytes: &'a [u8], domain: &[u8]) -> Result<Self, RecordError> {
        if bytes.len() > MAX_RECORD_BYTES { return Err(invalid("record byte limit")); }
        if !bytes.starts_with(domain) { return Err(invalid("record kind or version")); }
        Ok(Self { bytes, position: domain.len() })
    }
    fn take(&mut self, length: usize) -> Result<&'a [u8], RecordError> {
        let end = self.position.checked_add(length).ok_or(invalid("record length overflow"))?;
        let value = self.bytes.get(self.position..end).ok_or(invalid("truncated record"))?;
        self.position = end;
        Ok(value)
    }
    fn fixed<const N: usize>(&mut self) -> Result<[u8; N], RecordError> {
        self.take(N)?.try_into().map_err(|_| invalid("truncated fixed record field"))
    }
    /// Consume a bounded byte segment only if it equals a value supplied by its
    /// independent owner. No fields inside this segment become decoded state.
    pub(crate) fn exact(&mut self, expected: &[u8]) -> Result<(), RecordError> {
        if expected.len() > MAX_RECORD_BYTES {
            return Err(invalid("independent record value exceeds byte limit"));
        }
        if self.take(expected.len())? != expected {
            return Err(invalid("record bytes differ from independently replayed value"));
        }
        Ok(())
    }
    pub(crate) fn tag(&mut self) -> Result<u8, RecordError> { Ok(self.fixed::<1>()?[0]) }
    pub(crate) fn boolean(&mut self) -> Result<bool, RecordError> {
        match self.tag()? {
            0 => Ok(false), 1 => Ok(true), _ => Err(invalid("noncanonical record boolean")),
        }
    }
    pub(crate) fn u32(&mut self) -> Result<u32, RecordError> { Ok(u32::from_le_bytes(self.fixed()?)) }
    pub(crate) fn u64(&mut self) -> Result<u64, RecordError> { Ok(u64::from_le_bytes(self.fixed()?)) }
    pub(crate) fn i64(&mut self) -> Result<i64, RecordError> { Ok(i64::from_le_bytes(self.fixed()?)) }
    pub(crate) fn i128(&mut self) -> Result<i128, RecordError> { Ok(i128::from_le_bytes(self.fixed()?)) }
    pub(crate) fn digest(&mut self) -> Result<Digest, RecordError> { Ok(Digest::from_bytes(self.fixed()?)) }
    pub(crate) fn source_sha256(&mut self) -> Result<SourceSha256, RecordError> {
        SourceSha256::parse_hex(&self.digest()?.to_hex())
    }
    pub(crate) fn blob(&mut self) -> Result<&'a [u8], RecordError> {
        let length = usize::try_from(self.u32()?).map_err(|_| invalid("record length overflow"))?;
        if length > MAX_RECORD_BYTES { return Err(invalid("record field byte limit")); }
        self.take(length)
    }
    pub(crate) fn text(&mut self) -> Result<&'a str, RecordError> {
        let bytes = self.blob()?;
        if bytes.is_empty() || bytes.len() > 4096 { return Err(invalid("record text bound")); }
        std::str::from_utf8(bytes).map_err(|_| invalid("record UTF-8"))
    }
    pub(crate) fn count(&mut self) -> Result<usize, RecordError> {
        let count = usize::try_from(self.u32()?).map_err(|_| invalid("record count overflow"))?;
        if count > MAX_RECORD_ITEMS || count > self.bytes.len() - self.position {
            return Err(invalid("record collection bound"));
        }
        Ok(count)
    }
    pub(crate) fn set<T: Ord>(
        &mut self, mut item: impl FnMut(&mut Self) -> Result<T, RecordError>,
    ) -> Result<BTreeSet<T>, RecordError> {
        let count = self.count()?;
        let mut values = BTreeSet::new();
        for _ in 0..count {
            let value = item(self)?;
            if values.last().is_some_and(|last| last >= &value) {
                return Err(invalid("duplicate or unordered record set"));
            }
            values.insert(value);
        }
        Ok(values)
    }
    pub(crate) fn optional_text(&mut self) -> Result<Option<&'a str>, RecordError> {
        if self.boolean()? { self.text().map(Some) } else { Ok(None) }
    }
    pub(crate) fn optional_digest(&mut self) -> Result<Option<Digest>, RecordError> {
        if self.boolean()? { self.digest().map(Some) } else { Ok(None) }
    }
    pub(crate) fn scope(&mut self) -> Result<ScopeId, RecordError> {
        ScopeId::parse(self.text()?).map_err(RecordError::from)
    }
    pub(crate) fn world(&mut self) -> Result<WorldId, RecordError> {
        WorldId::parse(self.text()?).map_err(|_| invalid("record world"))
    }
    pub(crate) fn instant(&mut self) -> Result<Instant, RecordError> {
        Ok(Instant::from_unix_seconds(self.i64()?))
    }
    pub(crate) fn interval(&mut self) -> Result<TimeInterval, RecordError> {
        TimeInterval::new(self.instant()?, self.instant()?).map_err(|_| invalid("record interval"))
    }
    pub(crate) fn supported(&mut self) -> Result<SupportedTime, RecordError> {
        SupportedTime::new(self.instant()?, self.instant()?).map_err(|_| invalid("record supported time"))
    }
    pub(crate) fn availability(&mut self) -> Result<AvailabilityTime, RecordError> {
        match self.tag()? {
            0 => Ok(AvailabilityTime::Unknown),
            1 => self.supported().map(AvailabilityTime::Supported),
            _ => Err(invalid("record availability tag")),
        }
    }
    pub(crate) fn time_evidence(&mut self) -> Result<TimeEvidence, RecordError> {
        let source = match self.tag()? {
            0 => TimeSource::Gnss, 1 => TimeSource::Ntp, 2 => TimeSource::DeviceRtc,
            3 => TimeSource::Filing, 4 => TimeSource::Manual,
            _ => return Err(invalid("record time source")),
        };
        TimeEvidence::new(source, self.instant()?, Some(self.u64()?))
            .map_err(|_| invalid("record time evidence"))
    }
    pub(crate) fn label(&mut self) -> Result<Label, RecordError> { decode_label(self.blob()?) }
    pub(crate) fn rights(&mut self) -> Result<RightsManifest, RecordError> { decode_rights(self.blob()?) }
    pub(crate) fn existence(&mut self) -> Result<Existence, RecordError> {
        match self.tag()? {
            0 => Ok(Existence::ContentOnly), 1 => self.label().map(Existence::Under),
            _ => Err(invalid("record existence tag")),
        }
    }
    pub(crate) fn finish(self) -> Result<(), RecordError> {
        if self.position == self.bytes.len() { Ok(()) } else { Err(invalid("trailing record bytes")) }
    }

    // Label/rights v1 use their own u64 collection/string lengths, not the
    // record body's u32 prefixes. Do not normalize or silently mix the formats.
    fn count64(&mut self, maximum: usize) -> Result<usize, RecordError> {
        let count = usize::try_from(self.u64()?).map_err(|_| invalid("restriction count overflow"))?;
        if count > maximum || count > self.bytes.len() - self.position {
            return Err(invalid("restriction collection bound"));
        }
        Ok(count)
    }
    fn scope64(&mut self) -> Result<ScopeId, RecordError> {
        let length = usize::try_from(self.u64()?).map_err(|_| invalid("restriction length overflow"))?;
        if length == 0 || length > 256 { return Err(invalid("restriction scope bound")); }
        let text = std::str::from_utf8(self.take(length)?).map_err(|_| invalid("restriction UTF-8"))?;
        ScopeId::parse(text).map_err(RecordError::from)
    }
}

pub(crate) fn decode_label(bytes: &[u8]) -> Result<Label, RecordError> {
    let mut input = Reader::new(bytes, b"fpline.label/1\0")?;
    let count = input.count64(MAX_LABEL_RESTRICTIONS)?;
    let mut values = BTreeSet::new();
    for _ in 0..count {
        let value = match input.tag()? {
            1 => Restriction::Internal,
            2 => Restriction::ShipperConfidential(input.scope64()?),
            3 => Restriction::NonPublicTf,
            4 => Restriction::OperatorConfidential(input.scope64()?),
            5 => Restriction::Ceii(input.scope64()?),
            6 => Restriction::Ssi,
            7 => Restriction::Restricted(input.scope64()?),
            _ => return Err(invalid("restriction tag")),
        };
        if values.last().is_some_and(|last| last >= &value) {
            return Err(invalid("duplicate or unordered label restriction"));
        }
        values.insert(value);
    }
    input.finish()?;
    let value = Label::new(values)?;
    if value.canonical_bytes() != bytes { return Err(invalid("noncanonical label")); }
    Ok(value)
}
pub(crate) fn decode_rights(bytes: &[u8]) -> Result<RightsManifest, RecordError> {
    let mut input = Reader::new(bytes, b"fpline.rights-manifest/1\0")?;
    let count = input.count64(MAX_RIGHTS_SOURCES)?;
    let mut values = BTreeSet::new();
    for _ in 0..count {
        let value = SourceRights { source: input.digest()?, terms: input.digest()? };
        if values.last().is_some_and(|last| last >= &value) {
            return Err(invalid("duplicate or unordered source rights"));
        }
        values.insert(value);
    }
    input.finish()?;
    let value = RightsManifest::new(values)?;
    if value.canonical_bytes() != bytes { return Err(invalid("noncanonical rights manifest")); }
    Ok(value)
}

fn kind(name: &str) -> Result<KindId, RecordError> {
    [
        KindId::GasVolume, KindId::Energy, KindId::LiquidVolume, KindId::VolumeDistance,
        KindId::Fraction, KindId::FractionDelta, KindId::Pressure, KindId::TempAbs, KindId::TempDelta,
        KindId::Duration, KindId::Power, KindId::Length, KindId::Mass, KindId::Density,
    ].into_iter().find(|kind| kind.name() == name).ok_or(invalid("record quantity kind"))
}
fn validate_quantity<K: Kind>(encoded: &[u8], registry: &Registry) -> Result<(), RecordError> {
    let value = ExactQty::<K>::decode(encoded, registry).map_err(|_| invalid("typed record quantity"))?;
    if value.encode().map_err(|_| invalid("typed record quantity encoding"))? != encoded {
        return Err(invalid("noncanonical typed record quantity"));
    }
    Ok(())
}
/// Compare the entire archived row with its pinned registry row, including
/// physical definitions and citations. A matching basis name alone is not enough.
pub(crate) fn decode_quantity(
    input: &mut Reader<'_>, registry: &Registry,
) -> Result<(Vec<u8>, BasisRow), RecordError> {
    let encoded = input.blob()?;
    let parts = formats::qty::decode(encoded).map_err(|_| invalid("record quantity format"))?;
    let kind = kind(&parts.kind)?;
    let basis = BasisId::parse(&parts.basis).map_err(|_| invalid("record quantity basis"))?;
    let row = registry.basis_for(kind, &basis).map_err(|_| invalid("missing pinned quantity basis"))?;
    let mut expected = Canonical::new(b"");
    crate::legal::put_basis_row(&mut expected, row);
    let expected = expected.finish()?;
    if input.take(expected.len())? != expected { return Err(invalid("archived quantity basis differs from pinned row")); }
    use fpline_units::{DensityKind, DurationKind, EnergyKind, FractionDeltaKind, FractionKind, GasVolume,
        LengthKind, LiquidVolume, MassKind, PowerKind, PressureKind, TempAbsKind, TempDeltaKind, VolumeDistance};
    match kind {
        KindId::GasVolume => validate_quantity::<GasVolume>(encoded, registry)?,
        KindId::Energy => validate_quantity::<EnergyKind>(encoded, registry)?,
        KindId::LiquidVolume => validate_quantity::<LiquidVolume>(encoded, registry)?,
        KindId::VolumeDistance => validate_quantity::<VolumeDistance>(encoded, registry)?,
        KindId::Fraction => validate_quantity::<FractionKind>(encoded, registry)?,
        KindId::FractionDelta => validate_quantity::<FractionDeltaKind>(encoded, registry)?,
        KindId::Pressure => validate_quantity::<PressureKind>(encoded, registry)?,
        KindId::TempAbs => validate_quantity::<TempAbsKind>(encoded, registry)?,
        KindId::TempDelta => validate_quantity::<TempDeltaKind>(encoded, registry)?,
        KindId::Duration => validate_quantity::<DurationKind>(encoded, registry)?,
        KindId::Power => validate_quantity::<PowerKind>(encoded, registry)?,
        KindId::Length => validate_quantity::<LengthKind>(encoded, registry)?,
        KindId::Mass => validate_quantity::<MassKind>(encoded, registry)?,
        KindId::Density => validate_quantity::<DensityKind>(encoded, registry)?,
    }
    Ok((encoded.to_vec(), row.clone()))
}
pub(crate) fn decode_money(input: &mut Reader<'_>) -> Result<Money, RecordError> {
    let encoded = input.blob()?;
    let value = Money::decode(encoded).map_err(|_| invalid("record money"))?;
    if value.encode().map_err(|_| invalid("record money encoding"))? != encoded {
        return Err(invalid("noncanonical record money"));
    }
    Ok(value)
}
pub(crate) fn decode_price(input: &mut Reader<'_>, registry: &Registry) -> Result<Price, RecordError> {
    let ccy = match input.text()? {
        "USD" => Ccy::Usd, "CAD" => Ccy::Cad, _ => return Err(invalid("record price currency")),
    };
    let mantissa = input.i128()?;
    let scale = input.tag()?;
    let kind = kind(input.text()?)?;
    let basis = BasisId::parse(input.text()?).map_err(|_| invalid("record price basis"))?;
    registry.basis_for(kind, &basis).map_err(|_| invalid("missing pinned price basis"))?;
    Price::new(ccy, mantissa, scale, KindAndBasis { kind: kind.name(), basis })
        .map_err(|_| invalid("record price"))
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn malformed_lengths_booleans_and_versions_refuse_without_normalization() {
        assert!(Reader::new(&[2], b"").unwrap().boolean().is_err());
        assert!(Reader::new(&u32::MAX.to_le_bytes(), b"").unwrap().blob().is_err());
        assert!(Reader::new(&u32::MAX.to_le_bytes(), b"").unwrap().count().is_err());
        assert!(Reader::new(&[1], b"").unwrap().finish().is_err());
        let mut label = Label::public().canonical_bytes();
        label[b"fpline.label/".len()] = b'2';
        assert!(decode_label(&label).is_err());
    }

    #[test]
    fn label_sets_reject_reordering_duplicates_unknown_tags_and_count_bombs() {
        let original = Label::new([Restriction::Internal, Restriction::Ssi]).unwrap().canonical_bytes();
        assert_eq!(decode_label(&original).unwrap().canonical_bytes(), original);
        let tail = original.len() - 2;
        for pair in [[6, 1], [1, 1], [1, 255]] {
            let mut bytes = original.clone(); bytes[tail..].copy_from_slice(&pair);
            assert!(decode_label(&bytes).is_err());
        }
        let mut bytes = original;
        let start = b"fpline.label/1\0".len();
        bytes[start..start + 8].copy_from_slice(&u64::MAX.to_le_bytes());
        assert!(decode_label(&bytes).is_err());
    }

    #[test]
    fn source_rights_preserve_both_digests_and_reject_noncanonical_sets() {
        let a = SourceRights { source: Digest::from_bytes([1; 32]), terms: Digest::from_bytes([2; 32]) };
        let b = SourceRights { source: Digest::from_bytes([3; 32]), terms: Digest::from_bytes([4; 32]) };
        let original = RightsManifest::new([a, b]).unwrap().canonical_bytes();
        assert_eq!(decode_rights(&original).unwrap().canonical_bytes(), original);
        let start = b"fpline.rights-manifest/1\0".len() + 8;
        let mut duplicate = original.clone();
        duplicate[start + 64..start + 128].copy_from_slice(&original[start..start + 64]);
        assert!(decode_rights(&duplicate).is_err());
        let mut reversed = original.clone();
        reversed[start..start + 64].copy_from_slice(&original[start + 64..start + 128]);
        reversed[start + 64..start + 128].copy_from_slice(&original[start..start + 64]);
        assert!(decode_rights(&reversed).is_err());
        let mut trailing = original; trailing.push(0);
        assert!(decode_rights(&trailing).is_err());
    }
}
