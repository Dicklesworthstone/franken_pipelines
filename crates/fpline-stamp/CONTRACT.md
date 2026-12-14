# Crate Contract: fpline-stamp

- Crate: fpline-stamp
- Layer: K
- Subsystem: Stamp
- First ship: M0 (`Page 700 re-render`)
- Beads: BD-091 (`fpl-bd-091-cig`), BD-327 (`fpl-bd-327-lo3d`, neutral Form 2 renderer slice)
- **Earliest consuming bead:** `BD-107` (`fpl-bd-107-tuvw`)
- Direct dependencies: `fpline-claim`, `fpline-core`, `fpline-cos`, `fpline-money`, `fpline-registry`, `fpline-time`, `fpline-units`
- Excluded from `BD-240` (`GATE-RB-05`) product closure (`BDF-056`) and from `fpline-service`.

## Purpose

Provide the pure Form 6 Page 700 re-renderer over admitted `FilingSelection` records through
the shared FERC XBRL concept map v0 (`registries/ferc_xbrl_concepts/2025-v0.toml`, `INV-FILE-04`),
computing the Page 700 cost-of-service identity exclusively through `fpline_cos::cos`
(`INV-TRF-06`, `INV-RB-06`). Enforce the `§28.10` three-prerequisite `screen-only` status guard
(`KA-FILE-01`, row oracle, `GATE-TRF-01`), draft watermark, gap-not-plug discipline (`INV-FILE-03`),
unified wording lint (`RenderContext::FilingDraft`), and zero-setter hard-false flag invariants.
Stamp never submits or certifies any filing.

The Form 2 pure renderers `render_form2_p520` and `render_form2_p508` prepare the gas
account and compressor-station pages 508–509 from a sealed neutral snapshot. They
preserve exact source operands, complete typed station contexts and vintages,
calculate source-pinned edit checks, and retain every failed check and missing field.

`serialize_form2_gym_xbrl` exports those draft lines as deterministic XBRL 2.1
instance bytes. It permits only internal Gym worlds and embeds draft, simulation,
source, gap, edit-check and hard-false flag disclosures in standard footnotes.
The caller-layer `fpline_service::stamp_xbrl::export_form2_gym_xbrl` verifies the
actual pinned local taxonomy and runs `fpline-xbrl` over the generated instance;
Stamp retains no dependency on the Layer V decoder.

## Inputs

- Shared concept map bytes from `registries/ferc_xbrl_concepts/<taxonomy_version>.toml` pinned
  by exact SHA-256 digest (identical file parsed by `fpline-filing::mapping::ConceptMap`).
- `FilingSpec` (`fsp_*`) naming the form (`"6"` or `"2"`), form year, edition-dated rule citation
  (`G-FILE-3`), filer test, due-date rule, renderer version, and concept-map pin.
- `fpline_cos::Page700Rules`, a slice of `fpline_claim::FilingSelection` records (any order;
  unrelated respondents/periods are ignored cleanly), sender `Label`, and `ViewContext`.
- Optional cross-schedule inputs (line 10 revenue, line 11 barrels, line 12 barrel-miles,
  pages 600-601 comparison figures, CER monthly sum, prior two years' line 9 and proposed
  index change for separate PCT screening).
- Three cited `gtr_*` statuses `(KA-FILE-01, row oracle, GATE-TRF-01)` for the `§28.10` guard.
- Loaded `fpline_registry::wording::WordingLint` (`registries/wording.toml`).
- Form 2: an immutable `Form2Snapshot` constructed from already authorized source
  projections. Each observation binds its world, anchor, CID, exact reporting period,
  year, vintage, concept, unit, basis, source record/digest and locator. `Form2Rules`
  pins the annual calculation-linkbase digest and shared map, names exact weighted
  calculation relationships, and identifies the fuel and operating-hour bindings.
  The renderer validates these bindings; admission and authenticating the original
  source commitments remain the caller's responsibility.
- Gym XBRL export: the unchanged Form 2 `Draft` and its exact shared `ConceptMap`.
  The map retains declared types, numerator/denominator unit measures, canonical
  taxonomy-manifest and entrypoint SHA-256 pins. The service adapter additionally
  requires a real `TaxonomySet` loaded from pinned local resource bytes.

## Outputs

- Immutable `Draft` (`drf_*`) containing: form, form year, respondent CID, period, exact
  `fsp_*` citation, re-rendered Page 700 lines citing source `FilingFact` identities,
  recorded differences (`DraftDiff`, never auto-corrected), explicit `DraftGap` records
  (never plugged), `EditCheck` (`edc_*`) records, separate `PctScreen` and revenue/COS
  `Rational` ratio, `AssuranceGuard` disposition (`screen-only` unless all three cited `gtr_*`
  statuses are `PASS`), exact `DRAFT_WATERMARK` on every page, ten hard-false flags loaded
  dynamically from `registries/flags.toml`, canonical byte serialization, and BLAKE3 digest.
