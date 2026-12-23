# fpline-formats contract (BD-013, partial qualification)

- **Earliest consuming bead:** `BD-014` (`fpl-bd-014-gxf`)

## Purpose

Provide the S0 binary framing kit, lossless neutral FMT-QTY-1 records and the
neutral canonical FMT-TESTLOG-1 NDJSON codec. These records are usable by later
units, money, ledger and evidence consumers without dependency cycles.

The neutral `xml` module supplies the bounded XML 1.0 / Namespaces 1.0 tree
reader shared by XBRL and eCollection. Its implementation is unchanged from the
existing XBRL substrate: UTF-8 input, expanded names, exact source ranges,
ordered text/CDATA/comment content and explicit resource limits. DTDs, external
entities, malformed documents and exhausted bounds refuse. It performs no URI
retrieval, schema validation, filing interpretation or source admission.
`fpline-xbrl::xml` reexports these same types for existing consumers.

The `cas` and `merkle` modules hold the FMT-CAS-1 records shared by the object store
and ledger recovery: root manifests, OB-SEAL journal records, 4 MiB chunking and the
fanout-16 tree. `CasManifest::check_payload` checks each chunk's length and digest, the
total length and the raw SHA-256 of bytes the caller reads. No file is opened here.

## Inputs

Binary byte slices, structural QtyParts, neutral testlog Values and Records.
XML byte slices and explicit XmlLimits are accepted by `xml::parse_xml`.
No domain registrations, clocks, network calls or mutable global state are read.

## Outputs

Typed decoded records or CodecError. QtyParts, VersionPolicy and Value are Exact;
Frame and Record are BitwisePortable through ClassifiedOutput. FPLN integer fields
are little-endian. The neutral quantity amount is mantissa times 10^-scale.

## Invariants

FMT-QTY-1 v1 has kind 1. A frame has FPLN magic, u16 kind, u16 version, u32 body
length, body and u32 CRC32C of the body. The header is 12 bytes. CRC32C is an
accidental-corruption check, not authentication; content-addressed owners must
bind the complete frame, including its header, into their digest.

Quantity body order is i128 mantissa, u8 scale, u8 source scale, u8 reporting scale,
u16 kind-text length and its bytes, u16 basis-text length and its bytes, then the
currency discriminator (0 absent, 1 followed by three uppercase ASCII bytes).
Scales are 0..38. Kind/basis identifiers are bounded ASCII (alphanumeric, dash,
underscore, period), at most 64/128 bytes respectively. Currency is structurally
three uppercase letters. Registration and dimensional/currency compatibility are
the downstream adapter's responsibility. No rounding, normalization, f64 coercion
or assumption that currency implies a particular scale occurs here.

Decoding requires exactly one complete frame, checks the format's length bound
before borrowing/slicing, and never allocates from the advertised length. It
rejects trailing bytes and malformed payloads even when their CRC was recomputed.
No failure maps to an empty/default record.

Testlog v1 has the 24 keys in BD-042's order and LF termination. The codec validates
JSON/typed-value shape, tagged seed shape, numeric spelling, duplicate keys, sorted
set-valued maps, and NFC strings. Non-ASCII normalization uses pinned Unicode
15.0.0 canonical tables independently extracted from Python's unicodedata;
Hangul decomposition/composition is algorithmic. Text is never silently normalized.
For typed f64 values, finite canonical bits must agree with the decimal text.
The decimal spelling is the shorter of Rust's shortest round-trip Display and
lower-exponent forms, with Display preferred on a length tie. This fixes one
representation instead of admitting aliases such as 1 and 1.0.
Quantity integers and seed integers retain their exact decimal strings.
Record construction canonicalizes key order; decoding rejects noncanonical input.

## Refusals

Typed errors cover bad magic, wrong kind, version unsupported/archived decoder
required, truncation, length bounds, checksum, trailing bytes, malformed fields,
duplicate keys, UTF-8, JSON, NFC/canonical spelling, missing fields and depth.
These are S0 errors, not product FPLINE-REF codes.
XML uses its existing typed XmlError with a fixed category, source-byte offset
and static detail. Failed parsing returns no partial document tree.

## Determinism class

Exact for quantities and metadata; BitwisePortable for encoded bytes. Fixed-order
integer CRC32C and canonical key ordering make arrival order irrelevant. Float
bits use fpline-core's one canonical-float rule. Rust's pinned toolchain determines
typed-f64 shortest decimal formatting. No platform transcendentals or SIMD code
are added in this crate.

## Evidence class of outputs

Neutral representations only. Successful decode does not certify a scientific
claim, classify evidence or admit a test witness. Consumers retain lineage and
validate semantics before granting authority.

## Validity domain

Binary body bounds are per format; FMT-QTY-1 is bounded by its field widths.
Live version dispatch admits N and N-1 only when they actually shipped; v1 has
no fictitious predecessor and refuses version 0. Test-only kind 65535 has three
fixture versions solely to prove dispatch/migration, and is not a durable format.

Testlogs have a 1 MiB per-record bound, 32 MiB per-log bound, recursion depth 32,
and typed text values of at most 4 KiB. The neutral codec does not validate
run bracketing, registry membership, comparisons, redaction, digest bindings or
eligibility of evidence; those predicates belong to BD-042 and its consumers.

## Oracles

The standard CRC32C check for ASCII 123456789 is 0xe3069283.
Pinned quantity goldens are authored from the documented wire layout independently
of the candidate encoder, including both i128 extremes, negative values, differing
source/reporting scales, Dth/Mcf/bbl/fraction records and USD/CAD records.
Fixtures include a version-dispatch kind and a three-record testlog protocol
sample. The sample is fixture data, not a report of a live test run.
The manifest pins fixture SHA-256 and BLAKE3 digests.

Tests check every truncation prefix and payload bit flip, valid-CRC malformed
payloads, advertised-length bounds, precision preservation, canonical set ordering,
version migration and malformed/noncanonical testlog input. Deterministically
seeded mutation smoke exercises both binary and NDJSON decoders.

## Known gaps

This is a functional codec implementation, with BD-013 qualification still partial.
The required 24-hour fuzz campaign, cross-ISA/debug-release byte comparison,
independent fixture review and BD-042 evidence-admission replay have not been
completed. No gate or bead closure is claimed. The bootstrap fixture tests do not
substitute for those gates. Full fuzz-target registration awaits BD-011; bounded
deterministic smoke tests are included now. Archived-decoder custody belongs to
BD-239. Domain Money/ExactQty adapters belong to BD-014/015 and are not fabricated
by the neutral codec. Later binary formats retain their separate owning beads.
