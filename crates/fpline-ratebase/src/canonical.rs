use fpline_core::{Digest, hash::hash};
use fpline_units::Rational;

pub(crate) struct Encoder(Vec<u8>);
impl Encoder {
    pub(crate) fn new(domain: &[u8]) -> Self {
        Self(domain.to_vec())
    }
    pub(crate) fn byte(&mut self, value: u8) {
        self.0.push(value);
    }
    pub(crate) fn u64(&mut self, value: u64) {
        self.0.extend_from_slice(&value.to_le_bytes());
    }
    pub(crate) fn i64(&mut self, value: i64) {
        self.0.extend_from_slice(&value.to_le_bytes());
    }
    pub(crate) fn bytes(&mut self, value: &[u8]) {
        self.u64(value.len() as u64);
        self.0.extend_from_slice(value);
    }
    pub(crate) fn text(&mut self, value: &str) {
        self.bytes(value.as_bytes());
    }
    pub(crate) fn digest(&mut self, value: Digest) {
        self.0.extend_from_slice(value.as_bytes());
    }
    pub(crate) fn rational(&mut self, value: Rational) {
        self.0.extend_from_slice(&value.numerator().to_le_bytes());
        self.0.extend_from_slice(&value.denominator().to_le_bytes());
    }
    pub(crate) fn finish(self) -> Digest {
        hash(&self.0)
    }
}