- Form 2 drafts use the same `Draft` with `form2: Some(Form2DraftEvidence)`. Exact
  rationals and full station dimensions remain separate from rounded display text.
  Every present line cites its upstream record and digest. Missing fields print
  `NotObservable`, generate gaps and suppress incomplete station totals. Shadow-fold
  input adds `uncertified books` to every page watermark. Form 2 evidence is appended
  under a versioned canonical extension; existing Form 6 canonical bytes are unchanged.
- `Form2XbrlInstance` retains immutable XML bytes, their SHA-256, the originating
  draft digest, emitted-fact/line bindings and every original gap. Quantities use
  the rounded printed value with `decimals=scale`; exact operands remain in source
  footnotes. Operating durations use their exact ISO-8601 value without numeric
  unit or accuracy attributes. Missing values produce no fact, including no
  invented nil. Each present fact links to both the draft notice and its source.

## Invariants

- Pure sans-I/O Layer K crate: zero filesystem, network, clock, RNG, `unsafe`, or external
  crate dependencies; zero `fpline-envelope` or `fpline-filing` direct dependencies.
- `INV-FILE-02`: `render_form6_p700` is a pure function of its inputs; permuting `FilingSelection`
  order or adding an unrelated respondent's facts leaves `canonical_bytes()` byte-identical.
- `INV-FILE-03`: missing inputs produce explicit `DraftGap` entries and never synthesize or
  plug line 9 (`FPLINE-REF-107` on any plug attempt).
- `INV-FILE-04`: ingest (`fpline-filing`) and render (`fpline-stamp`) load the single shared
  file under `registries/ferc_xbrl_concepts/` with identical SHA-256 verification.
- `INV-TRF-06` / `INV-RB-06`: cost-of-service arithmetic calls `fpline_cos::cos` directly;
  no second independent COS implementation exists.
- `INV-FILE-08`: every rendered text segment passes `WordingLint` in `RenderContext::FilingDraft`;
  primary-source quotes are exempted solely via `TextSegment::ValidatedQuote`.
- `D-02` / `GATE-FILE-04`: zero literal D-02 flag names or retired aliases appear anywhere in
  `crates/fpline-stamp/`; `HardFalse` has no `bool` constructor and no setter.
- `§28.10`: only `(Pass, Pass, Pass)` across `(KA-FILE-01, row oracle, GATE-TRF-01)` yields
  `Assured`; any single `Pending`, `Fail`, or `OracleBlocked` yields `ScreenOnly`.
- `OPEN-NAMING-PUBLIC` / `INV-RB-09`: public-audience rendering of real pipeline names refuses
  with `FPLINE-REF-346`; non-public/MNPI input on a public venue refuses with `FPLINE-REF-301`.
- Form 2 rendering is internal-only. It never infers source permissions, certifies a
  neutral record, uses Page 700 qualification to elevate Form 2, or rewrites LAUF.
  Page 520 checks describe filing consistency only. A +100% station-fuel discrepancy
  is a `cleaning_hazard` only when source-bound subtotal membership, exact member sums
  and complete coverage prove duplication; numerical doubling alone remains an
  `issuer_discrepancy`. Original rows and the uncorrected total stay in the output.
- ISO-8601 operating durations use exact day/hour/minute/second arithmetic. Calendar
  months/years, negative durations, duplicate components and non-final fractions
  refuse. The parser preserves minute/second fractions without numeric-string coercion.
- Gym XBRL export verifies the original draft digest, all watermarks, printed-line
  census, source coordinates and exact-value/rounding relationship. Full station
  typed text, including CR/LF/tab and XML punctuation, survives escaping. Segment
  and scenario are distinct. Explicit dateTime boundaries preserve the original
  half-open annual period and reporting UTC offset. Exports are bounded to 4,096
  lines and 32 MiB; namespace and parser resource limits fail closed.
- The service adapter verifies the map against the loaded package, actual concept
  datatypes, duration periods and typed-domain references, then checks the decoded
  fact/context/unit census and source-footnote relationships. Custom datatypes
  require a separate schema validator. Successful local decoding is not complete
  XML Schema, dimensional, calculation-linkbase or official FERC validation, and
  cannot qualify `GATE-FILE-01` or supply submission/disclosure evidence.

## Refusals

