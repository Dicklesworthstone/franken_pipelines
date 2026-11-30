//! Determinism classes and output-field classification (§43.1, INV-SUB-23).
//!
//! Every public output field carries one of four classes:
//! - [`OutputClass::Exact`]: integer or rational arithmetic, identical everywhere.
//! - [`OutputClass::BitwisePortable`]: bit-identical IEEE-754/byte outputs on both
//!   determinism lanes (`x86_64-unknown-linux-gnu` and `aarch64-apple-darwin`).
//! - [`OutputClass::DeterministicPerIsa`]: bit-identical on one ISA, compared across
//!   ISAs only via a registered tolerance row (`registries/tolerances.toml`).
//! - [`OutputClass::ThreadVariant`]: scheduling-dependent profiling only; **never**
//!   certified, scored, or stored as authority.

use core::fmt;
use core::marker::PhantomData;

/// Runtime determinism classification enum (§43.1, INV-SUB-23).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OutputClass {
    /// Integer or rational arithmetic, identical everywhere.
    Exact,
    /// Identical bits on both M0 determinism lanes (debug and release).
    BitwisePortable,
    /// Identical bits on one ISA; cross-ISA comparison requires a registered tolerance row.
    DeterministicPerIsa,
    /// Scheduling-dependent; profiling only, never certified, scored, or authoritative.
    ThreadVariant,
}

impl OutputClass {
    /// All four determinism classes in canonical §43.1 order.
    pub const ALL: [OutputClass; 4] = [
        Self::Exact,
        Self::BitwisePortable,
        Self::DeterministicPerIsa,
        Self::ThreadVariant,
    ];

    /// Canonical §43.1 string identifier.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Exact => "Exact",
            Self::BitwisePortable => "BitwisePortable",
            Self::DeterministicPerIsa => "DeterministicPerIsa",
            Self::ThreadVariant => "ThreadVariant",
        }
    }

    /// Parses a canonical §43.1 determinism class string.
    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "Exact" => Some(Self::Exact),
            "BitwisePortable" => Some(Self::BitwisePortable),
            "DeterministicPerIsa" => Some(Self::DeterministicPerIsa),
            "ThreadVariant" => Some(Self::ThreadVariant),
            _ => None,
        }
    }

    /// Whether outputs of this class may be certified (INV-SUB-23).
    #[must_use]
    pub const fn is_certifiable(self) -> bool {
        !matches!(self, Self::ThreadVariant)
    }

    /// Whether outputs of this class may enter scoring (INV-SUB-23).
    #[must_use]
    pub const fn is_scorable(self) -> bool {
        !matches!(self, Self::ThreadVariant)
    }

    /// Whether outputs of this class may be stored or cited as authority (INV-SUB-23).
    #[must_use]
    pub const fn is_authoritative(self) -> bool {
        !matches!(self, Self::ThreadVariant)
    }

    /// Whether cross-ISA comparisons require a registered tolerance row (`INV-COUP-05`).
    #[must_use]
    pub const fn requires_tolerance_row(self) -> bool {
        matches!(self, Self::DeterministicPerIsa)
    }
}

impl fmt::Display for OutputClass {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

mod sealed {
    pub trait Sealed {}
    impl Sealed for super::Exact {}
    impl Sealed for super::BitwisePortable {}
    impl Sealed for super::DeterministicPerIsa {}
    impl Sealed for super::ThreadVariant {}
}

/// Zero-sized marker type for [`OutputClass::Exact`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Exact;

/// Zero-sized marker type for [`OutputClass::BitwisePortable`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct BitwisePortable;

/// Zero-sized marker type for [`OutputClass::DeterministicPerIsa`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct DeterministicPerIsa;

/// Zero-sized marker type for [`OutputClass::ThreadVariant`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct ThreadVariant;

/// Sealed compile-time determinism class marker trait.
pub trait DeterminismClass: sealed::Sealed + Copy + 'static {
    /// Runtime enum equivalent of this marker type.
    const CLASS: OutputClass;
    /// True iff values of this class may be certified.
    const CERTIFIABLE: bool = Self::CLASS.is_certifiable();
    /// True iff values of this class may be scored.
    const SCORABLE: bool = Self::CLASS.is_scorable();
    /// True iff values of this class may be stored as authority.
    const AUTHORITATIVE: bool = Self::CLASS.is_authoritative();
}

impl DeterminismClass for Exact {
    const CLASS: OutputClass = OutputClass::Exact;
}

impl DeterminismClass for BitwisePortable {
    const CLASS: OutputClass = OutputClass::BitwisePortable;
}

impl DeterminismClass for DeterministicPerIsa {
    const CLASS: OutputClass = OutputClass::DeterministicPerIsa;
}

impl DeterminismClass for ThreadVariant {
    const CLASS: OutputClass = OutputClass::ThreadVariant;
}

/// Compile-time capability marker implemented ONLY for classes admissible in
/// certification, scoring, and authority (`Exact`, `BitwisePortable`, `DeterministicPerIsa`).
///
/// [`ThreadVariant`] intentionally does **not** implement this trait (INV-SUB-23).
pub trait CertifiedClass: DeterminismClass {}

impl CertifiedClass for Exact {}
impl CertifiedClass for BitwisePortable {}
impl CertifiedClass for DeterministicPerIsa {}

