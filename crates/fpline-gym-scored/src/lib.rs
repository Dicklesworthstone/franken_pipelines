//! Pure scorer state machines. The isolated host supplies entropy,
//! authenticated identities, custody storage and the frozen law.
#![forbid(unsafe_code)]

#[cfg(feature = "custody")]
pub mod custody;

#[cfg(feature = "custody")]
pub use custody::approval;

#[cfg(feature = "m2")]
pub mod continuation;
