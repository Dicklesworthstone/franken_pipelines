# fpline-xbrl contract (BD-053, partial implementation and qualification)

## Purpose

Provide bounded, source-preserving, sans-I/O decoding for the fixed-width FoxPro
DBF/FPT part of BD-053 and the namespace-aware XML substrate used by its filing
and taxonomy readers. Decode physical records without inventing filing semantics.

## Inputs

`decode_dbf(dbf_bytes, optional_fpt_bytes)` and `decode_dbf_with_limits` decode
caller-supplied byte slices and an optional explicit limit policy. The crate performs no file,
network, clock, environment, database, or global-state operations and has no
production dependencies.

`xml::parse_xml(bytes, XmlLimits)` accepts one UTF-8 XML 1.0 document with explicit
resource bounds. `sha256::sha256_bytes` computes exact source-byte SHA-256 for
provenance and local taxonomy pins, without allocating a copy of the source.

## Outputs

A borrowed `DbfTable`, or a typed `DecodeError` with its file and byte coordinate.
All declared records, including deleted records, and every referenced memo are
validated before a table is returned.

Only the bounded field-descriptor vector allocates. Record and cell iterators
borrow the original input; they do not expand record counts into vectors or copy
memo payloads. Iterator cell errors remain typed, even after eager validation.
The parser identity is `fpline-xbrl.dbf@1`. A failed decode returns no table.

XML decoding returns an immutable document tree with expanded element/attribute
names, in-scope namespaces, ordered text/CDATA/comment/PI content, original byte
ranges, stable element paths and decoded descendant text. All raw ranges resolve
against the original UTF-8 source. A failed parse returns no partial tree.

## Invariants

- Version `0x03`: legacy no-memo fixed-width tables, including FoxPro 2.x.
- Version `0xF5`: FoxPro 2.x memo tables, with ten-byte ASCII block references.
- Version `0x30`: fixed-width Visual FoxPro, including the 263-byte database
  backlink and four-byte little-endian memo references.
- `C` character, `N` numeric, `F` textual float, and `M` memo fields. VFP binary
  `C` and `M` flags are retained. `F` is parsed as an exact lexical decimal.
- FPT text blocks with signature 1, a big-endian length and block size, including
  one-byte block sizes, multi-block payloads, embedded zeros, and empty payloads.

Header and descriptor bytes, code-page mark, update bytes, stored displacement,
declared precision, backlink, deletion status, physical row order, and exact
tokens survive. Cell and descriptor byte offsets resolve into the original DBF;
memo block offsets resolve into the supplied FPT. Character bytes are not
transcoded or trimmed. Unreferenced FPT bytes remain available in the source.

Numeric values use an exact signed `i128` coefficient and lexical decimal scale.
Spaces around a fixed-point token do not alter its value, but remain in `raw`.
The field's declared decimal count is separate from the token's lexical scale.
All-space numerics, zero, negative-zero spelling, missing columns, zero memo
references, and allocated zero-length memos remain distinguishable. Respondent,
row, current-year and prior-year fields retain their independent coordinates.
The decoder does not invent units or identify any column as a filing concept.

XML names use namespace URI and local name; prefix changes do not change name
identity. Default namespaces apply to elements and QName values, never bare
attribute names. Duplicate expanded attributes and invalid namespace bindings
are refused. Whitespace, entity and line-ending decoding remain separate from
the original lexical bytes. Unchanged namespace scopes share immutable storage.

## Refusals

The parser rejects unknown or unsupported versions/types; nullable, hidden-system,
autoincrement and unknown field flags; unsupported header/descriptor extensions;
database-container flags; malformed names or duplicate names; inconsistent
lengths, field displacements, memo declarations or deletion markers; numeric
overflow markers, scientific notation, malformed tokens and excess precision;
missing or unexpected FPT input; truncated/out-of-range/header-overlapping memo
references; unsupported memo signatures; and trailing DBF bytes other than one
optional EOF marker. Reserved header bytes that
can carry transaction/encryption features must be zero in this subset. Legacy
descriptor address bytes are retained without treating them as VFP displacements.
Errors carry only fixed diagnostic categories and input coordinates, never source text.