/// Compile-time marker implemented ONLY for bit-identical cross-lane classes
/// (`Exact` and `BitwisePortable`, PO-NUM-3).
pub trait BitwiseClass: CertifiedClass {}

impl BitwiseClass for Exact {}
impl BitwiseClass for BitwisePortable {}

/// A value tagged at compile time with its §43.1 determinism class `C`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Classified<T, C: DeterminismClass> {
    value: T,
    _class: PhantomData<C>,
}

impl<T, C: DeterminismClass> Classified<T, C> {
    /// Wraps `value` with determinism class marker `C`.
    #[must_use]
    pub const fn new(value: T) -> Self {
        Self {
            value,
            _class: PhantomData,
        }
    }

    /// Returns the runtime [`OutputClass`] of this tagged value.
    #[must_use]
    pub const fn output_class(&self) -> OutputClass {
        C::CLASS
    }

    /// Borrows the inner value for diagnostic/profiling inspection (available for all classes).
    #[must_use]
    pub const fn as_diagnostic_ref(&self) -> &T {
        &self.value
    }

    /// Consumes the wrapper for diagnostic/profiling inspection.
    #[must_use]
    pub fn into_diagnostic(self) -> T {
        self.value
    }
}

impl<T, C: CertifiedClass> Classified<T, C> {
    /// Borrows the inner value for certification, scoring, or authority.
    /// Unavailable for [`ThreadVariant`] at compile time (INV-SUB-23).
    #[must_use]
    pub const fn as_certified_ref(&self) -> &T {
        &self.value
    }

    /// Unwraps the inner value for certification, scoring, or authority.
    /// Unavailable for [`ThreadVariant`] at compile time (INV-SUB-23).
    #[must_use]
    pub fn into_certified(self) -> T {
        self.value
    }
}

/// Output schema descriptor for one field of a public output struct.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FieldClass {
    /// Field name in the public output type.
    pub name: &'static str,
    /// Declared determinism class (`None` indicates an unclassified field, which MUST fail checks).
    pub class: Option<OutputClass>,
}

impl FieldClass {
    /// Constructs a classified field descriptor.
    #[must_use]
    pub const fn classified(name: &'static str, class: OutputClass) -> Self {
        Self {
            name,
            class: Some(class),
        }
    }

    /// Constructs an unclassified field descriptor (for negative schema-audit tests).
    #[must_use]
    pub const fn unclassified(name: &'static str) -> Self {
        Self { name, class: None }
    }
}

/// Complete determinism-class schema of a public output type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutputSchema {
    /// Fully qualified or crate-local type name.
    pub type_name: &'static str,
    /// Whether this output type is eligible for certification, scoring, or authority.
    pub authoritative: bool,
    /// Per-field determinism classifications.
    pub fields: Vec<FieldClass>,
}

/// Trait implemented by every public output type in `fpline-core` (and downstream
/// schemas in BD-013 / BD-020) so schema checks can verify zero unclassified fields.
pub trait ClassifiedOutput {
    /// Returns the determinism-class schema for every public output field of `Self`.
    fn output_schema() -> OutputSchema;
}

/// Typed errors from validating an [`OutputSchema`] against INV-SUB-23.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SchemaClassificationError {
    /// A public output type declared zero fields (empty schema).
    EmptySchema { type_name: &'static str },
    /// An output field carries no determinism class (`class: None`).
    UnclassifiedField {
        type_name: &'static str,
        field_name: &'static str,
    },
    /// A `ThreadVariant` field appears inside a certified, scored, or authoritative schema.
    ThreadVariantInAuthority {
        type_name: &'static str,
        field_name: &'static str,
    },
}

impl fmt::Display for SchemaClassificationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptySchema { type_name } => {
                write!(f, "output schema `{type_name}` declares zero fields")
            }
            Self::UnclassifiedField {
                type_name,
                field_name,
            } => write!(
                f,
                "unclassified_field: `{type_name}.{field_name}` lacks a §43.1 determinism class (INV-SUB-23)"
            ),
            Self::ThreadVariantInAuthority {
                type_name,
                field_name,
            } => write!(
                f,
                "thread_variant_forbidden: `{type_name}.{field_name}` is ThreadVariant inside an authoritative/certified schema (INV-SUB-23)"
            ),
        }
    }
}

impl std::error::Error for SchemaClassificationError {}

/// Validates an [`OutputSchema`] against INV-SUB-23:
/// - rejects empty schemas;
/// - rejects any field with `class == None` (`UnclassifiedField`);
/// - rejects any `ThreadVariant` field when `schema.authoritative` or `require_authoritative` is true.
pub fn validate_output_schema(
    schema: &OutputSchema,
    require_authoritative: bool,
) -> Result<(), Vec<SchemaClassificationError>> {
    let mut errors = Vec::new();
    if schema.fields.is_empty() {
        errors.push(SchemaClassificationError::EmptySchema {
            type_name: schema.type_name,
        });
    }
    let forbid_thread_variant = schema.authoritative || require_authoritative;
    for field in &schema.fields {
        match field.class {
            None => errors.push(SchemaClassificationError::UnclassifiedField {
                type_name: schema.type_name,
                field_name: field.name,
            }),
            Some(OutputClass::ThreadVariant) if forbid_thread_variant => {
                errors.push(SchemaClassificationError::ThreadVariantInAuthority {
                    type_name: schema.type_name,
                    field_name: field.name,
                });
            }
            Some(_) => {}
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}
