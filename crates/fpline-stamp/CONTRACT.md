# Crate Contract: fpline-stamp

- Crate: fpline-stamp
- Layer: K
- Subsystem: Stamp
- First ship: M0 (`Page 700 re-render`)
- Bead: BD-091 (`fpl-bd-091-cig`)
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

## Inputs

- Shared concept map bytes from `registries/ferc_xbrl_concepts/<taxonomy_version>.toml` pinned
  by exact SHA-256 digest (identical file parsed by `fpline-filing::mapping::ConceptMap`).
- `FilingSpec` (`fsp_*`) naming the form (`"6"`), form year, edition-dated rule citation
  (`G-FILE-3`), filer test, due-date rule, renderer version, and concept-map pin.
- `fpline_cos::Page700Rules`, a slice of `fpline_claim::FilingSelection` records (any order;
  unrelated respondents/periods are ignored cleanly), sender `Label`, and `ViewContext`.
- Optional cross-schedule inputs (line 10 revenue, line 11 barrels, line 12 barrel-miles,
  pages 600-601 comparison figures, CER monthly sum, prior two years' line 9 and proposed
  index change for separate PCT screening).
- Three cited `gtr_*` statuses `(KA-FILE-01, row oracle, GATE-TRF-01)` for the `§28.10` guard.
- Loaded `fpline_registry::wording::WordingLint` (`registries/wording.toml`).

## Outputs

- Immutable `Draft` (`drf_*`) containing: form, form year, respondent CID, period, exact
  `fsp_*` citation, re-rendered Page 700 lines citing source `FilingFact` identities,
  recorded differences (`DraftDiff`, never auto-corrected), explicit `DraftGap` records
  (never plugged), `EditCheck` (`edc_*`) records, separate `PctScreen` and revenue/COS
  `Rational` ratio, `AssuranceGuard` disposition (`screen-only` unless all three cited `gtr_*`
  statuses are `PASS`), exact `DRAFT_WATERMARK` on every page, ten hard-false flags loaded
  dynamically from `registries/flags.toml`, canonical byte serialization, and BLAKE3 digest.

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

## Oracles

- Shared concept map `registries/ferc_xbrl_concepts/2025-v0.toml` (single-file SHA-256 parity
  checked against `fpline-filing::mapping::ConceptMap::load`).
- Synthetic M0 Page 700 re-render fixture set `fixtures/stamp/keystone_p700_2021_2025.toml`.
- `GATE-FILE-05` M0 smoke subset `fixtures/stamp/wording_smoke_subset.toml` checked through
  `fpline_registry::wording::WordingLint` (`registries/wording.toml`).
- `xtask check-flags` static check (`GATE-FILE-04`).

## Known gaps

- `KA-FILE-01` (independent renderer test on `BD-118`'s frozen `KA-RB-05` rows) is out of M0
  scope and deferred to `BD-144` (M1); all M0 CosShadow-based outputs remain `screen-only`.
- Full 300-pair independent `GATE-WORD-01` / `GATE-FILE-05` wording corpus awaits `BD-264`
  (`fpl-bd-264-qcwp`); M0 tests exercise the smoke subset in `fixtures/stamp/wording_smoke_subset.toml`
  and report `BD-264` full-corpus qualification as pending.
- `registries/ferc_xbrl_concepts/2025-v0.toml` carries synthetic placeholder taxonomy package/entrypoint
  SHA-256 hashes until official captured FERC taxonomy zip artifacts are pinned by `BD-265`/`BD-118`.
- Form 2 p.520 and pp. 508-509 renderers belong to `BD-144` / `BD-327` (M1).