- `FPLINE-REF-107` `PlugAttempt` (exit 3): any caller attempt to substitute or plug a missing line.
- `FPLINE-REF-301` `SocWall` (exit 7): internal/MNPI/restricted input reaching a public venue (`G-FILE-2`).
- `FPLINE-REF-307` `FlagAssertion` (exit 7): wording lint hit in `RenderContext::FilingDraft` or
  any request to assert a hard-false D-02 flag (`G-FILE-1`).
- `FPLINE-REF-346` `RealPipelineNamed` (exit 7): public-audience render naming a real pipeline.
- `FPLINE-REF-795` `DraftAsFiled` (exit 3): presenting a draft as filed without a `DisclosureAct` (`dsa_*`).
- `FPLINE-REF-796` `NonGaapUnreconciled` (exit 3): seeded non-GAAP figure on Page 700.
- `FPLINE-REF-797` `TaxonomyUnmapped` (exit 3): form year outside shared concept map or unmapped taxonomy.
- `FPLINE-REF-798` `Page700IdentityUnexplained` (exit 3): line 9 disagrees with sum of components without
  an acknowledged edit-check failure.
- `G-FILE-3` refusal (`MissingRuleCitation`, exit 3): missing `fsp_*` or rule citation without an edition date.

## Determinism class

`Exact` across canonical `Draft` bytes, `Money` minor USD cents, `Rational` ratios and PCT
percentage points, `EditCheck` lists, and BLAKE3 digests. No floating-point types appear in
any public signature (`xtask check-claims`).

## Evidence class of outputs

Unqualified draft and round-trip re-render evidence (`screen-only` at M0). Does not assert
external filing, certification, or compliance (`DisclosureAct` `dsa_*` is recorded separately).

## Validity domain

FERC Form 6 Page 700 annual schedules covered by an admitted shared concept map
(`2021..=2025` for `2025-v0.toml`) with exact USD minor-cent `FilingFact` records.
Form 2 supports mapped annual p.520 and pp.508–509 numeric/duration fields, complete
typed station membership and explicitly supplied reporting offsets. Unsupported
dimensions, units, transformations and missing calculation-source pins fail closed.

## Oracles

- Shared concept map `registries/ferc_xbrl_concepts/2025-v0.toml` (single-file SHA-256 parity
  checked against `fpline-filing::mapping::ConceptMap::load`).
- Synthetic M0 Page 700 re-render fixture set `fixtures/stamp/keystone_p700_2021_2025.toml`.
- `GATE-FILE-05` M0 smoke subset `fixtures/stamp/wording_smoke_subset.toml` checked through
  `fpline_registry::wording::WordingLint` (`registries/wording.toml`).
- `xtask check-flags` static check (`GATE-FILE-04`).
- `tests/form2_bd_327.rs`: synthetic source-bound fixtures, duration and subtotal
  known answers, missing-data, foreign-world/year/period/vintage, shared-map mutation,
  rounding, permutation and refusal regressions. Its end-to-end fixture emits
  `fpline.testlog/1` bytes when `FPLINE_TESTLOG_OUT` is set; it does not mint a gate receipt.
- `crates/fpline-service/tests/stamp_xbrl.rs`: an independently declared synthetic
  taxonomy, expected emitted-fact census, exact typed-context/period/unit/duration
  decoding, missing facts, signed rounding, wrong package/type/domain pins,
  actual decoder integer-range refusals, disclosure guards and deterministic bytes.

## Known gaps

- `KA-FILE-01` (independent renderer test on `BD-118`'s frozen `KA-RB-05` rows) is out of M0
  scope and deferred to `BD-144` (M1); all M0 CosShadow-based outputs remain `screen-only`.
- Full 300-pair independent `GATE-WORD-01` / `GATE-FILE-05` wording corpus awaits `BD-264`
  (`fpl-bd-264-qcwp`); M0 tests exercise the smoke subset in `fixtures/stamp/wording_smoke_subset.toml`
  and report `BD-264` full-corpus qualification as pending.
- `registries/ferc_xbrl_concepts/2025-v0.toml` carries synthetic placeholder taxonomy package/entrypoint
  SHA-256 hashes until official captured FERC taxonomy zip artifacts are pinned by `BD-265`/`BD-118`.
- The BD-327 neutral Form 2 renderer and gym XBRL export have not been compiled or run in
  the current environment: neither the pinned Rust toolchain nor `rch` is available.
  Its regression tests still require the authorized remote verification workflow.
- Official annual Form 2 taxonomy/calculation packages, the BD-162 Prover handoff,
  daemon/CLI command integration, CAS log admission and
  independent BD-144 qualification remain outstanding. Tests use explicitly synthetic
  maps and source references and do not alter production taxonomy pins or close BD-327.