XML rejects DTDs, external/custom entities, malformed/truncated documents,
multiple roots, invalid XML characters, namespace errors, unsupported versions
or encodings, and exhausted limits. It expands only predefined entities and
numeric character references, without recursively interpreting their results.

## Determinism class

Exact. Identical inputs and limit policy yield identical decoded output. All
numeric operations use fixed-width integers; no floating-point conversion or
platform text transcoding occurs.

## Evidence class of outputs

Outputs are exact neutral physical representations, not admitted `FilingFact`s,
publication evidence, schema mappings, or qualified official data. The caller
must bind DBF and FPT digests and their association into provenance. No text-code
page, memo-to-file association, reporting scope, vintage, or legal authority is
guessed.

## Validity domain

Only the physical dialects and field semantics listed above are supported.
Defaults admit at most 64 MiB of DBF, 128 MiB of FPT, 255 fields, one million
records, four million cells, and 16 MiB per referenced memo. Callers can provide
explicit limits. Bounds are checked before allocation or traversal; counts,
offsets and products use checked arithmetic.

XML supports UTF-8 XML 1.0 with Namespaces 1.0, excluding DTDs. Its defaults bound
input to 32 MiB, element depth to 128, elements to 250,000, attributes/content
entries to one million each, attributes per element to 256, decoded text to
64 MiB and cumulative owned string bytes to 128 MiB. Name and namespace-entry
budgets also apply. Namespace-map copies are charged before allocation; tree
parsing and descendant-text traversal are iterative.

## Oracles

Synthetic tests cover exact signed and large decimals; current/prior separation;
blank/zero distinctions; deletion retention; both memo-reference encodings;
binary character/memo data; one-byte and spanning memo blocks; raw locators;
all required truncation prefixes; malformed metadata, values, references and
lengths; resource bounds; and deterministic mutation/replay. A real `vfp_dbf`
cargo-fuzz target calls the same decoder driver as the mutation integration test.
These are authored checks, not claimed execution receipts.

XML synthetic regressions cover namespace/prefix semantics, nested typed-axis
text, raw locators, Unicode names, declarations/BOMs, normalization, truncation,
malformed grammar, hostile entities and allocation/depth limits. SHA-256 tests
use published known answers and independently calculated padding/block-boundary
vectors. These source-level additions do not establish native execution results.

### Primary format references

The implementation was checked against Microsoft's published format and type
documentation, including the Microsoft-distributed VFP 9 SP2 Help edition:

- [Table header and descriptor layout](https://learn.microsoft.com/en-us/previous-versions/visualstudio/foxpro/st4a0s68(v=vs.80)).
- [VFP 9 SP2 table structure](https://www.vfphelp.com/help/html/465e7a94-51b7-4e0c-98f9-432864fe5bcc.htm).
  This edition supplies the file-type discriminants; the current Learn rendering
  of the older page contains an inconsistent, shifted file-type list.
- [FPT structure and byte order](https://learn.microsoft.com/en-us/previous-versions/visualstudio/foxpro/8599s21w(v=vs.71)).
- [Data and field types, including four-byte VFP memo references](https://learn.microsoft.com/en-us/previous-versions/visualstudio/foxpro/ww305zh2(v=vs.71)).
- [Microsoft's archived Visual FoxPro Data Dictionary article](https://techshelps.github.io/MSDN/BACKGRND/html/msdn_datadict.htm),
  describing the transition from ten-byte FoxPro 2.x references to four-byte VFP
  references. These references define wire facts, not FERC fixture acceptance.
- [XML 1.0, fifth edition](https://www.w3.org/TR/REC-xml/).
- [Namespaces in XML 1.0, third edition](https://www.w3.org/TR/xml-names/).
- [NIST FIPS 180-4, SHA-256](https://nvlpubs.nist.gov/nistpubs/FIPS/NIST.FIPS.180-4.pdf).

## Known gaps

XBRL contexts/facts/taxonomy/linkbases, nullable/system/variable-width fields,
other VFP types encountered in independent official captures, code-page-aware
text interpretation, independently captured BD-285 official known answers,
fresh-process/ISA replay, parser-census qualification and the required million-
input campaigns are not completed. No BD-053 or GATE-SEC-01 closure is claimed.
No XBRL entrypoint or taxonomy pin is fabricated. Schedule interpretation and
`FilingFact` admission remain owned by BD-055 and its source-admission dependencies.
