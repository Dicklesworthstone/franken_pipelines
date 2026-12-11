# Crate Contract: `fpline-core`

- **Crate:** `fpline-core`
- **Layer (§42.2):** `S0`
- **Subsystem (§42.3):** `Trench, Plumb`
- **kLOC TARGET (§42.3):** `8`
- **First-ship milestone (§42.3):** `M0`
- **Authoring bead:** `BD-012`
- **Earliest consuming bead:** `BD-013` (`fpl-bd-013-u8u`)

## Purpose

Supply typed identities, portable hashes, deterministic arithmetic and output classes.
This S0 crate has no runtime, clock, I/O or policy authority.
The small BD-409 `rate_basis` module carries an already-selected movement's basis
evidence between M0 consumers without a new crate, persistent family or wire format.

## Inputs

Canonical identity strings or bytes; finite IEEE-754 values; ordered integer or floating-point sequences;
arbitrary byte slices; explicit 256-bit keys and static versioned key-derivation contexts.
FD-CORE-00 pins portable BLAKE3 and software-only libm.
RateBasis inputs include an exact CID, endpoints, service or tariff item, explicit
customer scope, half-open UTC Unix-second interval, world and anchor/sequence/time
knowledge cut; an owner-supplied disposition; original tags and source vintages;
receipt identities/digests, algorithm-tagged source digests, locators and clause authority.

## Outputs

Typed IDs, WorldId, Digest, EffectDigest, checked numerical results and canonical little-endian float bytes.
Constructors validate syntax, not object existence or authority. Malformed input and failed arithmetic
return typed errors.
RateBasis yields an immutable handoff and permutation-stable content fingerprint,
with the five canonical kinds `index`, `cost_based`, `negotiated`, `market_based`,
`settlement`. Unknown/unavailable and conflicted evidence remain separate dispositions.

## Invariants

IDs are never normalized, renumbered or case-folded. Tombstones preserve the original identity.
WorldId has one parser/printer and prints one colon-free key segment.
BLAKE3 modes stay distinct; streaming preserves the selected mode.
Source SHA-256 accepts incremental byte slices with constant hashing storage;
update boundaries never alter the digest. A length beyond SHA-256's byte-aligned
message domain refuses before changing the hash state. Finalization snapshots
the state and does not prevent subsequent updates.
Canonical floats reject NaN, negative zero and infinity, and preserve subnormals.
Integer sums check every intermediate. Floating-point sums use a fixed balanced tree over canonical
indices; duplicate indices refuse. Unsafe Rust, unstable language features and frankensim code are absent.
RateBasis never classifies a source tag or selects a legal version. Original tags
(including empty or unrecognized text) remain exact; citations sort without deletion.
Supported negotiated/settlement bindings require an explicit customer scope. Every
supported citation has a source locator and clause-bound authority. Source SHA-256
and BLAKE3 are distinct, and zero evidence digests refuse. A source owner's filed or
proposed status cannot pass an operative reliance check.

## Refusals

IdError, DigestError, Sha256LengthError, NumericError and ClassificationError are S0 errors, not new product refusal codes.
Calling services map them to their registered refusal. Invalid domains, overflow, nonfinite input,
malformed UTF-8, noncanonical digest hex and malformed worlds never admit a value.
BD-409's structural reliance checks use existing 272 `RateBasisJoinMissing` for
missing, unresolved, conflicted or unrecognized support, and 222
`LegalStatusInsufficient` for filed/proposed evidence used operatively. Malformed
handoff syntax remains a neutral `RateBasisError::Invalid`, not a new refusal code.

## Determinism class

Identity values and exact sums are Exact. Digests, canonical float bytes and det's contract are
BitwisePortable. The portable implementation remains a candidate until independent GATE-DET-01 evidence
qualifies both lanes. Fixed-order reduction is deterministic for its canonical input.
ClassifiedOutput marks homogeneous output values; Classified<T, C> carries field-level classes.
The sealed AuthorityClass trait excludes ThreadVariant. A class marker is not a gate certificate.
RateBasis fingerprints bind every retained scope, cut, disposition and evidence
field; citation permutation leaves them unchanged. This adds no gate qualification.

## Evidence class of outputs

These are neutral S0 primitives, not Claim or LegalFact objects. They assert no physical accuracy,
operator authority, regulatory qualification or forecasting skill. Domain owners attach that evidence.
RateBasis is likewise an owner-supplied evidence handoff. Its authority and receipt
references are not authenticated here; a consuming adapter must bind them to its
admitted selection at the same world, movement and cut, then apply its existing
disclosure and legal reliance controls. It grants no export right or rate finding.

## Validity domain

Finite binary64 arithmetic without fast-math, x87 or flush-to-zero on the pinned toolchain.
IDs are bounded ASCII with explicit prefixes. OPIDs are positive u32 values in canonical decimal;
seal8 is lowercase hexadecimal. Underflow may produce a retained subnormal or positive zero.
RateBasis permits at most 4,096 citations and 16 KiB per text field. Effective
intervals are nonempty with a representable signed-second duration. Supported
movements retain their own grain; no carrier COS allocation, ceiling arithmetic,
new classification policy or legal-status automaton is introduced.

## Oracles

Official BLAKE3 1.8.2 fixtures cover 35 cases in three modes; registries/fd-core-00.toml pins their SHA-256.
Exact identities and ln(2^-1074) supply numerical edge answers.
`data/fixtures/bd-012/world_id_corpus.toml` is the shared valid/malformed WorldId grammar corpus.
Properties cover 4,098 hashing split boundaries, reductions with 1/2/8 workers, immutable tombstones
and hidden/observable key separation at the actual 64-bit width over one million stream IDs.
SHA-256 regressions retain published empty, `abc`, long-message and million-`a`
answers, and independently pinned block/padding-boundary vectors. Incremental
tests split those inputs at every byte and across irregular updates, snapshot
prefixes, and check atomic refusal at the message-length limit. These newly added
incremental regressions still require Rust execution on the pinned workflow.
Pinned Linux x86_64 debug/release tests and strict Clippy pass.
The negative Clippy probe rejects all 15 forbidden call sites.
BD-409's synthetic structural tests cover all five canonical kinds, preserved unknown
tags, required movement scope, citation permutation, complete fingerprint binding,
272 missing/conflicted support, and 222 filed/proposed operative reliance. These
tests are not sealed movement fixtures or production adapter execution evidence.

## Known gaps

**Partial BD-012 delivery.** No GATE-DET-01 PASS or bead closure is claimed.
The independently frozen 10,000-input KA-SUB-12 corpus, aarch64-darwin debug/release observations,
paired-lane collection, FMT-TESTLOG-1 evidence script, downstream
unclassified-field scanner and upstream check-layers closure witness remain outstanding.
The FD-CORE-00 package pins are recorded separately; per-profile admission of both packages
through franken-stack.lock and check-stack-lock remains outstanding.
The full runtime-prefix register belongs to BD-018; core includes the §0.3 selection and shared
consumer primitives. Syntax never substitutes for a resolved registry entry.
**Partial BD-409 delivery.** The neutral handoff does not complete BD-079/BD-089
adapter absorption, KA-RB-02 byte identity, BD-062 sealed movement goldens,
prior-cut tariff-amendment replay or the FMT-TESTLOG-1 end-to-end evidence. The M1
classifier and persisted `rbs_` row remain owned by BD-128. No bead closure or
acceptance result is claimed for this module's newly added tests until they run.
