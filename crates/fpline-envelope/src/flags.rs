use crate::{EnvelopeError, JsonValue};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::BTreeMap;

/// A protected flag has exactly one value, in every mode.
/// ```compile_fail
/// use fpline_envelope::HardFalse;
/// let _ = HardFalse::from(true);
/// ```
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct HardFalse;
impl Serialize for HardFalse {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_bool(false)
    }
}
impl<'de> Deserialize<'de> for HardFalse {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        if bool::deserialize(deserializer)? {
            Err(serde::de::Error::custom("protected flag must be false"))
        } else {
            Ok(Self)
        }
    }
}

/// All protected fields are required, private, and false by construction.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Flags {
    execution_authorized: HardFalse,
    integrity_signoff: HardFalse,
    maop_of_record_claim: HardFalse,
    regulatory_compliance_claim: HardFalse,
    custody_transfer_certified: HardFalse,
    filing_claim: HardFalse,
    return_to_service: HardFalse,
    tariff_effectiveness_claim: HardFalse,
    hca_designation: HardFalse,
    no_leak_claim: HardFalse,
}
impl Flags {
    pub fn new() -> Self { Self::default() }
    /// The identical ten fields on a standalone receipt or replay bundle.
    pub fn to_value(self) -> Result<JsonValue, EnvelopeError> {
        self.serialize(FlagSerializer)
    }
    /// Reject missing, extra or true fields at an export boundary.
    pub fn from_value(value: JsonValue) -> Result<Self, EnvelopeError> {
        let map = crate::object(value, "flags")?;
        let mut fields = Vec::with_capacity(map.len());
        for (key, value) in map {
            let JsonValue::Bool(value) = value else {
                return Err(EnvelopeError::InvalidFlags("expected Boolean fields".into()));
            };
            fields.push((key, value));
        }
        let de = serde::de::value::MapDeserializer::<_, serde::de::value::Error>::new(fields.into_iter());
        Self::deserialize(de).map_err(|error| EnvelopeError::InvalidFlags(error.to_string()))
    }
}

// This private serializer accepts precisely the protected Boolean struct.
// serde derive supplies names; no second independently maintained flag list or
// raw-name serialization path can drift from the declared fields.
struct FlagSerializer;
struct FlagStruct(BTreeMap<String, JsonValue>);
type Impossible = serde::ser::Impossible<JsonValue, EnvelopeError>;
fn wrong_shape() -> EnvelopeError {
    EnvelopeError::InvalidFlags("only the protected Boolean struct is serializable here".into())
}
macro_rules! reject_scalar {
    ($($method:ident($ty:ty)),+ $(,)?) => {
        $(fn $method(self, _: $ty) -> Result<JsonValue, EnvelopeError> { Err(wrong_shape()) })+
    };
}
impl Serializer for FlagSerializer {
    type Ok = JsonValue;
    type Error = EnvelopeError;
    type SerializeSeq = Impossible;
    type SerializeTuple = Impossible;
    type SerializeTupleStruct = Impossible;
    type SerializeTupleVariant = Impossible;
    type SerializeMap = Impossible;
    type SerializeStruct = FlagStruct;
    type SerializeStructVariant = Impossible;
    fn serialize_bool(self, value: bool) -> Result<JsonValue, EnvelopeError> {
        if value { Err(wrong_shape()) } else { Ok(JsonValue::Bool(false)) }
    }
    reject_scalar!(
        serialize_i8(i8), serialize_i16(i16), serialize_i32(i32),
        serialize_i64(i64), serialize_i128(i128), serialize_u8(u8),
        serialize_u16(u16), serialize_u32(u32), serialize_u64(u64),
        serialize_u128(u128), serialize_f32(f32), serialize_f64(f64),
        serialize_char(char), serialize_str(&str), serialize_bytes(&[u8])
    );
    fn serialize_none(self) -> Result<JsonValue, EnvelopeError> { Err(wrong_shape()) }
    fn serialize_some<T: Serialize + ?Sized>(self, _: &T) -> Result<JsonValue, EnvelopeError> { Err(wrong_shape()) }
    fn serialize_unit(self) -> Result<JsonValue, EnvelopeError> { Err(wrong_shape()) }
    fn serialize_unit_struct(self, _: &'static str) -> Result<JsonValue, EnvelopeError> { Err(wrong_shape()) }
    fn serialize_unit_variant(self, _: &'static str, _: u32, _: &'static str) -> Result<JsonValue, EnvelopeError> { Err(wrong_shape()) }
    fn serialize_newtype_struct<T: Serialize + ?Sized>(self, _: &'static str, _: &T) -> Result<JsonValue, EnvelopeError> { Err(wrong_shape()) }
    fn serialize_newtype_variant<T: Serialize + ?Sized>(self, _: &'static str, _: u32, _: &'static str, _: &T) -> Result<JsonValue, EnvelopeError> { Err(wrong_shape()) }
    fn serialize_seq(self, _: Option<usize>) -> Result<Impossible, EnvelopeError> { Err(wrong_shape()) }
    fn serialize_tuple(self, _: usize) -> Result<Impossible, EnvelopeError> { Err(wrong_shape()) }
    fn serialize_tuple_struct(self, _: &'static str, _: usize) -> Result<Impossible, EnvelopeError> { Err(wrong_shape()) }
    fn serialize_tuple_variant(self, _: &'static str, _: u32, _: &'static str, _: usize) -> Result<Impossible, EnvelopeError> { Err(wrong_shape()) }
    fn serialize_map(self, _: Option<usize>) -> Result<Impossible, EnvelopeError> { Err(wrong_shape()) }
    fn serialize_struct(self, _: &'static str, _: usize) -> Result<FlagStruct, EnvelopeError> {
        Ok(FlagStruct(BTreeMap::new()))
    }
    fn serialize_struct_variant(self, _: &'static str, _: u32, _: &'static str, _: usize) -> Result<Impossible, EnvelopeError> { Err(wrong_shape()) }
}
impl serde::ser::SerializeStruct for FlagStruct {
    type Ok = JsonValue;
    type Error = EnvelopeError;
    fn serialize_field<T: Serialize + ?Sized>(&mut self, key: &'static str, value: &T)
        -> Result<(), EnvelopeError>
    {
        let value = value.serialize(FlagSerializer)?;
        if !matches!(value, JsonValue::Bool(false)) || self.0.insert(key.into(), value).is_some() {
            return Err(wrong_shape());
        }
        Ok(())
    }
    fn end(self) -> Result<JsonValue, EnvelopeError> { Ok(JsonValue::Object(self.0)) }
}
