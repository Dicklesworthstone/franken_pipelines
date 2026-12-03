//! Explicit determinism classes and the authority boundary.
use std::{fmt, marker::PhantomData};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum OutputClass {
    Exact,
    BitwisePortable,
    DeterministicPerIsa,
    ThreadVariant,
}

impl OutputClass {
    /// Thread-dependent profiling output is never authority.
    ///
    /// Eligibility is distinct from qualification: an ISA-specific result still
    /// needs the caller's registered tolerance and solve certificate.
    pub const fn is_authority_eligible(self) -> bool {
        !matches!(self, Self::ThreadVariant)
    }

    pub fn require_authority(self) -> Result<(), ClassificationError> {
        if self.is_authority_eligible() {
            Ok(())
        } else {
            Err(ClassificationError)
        }
    }
}

/// Determinism class of a public output and, for composite values, their
/// individual classes. A class describes reproducibility, not source admission.
///
/// `unclassified_field`: adding a field without declaring its class fails the
/// same exhaustive pattern check used on production outputs. Load the macro
/// as a module so rustc can name the omitted field in E0027.
///
/// ```compile_fail,E0027
/// #[path = "crates/fpline-core/src/determinism/field_classes.rs"]
/// mod field_classes;
/// mod classifier {
///     use super::field_classes::classify_output_fields;
///     use fpline_core::determinism::{ClassifiedOutput, OutputClass};
///     pub struct Output {
///         pub amount: i128,
///         pub unclassified: u64,
///     }
///     classify_output_fields!(Output, Exact, { amount: Exact });
/// }
/// ```
///
/// ```
/// use fpline_core::determinism::{ClassifiedOutput, OutputClass};
/// #[path = "crates/fpline-core/src/determinism/field_classes.rs"]
/// mod field_classes;
/// mod classifier {
///     use super::field_classes::classify_output_fields;
///     use fpline_core::determinism::{ClassifiedOutput, OutputClass};
///     pub struct Output {
///         pub amount: i128,
///         pub digest: [u8; 32],
///     }
///     classify_output_fields!(Output, BitwisePortable, { amount: Exact, digest: BitwisePortable });
/// }
/// assert_eq!(classifier::Output::FIELD_CLASSES, &[
///     ("amount", OutputClass::Exact),
///     ("digest", OutputClass::BitwisePortable),
/// ]);
/// ```
pub trait ClassifiedOutput {
    const OUTPUT_CLASS: OutputClass;
    const FIELD_CLASSES: &'static [(&'static str, OutputClass)] = &[];
}

mod field_classes;
pub(crate) use field_classes::classify_output_fields;

mod sealed {
    pub trait Sealed {}
}

pub trait Class: sealed::Sealed + Copy {
    const OUTPUT_CLASS: OutputClass;
}

/// Classes permitted at an authority boundary. Implementations are sealed.
pub trait AuthorityClass: Class {}

macro_rules! classes {
    ($($name:ident),+ $(,)?) => {$(
        #[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
        pub struct $name;
        impl sealed::Sealed for $name {}
        impl Class for $name {
            const OUTPUT_CLASS: OutputClass = OutputClass::$name;
        }
    )+};
}
classes!(Exact, BitwisePortable, DeterministicPerIsa, ThreadVariant);
impl AuthorityClass for Exact {}
impl AuthorityClass for BitwisePortable {}
impl AuthorityClass for DeterministicPerIsa {}

/// A field whose class is part of its Rust type.
///
/// Thread-variant values deliberately cannot cross the authority adapter:
///
/// ```compile_fail
/// use fpline_core::determinism::{Classified, ThreadVariant};
/// let profiling = Classified::<_, ThreadVariant>::new(42_u64);
/// let _ = profiling.into_authority();
/// ```
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Classified<T, C: Class> {
    value: T,
    class: PhantomData<C>,
}

impl<T, C: Class> Classified<T, C> {
    pub const fn new(value: T) -> Self {
        Self {
            value,
            class: PhantomData,
        }
    }

    pub const fn get(&self) -> &T {
        &self.value
    }
}

impl<T, C: AuthorityClass> Classified<T, C> {
    pub fn into_authority(self) -> T {
        self.value
    }
}

impl<T, C: Class> ClassifiedOutput for Classified<T, C> {
    const OUTPUT_CLASS: OutputClass = C::OUTPUT_CLASS;
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ClassificationError;

impl fmt::Display for ClassificationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ThreadVariant output cannot be certified, scored or stored as authority")
    }
}
impl std::error::Error for ClassificationError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn authority_classes_are_explicit() {
        assert_eq!(Classified::<_, Exact>::new(7).into_authority(), 7);
        assert_eq!(
            Classified::<u64, BitwisePortable>::OUTPUT_CLASS,
            OutputClass::BitwisePortable
        );
        assert!(OutputClass::ThreadVariant.require_authority().is_err());
        assert!(OutputClass::Exact.require_authority().is_ok());
    }
}
