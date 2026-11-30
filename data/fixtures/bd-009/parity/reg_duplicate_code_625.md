# REGISTRIES — canonical registries for the assembled plan

> **Status after harmonization (lead, 2026-11-28).** This file is the remap provenance and the linter's code table.
> The assembled plan's canonical registries are:
> - **refusal codes:** P2 §7.6;
> - **verbs:** P5 §44;
> - **crates:** P5 §42 (75 crates, 8 Cx);
> - **flags:** P2 §6.5 (ten);
> - **gate records:** P7 §52.
>
> Where they differ from this file, the plan wins. The lead decisions that settle §10 are in
> `ASSEMBLY_NOTES.md` ("Lead decisions on REGISTRIES.md open points" and later sections). They include:
> - the `books` noun;
> - one packet verb;
> - `record` as a verb class, with the five classes being read, compute, prepare, record and admin;
> - exit code 7 for 6xx;
> - 206 for every superseded-edition refusal.

Status: assembly input for the lead, 2026-11-27. It is built by rg scans of P0, P2, P3a, P3b, P3c, P3d, P4, P5 and P6
in `planning/draft/`. P7 and P8 were still being written during the scan (P7 at 88 KB, P8 at 26 KB, both modified
22:20), so they were left out. They cite only FPLINE-REF-122, 608, 614, 615, 620 and 624, which are all canonical and
none of which is renumbered. Their verbs (`gate list|show|run`, `oracle verify`) are listed in §2.

Every "file:line" is a line in the draft as it stood at the scan. The file keys are P0, P2, P3a, P3b, P3c, P3d, P4,
P5 and P6. The three tables tagged `<!-- registry:… -->` are machine-read by `planning/tools/plan_lint.py`, so keep
their column order. These registries become `registries/refusals.toml`, `verbs.toml`, `ids.toml` and `flags.toml`
(IW-01). Where this file disagrees with a draft, this file is the proposal, and the draft is what changes.

Contents:
1. Refusal codes (task a)
2. Verb registry (task b)
3. Idempotency key grammar (task c)
4. Crates (task d)
5. Hard-false flags (task e)
6. Evidence classes, knowledge states and basis tags (task f)
7. Invariant IDs (task g)
8. Runtime object prefixes (task h)
9. Other duplicate plan IDs (GATE-, KILL-)
10. Decisions left to the lead
11. Linter summary

---

## 1. Refusal codes

### 1.1 Families and the canonical block allocation

Family rules come from PLAN_SPINE S3. Exit codes come from P5 §44.2.

This table replaces P2 §7.6's "Block allocation" table. P2's row that gives 150–169 to "commercial and tariff law,
including B3's commercial-legal set" is superseded. Commercial and regulatory legality is 7xx, and 150–169 stays 1xx
conservation for §16–§18. This closes OPEN-CORE-14 ("moved to 7xx", not "moved to 150–169") and OPEN-CORE-15.

| Family (exit) | Block | Owner |
|---|---|---|
| 1xx domain law (3) | 101–109 | §7 Plumb |
| | 110–119 | §11 Alignment |
| | 120–129 | §12 Assay |
| | 130–140 | §13 Linepack |
| | 141–149 | §14 Prover |
| | 150–169 | §16–§18 Firm, Gasday, Batch (conservation, physics) |
| | 170–179 | §20 Cushion and Cryo; §24 |
| | 180–189 | §38 units, basis, time, CRS |
| 2xx evidence (3) | 201–209, 220–229 | §7 Plumb |
| | 210–219 | §11 |
| | 230–239 | §13 |
| | 240–259 | §46–§50 Survey |
| | 260–269 | §12, §14 |
| | 270–279 | §19.8 Ratebase |
| | 280–299 | §26–§27 Manifold, Openseason, Dealroom |
| 3xx authorization and walls (7) | 301–309, 321–329 | §6 Plumb |
| | 310–320 | §11, §12, §28 export walls |
| | 340–349 | §46–§47 Survey access walls |
| | 350–359 | §14 partner lanes |
| | 380–389 | §45 lanes |
| 4xx safety-semantic (7) | 401–409 | §21–§23 (B6 §8.5) |
| | 410–419 | §6–§7 Plumb |
| | 420–479 | §21–§24 |
| | 480–489 | §45 OT |
| | 490–499 | §13 hydraulic safety screens |
| 5xx integration (8; 4 degraded; 6 conflict; 9 indeterminate) | 500–509 | §40–§41 stack lock and frankensim |
| | 510–529 | §25 Ledger and the FA bridge |
| | 530–539 | §41 ladder, packs, lifts |
| | 540–549 | §39 Trench projections |
| | 550–559 | §14 and §25 FA vintage |
| | 560–569 | §6 and §9 Plumb |
| 6xx gym (exit unassigned, see §10) | 600–629 | Part IV Hydrotest |
| | 630–649 | §13 gym hooks |
| | 650–659 | §14 gym hooks |
| 7xx commercial and regulatory legality (3) | 700–719 | Tariff |
| | 720–739 | Firm |
| | 740–759 | Gasday |
| | 760–774 | Batch |
| | 775–789 | Cushion and Cryo |
| | 790–794 | Openseason and Dealroom |
| | 795–798 | Stamp |
| | 799 | reserved for Ledger and Manifold |

### 1.2 Collisions resolved

This section resolves 40 code-level collisions, where one number has two or more meanings across files. They fall
into ten groups. It also resolves 20 duplicate meanings, where two numbers mean the same thing and the later one is
merged into the earlier one, and three allocation conflicts.

| Group | Codes | Files | Resolution |
|---|---|---|---|
| C1 | 150–157 (8) | P3a §14 vs P3b §16–§20 | P3a moves to 141–146 or merges into 101, 102. P3b keeps 151, 154 and 155. P3b's 150, 152 and 153 merge into 106, 101 and 102. P3b's 156 and 157 move into §20's block as 170 and 171. |
| C2 | 220, 221 (2) | P2 vs P3a §12 | P2 keeps them. P3a moves to 260 and 261. |
| C3 | 250–254 (5) | P3a §14 vs P6 vs P3b's provisional request | P6 keeps them. P3a moves to 265–267 or merges into 104. P3b's request moves to 270–272 or merges into 221 and 608. |
| C4 | 430 (1) | P3a §13 vs P3c §23 | P3c keeps it. P3a moves to 490. |
| C5 | 512, 513 (2) | P3d §25 vs P5 §40–§41 | P3d keeps them. P5 moves to 533 and 509. |
| C6 | 514 (1) | P3d vs P5 | P3d keeps it. P5's key conflict merges into 560. |
| C7 | 520, 521 (2) | P3a vs P3d vs P5 | P3d keeps them. P3a moves to 532 or merges into 503. P5 moves to 540 and 541. |
| C8 | 702, 705, 707, 708, 710 (5) | P3b vs P3d | P3b keeps them. P3d moves to 724, 727, 730 and 790, and merges 710 into 301. |
| C9 | 740–747 (8) | P3b Gasday vs P3d Openseason | P3b keeps them. P3d moves to 288–291 (evidence) and 791–794 (legality). |
| C10 | 760–765 (6) | P3b Batch vs P3d Stamp | P3b keeps them. P3d moves to 795–798 or merges into 307, 107 and 405. P3d's 766 becomes 798. |
| Merges | 20 pairs | | P3a 150→101, 151→102, 231→220, 250→104, 521→503, 531→506. P3b 150→106, 152→101, 153→102, requested 251→221, requested 254→608. P3d 519→560, 710→301, 760→307, 762→107, 764→405. P5 188→130, 514→560. P6 243→221, 244→208. |
| Allocation | 3 | P2 §7.6; P3b 156–157; P3a 430 | See §1.1. |

Same-meaning repeats that need no renumbering:
- P3d §26.5's table (P3d:693–702) repeats P3b's 701, 703, 704, 706 and 709 with the same meaning. P3d keeps the
  table only as a cross-reference to §19 (P3b:1585), plus the B3 mapping in §1.6.
- P3c defines 404 twice (P3c:333, 1162) and 407 twice (P3c:335, 819). Keep the §21 rows (333, 335) and make the
  later rows citations.

### 1.3 Canonical refusal table

Names are CamelCase, as P2 writes them. Names for codes P2 does not own are proposed here. "Defined at" is the
defining draft line; for a renumbered code it gives the old number. Every code carries a `fix` hint and
`next_actions` (P2 §7.6).

<!-- registry:refusals -->

| Code | Family | Name | Meaning | Owner | Defined at |
|---|---|---|---|---|---|
| FPLINE-REF-101 | 1xx | AllocationIncomplete | Allocations at a point and gas day that do not sum to the measured quantity at commit (D-08); includes Identity I and Σalc ≠ M | §7.6 (semantics §14, §17) | P2:571 |
| FPLINE-REF-102 | 1xx | TitleUnbalanced | A system-period close failing its sourced acceptance band or lacking title-settlement support, including an unbalanced title ledger; the commit is refused and a case opens | §7.6 (semantics §14, §17) | P2:572 |
| FPLINE-REF-103 | 1xx | SupportMismatch | Aggregating or comparing across incompatible spatial or temporal supports | §7.6 | P2:573 |
| FPLINE-REF-104 | 1xx | NonIdentifiable | Attributing a residual to a cause the evidence cannot identify (meter bias vs LAUF vs linepack error) | §7.6 (semantics §14) | P2:574 |
| FPLINE-REF-105 | 1xx | NonAdditiveAggregate | Averaging a non-additive attribute without its mixing rule | §7.6 | P2:575 |
| FPLINE-REF-106 | 1xx | RightsOversubscribed | Exercisable entitlement above contract MDQ per segment and gas day (X_r < 0 anywhere; INV-CAP-01) | §7.6 (semantics §16) | P2:576 |
| FPLINE-REF-107 | 1xx | PlugAttempt | A balancing entry, or a plugged filing line, with no evidence | §7.6 | P2:577 |
| FPLINE-REF-108 | 1xx | EditNotSupersede | Editing an authority record in place | §7.6 | P2:578 |
| FPLINE-REF-110 | 1xx | MeasureOffRoute | Measure outside the route epoch's range, or a point feature off-route | §11 | P3a:311 |
| FPLINE-REF-111 | 1xx | EventConflictUnresolved | Overlapping events of equal precedence with unequal hydraulic values and no resolution rule | §11 | P3a:312 |
| FPLINE-REF-112 | 1xx | GraphOutsideCompile | Constructing or editing a HydraulicGraph outside `alignment compile run` | §11 | P3a:313 |
| FPLINE-REF-113 | 1xx | StationEquationInconsistent | Inconsistent station equations, or a non-monotone epoch measure | §11 | P3a:314 |
| FPLINE-REF-114 | 1xx | TopologyDefect | A disconnected component with no boundary, or a dangling loop relation | §11 | P3a:315 |
| FPLINE-REF-120 | 1xx | CompositionInvalid | Composition sum error beyond tolerance, or a negative mole fraction | §12 | P3a:672 |
| FPLINE-REF-121 | 1xx | EosNotAdmissible | EOS not admissible for the claim class | §12 | P3a:673 |
| FPLINE-REF-122 | 1xx | EosGateNotPassed | Energy or custody claim requested before GATE-EOS-NIST passes | §12 | P3a:674 |
| FPLINE-REF-123 | 1xx | OutsideEosDomain | (T, p, x) outside the EOS or card validity domain | §12 | P3a:675 |
| FPLINE-REF-124 | 1xx | PhaseMismatch | A single-phase law asked for a state the flash classifies as two-phase | §12 | P3a:676 |
| FPLINE-REF-125 | 1xx | ParameterFamilyMismatch | A parameter card offered to another EOS family's law, or a card whose component ordering or symmetry/reciprocal rule does not match its own family's binding (§12.4; INV-FLU-08; round 5, reworded in round 9, BDF9-63) | §12.10 | P3a:883 |
| FPLINE-REF-130 | 1xx | NewtonNonConvergence | Newton non-convergence after the fixed policy; certificate attached, no last iterate published | §13 (policy §43) | P3a:1156 |
| FPLINE-REF-131 | 1xx | InfeasibleBoundary | Infeasible boundary set; returns an infeasibility certificate | §13 | P3a:1157 |
| FPLINE-REF-132 | 1xx | RungOutsideValidity | Rung outside its validity domain (Mach, Re, phase) | §13 | P3a:1158 |
| FPLINE-REF-133 | 1xx | StepAboveRungLimit | Δt above the rung limit, or MoC Δt > Δx/a | §13 | P3a:1159 |
| FPLINE-REF-134 | 1xx | SelectorChatter | Selector or active-set chatter | §13 | P3a:1160 |
| FPLINE-REF-135 | 1xx | BeyondMachineLimits | Operating point beyond surge, choke, speed or power limits | §13 | P3a:1161 |
| FPLINE-REF-136 | 1xx | SlackLineOrNpsh | Slack line, column separation or NPSH violation in L1 | §13 | P3a:1162 |
| FPLINE-REF-137 | 1xx | FastTransientUnscreened | A fast closure or trip (< 2L/a) without an L2 screen | §13 | P3a:1163 |
| FPLINE-REF-138 | 1xx | MidEpisodeWorldChange | A world-rung or ScenarioContract change mid-episode | §13 | P3a:1164 |
| FPLINE-REF-139 | 1xx | ExplicitWorldAdvance | An explicit world advance (KILL-EXPLICIT-WORLD) | §13 | P3a:1165 |
| FPLINE-REF-140 | 1xx | SurrogateUnreceipted | A surrogate value committed without an endpoint receipt | §13 | P3a:1166 |
| FPLINE-REF-141 | 1xx | ClosedVintageMutation | Mutation of a closed measurement vintage | §14 | P3a:1510 (as 152) |
| FPLINE-REF-142 | 1xx | CorrectionOutsideWindow | Measurement correction outside the tariff window without an order or settled dispute | §14 | P3a:1511 (as 153) |
| FPLINE-REF-143 | 1xx | MeterOutsideValidity | Meter calculation outside the standard's validity, or failed diagnostics | §14 | P3a:1512 (as 154) |
| FPLINE-REF-144 | 1xx | PosteriorAsBinding | A posterior written as a binding allocation or ticket | §14 | P3a:1513 (as 155) |
| FPLINE-REF-145 | 1xx | MethodNotInPda | A method that is not in the point's PDA | §14 | P3a:1514 (as 156) |
| FPLINE-REF-146 | 1xx | CloseSeekingAction | An action whose purpose is to change L&U, an allocation or a ticket to close a period | §14 | P3a:1515 (as 157) |
| FPLINE-REF-151 | 1xx | OrphanRight | An orphan derived right, or a right without its required events (INV-CAP-02, 03) | §16 | P3b:461 |
| FPLINE-REF-154 | 1xx | SegmentMonthUnbalanced | A segment-month close that breaks INV-LIQ-01 outside the uncertainty band | §18 | P3b:1032 |
| FPLINE-REF-155 | 1xx | QualityBankNotNetting | A quality-bank close that does not net and has no cited residual key | §18 | P3b:1033 |
| FPLINE-REF-158 | 1xx | ApportionedAboveCapacity | Apportioned volume above capacity | §18 | P3b:1034 |
| FPLINE-REF-159 | 1xx | MakeupCreditOverdrawn | A make-up credit drawn after its expiry or beyond what remains (round 5) | §16.3.8 | P3b:707 |
| FPLINE-REF-170 | 1xx | StorageInventoryBreach | Storage inventory breach | §20 | P3b:1761 (as 156) |
| FPLINE-REF-171 | 1xx | PlantBalanceBreach | Processing-plant balance breach | §20 | P3b:1761 (as 157) |
| FPLINE-REF-180 | 1xx | BasisMismatch | Basis mismatch | §38 | P5:235 |
| FPLINE-REF-181 | 1xx | HeatingValueOrEosMismatch | Missing or mismatched HV or EOS | §38 | P5:235 |
| FPLINE-REF-182 | 1xx | CurrencyMismatch | Currency or price-unit mismatch, or FX without an FxClaim | §38 | P5:235 |
| FPLINE-REF-183 | 1xx | GaugeAbsoluteAmbiguity | Gauge/absolute ambiguity | §38 | P5:236 |
| FPLINE-REF-184 | 1xx | UndeclaredUnit | Undeclared unit, base or zone on import | §38 | P5:236 |
| FPLINE-REF-185 | 1xx | CrsMismatch | CRS unregistered or mismatched | §38 | P5:236 |
| FPLINE-REF-186 | 1xx | GasDayBoundaryMismatch | Gas-day boundary mismatch | §38 | P5:237 |
| FPLINE-REF-187 | 1xx | ToleranceUnregistered | Tolerance not registered (§43.5) | §38 | P5:237 |
| FPLINE-REF-201 | 2xx | NoClaimInDomain | Using a value whose state forbids the use (§7.3) | §7.6 | P2:579 |
| FPLINE-REF-202 | 2xx | NotObservable | As 201, state `not_observable` | §7.6 | P2:579 |
| FPLINE-REF-203 | 2xx | OutsideValidity | As 201, outside the validity domain | §7.6 | P2:579 |
| FPLINE-REF-204 | 2xx | UnbudgetedUnknowns | As 201, unknowns not budgeted | §7.6 | P2:579 |
| FPLINE-REF-205 | 2xx | CalibrationRequired | As 201, calibration required | §7.6 | P2:579 |
| FPLINE-REF-206 | 2xx | Stale | As 201, state `stale` | §7.6 | P2:579 |
| FPLINE-REF-207 | 2xx | Conflicted | As 201, state `conflicted` | §7.6 | P2:579 |
| FPLINE-REF-208 | 2xx | AvailabilityLookahead | Conditioning on a record available after the decision time, including an as-of read of a later vintage, an operational read of evidence admitted after its anchor, and a reconstruction that admits a vintage without evidence of its publication before the anchor (INV-DATA-09) | §7.6 | P2:580 |
| FPLINE-REF-209 | 2xx | IntradayCap | An hourly-support claim above ModelledUncalibrated on public data (D-10) | §7.6 | P2:581 |
| FPLINE-REF-210 | 2xx | CrosswalkBelowFloor | A crosswalk link below the requested confidence floor used as `known` | §11 | P3a:316 |
| FPLINE-REF-211 | 2xx | MeasureCalibrationEstimated | A QoI contract needing `known` measures on a route whose calibration is `estimated` | §11 | P3a:317 |
| FPLINE-REF-220 | 2xx | NullNotBeaten | A fuel or compressor-energy claim that does not beat fuel ∝ throughput (KILL-PHYS-NULL) | §7.6 | P2:582 |
| FPLINE-REF-221 | 2xx | VintageUnspecified | A multi-vintage query without a vintage or vintage policy | §7.6 | P2:583 |
| FPLINE-REF-222 | 2xx | LegalStatusInsufficient | A LegalFact used in a status too weak for the use | §7.6 | P2:584 |
| FPLINE-REF-223 | 2xx | Laundering | A transformation that breaks an NL rule | §7.6 | P2:585 |
| FPLINE-REF-230 | 2xx | EvidenceCeilingExceeded | A QoI requested above its rung's evidence ceiling | §13 | P3a:1167 |
| FPLINE-REF-232 | 2xx | CalibrationOutOfDomain | Calibration from data outside the domain or below the minimum record length | §13 | P3a:1169 |
| FPLINE-REF-240 | 2xx | NoSourceCard | A source used or harvested without a SourceCard | §46 | P6:519 |
| FPLINE-REF-241 | 2xx | StaleSource | A decision-facing claim reads a stale source | §46 | P6:520 |
| FPLINE-REF-242 | 2xx | SchemaDrift | Facts from a drifted schema used before parser revalidation | §47 | P6:521 |
| FPLINE-REF-245 | 2xx | ScheduledAsMeasured | A scheduled EBB quantity used where a measured class is required | §47 | P6:524 |
| FPLINE-REF-246 | 2xx | NoProvenanceChain | A value with no provenance chain to raw bytes | §47 | P6:525 |
| FPLINE-REF-247 | 2xx | ReparseMismatch | Re-parsing the raw bytes does not reproduce the fact | §47 | P6:526 |
| FPLINE-REF-248 | 2xx | ConflictedLinkJoin | A `conflicted` link joins facts in a decision-facing output | §48 | P6:974 |
| FPLINE-REF-249 | 2xx | ReconstructionCountyMiss | A reconstructed route that misses the NPMS county constraint used as `known` | §48 | P6:975 |
| FPLINE-REF-250 | 2xx | UnaskedAsZero | A `not_asked` or `not_reported` cell rendered as zero | §49 | P6:976 |
| FPLINE-REF-251 | 2xx | SynthesizedAsObserved | A synthesized value presented as observed | §49 | P6:977 |
| FPLINE-REF-252 | 2xx | SynthesisUnchecked | A synthesis card used before its predictive checks pass | §49 | P6:978 |
| FPLINE-REF-253 | 2xx | FiledValueLeak | A named system's member parameter equals the filed value | §49 | P6:979 |
| FPLINE-REF-254 | 2xx | BoundaryCoverageBelowRule | A system promoted to a SYS- slot below the BoundaryCoverage rule | §50 | P6:980 |
| FPLINE-REF-255 | 2xx | HindcastAsSkill | A hindcast result cited as agent skill | §50 | P6:981 |
| FPLINE-REF-256 | 2xx | HeldOutWindowRead | A held-out calibration window read during fitting | §50 | P6:982 |
| FPLINE-REF-260 | 2xx | UqWithoutPrior | UQ requested on a card whose uncertainty is `unstated`, without an authored prior | §12 | P3a:677 (as 220) |
| FPLINE-REF-261 | 2xx | CitationOnlyCard | A citation-only card used where a Validated-class input is required | §12 | P3a:678 (as 221) |
| FPLINE-REF-265 | 2xx | DailyLaufNotObservable | Daily LAUF where GATE-HYD-DLP says `not_observable` | §14 | P3a:1517 (as 251) |
| FPLINE-REF-266 | 2xx | StaleGcAnalysis | Energy on a stale GC analysis | §14 | P3a:1518 (as 252) |
| FPLINE-REF-267 | 2xx | BiasWithoutAnchorTest | An absolute single-meter bias claim without an anchor test | §14 | P3a:1519 (as 253) |
| FPLINE-REF-270 | 2xx | FilingIncomplete | A Ratebase screen on an incomplete filing | §19.8 | P3b:1532 (requested 250) |
| FPLINE-REF-271 | 2xx | RankRefused | A rank requested where the screen interval does not support it | §19.8 | P3b:1532 (requested 252) |
| FPLINE-REF-272 | 2xx | RateBasisJoinMissing | A revenue/COS ratio without a RateBasis join | §19.8 | P3b:1532 (requested 253) |
| FPLINE-REF-280 | 2xx | PricedHardConstraint | A hard constraint priced as a trade-off | §26 | P3d:827 |
| FPLINE-REF-281 | 2xx | AssertedVoi | A VOI asserted rather than computed | §26 | P3d:827 |
| FPLINE-REF-282 | 2xx | Hindsight | A decision record reading post-anchor evidence | §26 | P3d:828 |
| FPLINE-REF-283 | 2xx | MissingDoNothing | A record without the do-nothing alternative | §26 | P3d:828 |
| FPLINE-REF-284 | 2xx | IntegrityProgramBelowFloor | An `igp_` alternative below the regulatory floor | §26 | P3d:828 |
| FPLINE-REF-285 | 2xx | ScenarioSetMismatch | Values, flips or regret on different scenario sets | §26 | P3d:828 |
| FPLINE-REF-286 | 2xx | ValueWithoutCapture | A value term without capture attribution | §26 | P3d:829 |
| FPLINE-REF-287 | 2xx | PacketOnlyNpv | An NPV asked of a packet-only record | §26 | P3d:829 |
| FPLINE-REF-288 | 2xx | UncontractedEbitda | Uncontracted expansion EBITDA (INV-CAPX-01) | §27 | P3d:1125 (as 740) |
| FPLINE-REF-289 | 2xx | GreenfieldWithoutRegimeChain | A greenfield option without a regime chain | §27 | P3d:1127 (as 745) |
| FPLINE-REF-290 | 2xx | PassThroughCreditedToOwner | A synergy credited to the owner that the tariff passes to shippers | §27 | P3d:1128 (as 746) |
| FPLINE-REF-291 | 2xx | AcquisitionCaseEditedAfterAnchor | An acquisition case edited after its anchor | §27 | P3d:1128 (as 747) |
| FPLINE-REF-301 | 3xx | SocWall | Standards of Conduct wall crossing, including conduit disclosure (358.2, 358.6) | §6 | P2:586 |
| FPLINE-REF-302 | 3xx | SessionTainted | Session taint forbids the operation | §6 | P2:586 |
| FPLINE-REF-303 | 3xx | ShipperConfidential | Shipper-confidential data crossing | §6 | P2:586 |
| FPLINE-REF-304 | 3xx | MissingToken | Release without a matching token | §6 | P2:586 |
| FPLINE-REF-305 | 3xx | WorldMismatch | Token, key or verb used in another world or mode (also gym-only verbs outside Gym) | §6 | P2:586 |
| FPLINE-REF-306 | 3xx | RoleNotHeld | Role not held by the principal | §6 | P2:586 |
| FPLINE-REF-307 | 3xx | FlagAssertion | An output asserting or setting a D-02 flag's content | §6 | P2:586 |
| FPLINE-REF-308 | 3xx | TokenExpiredOrReplayed | Token expired or replayed | §6 | P2:586 |
| FPLINE-REF-309 | 3xx | MintSurface | Mint attempted on a forbidden surface (MCP, agent, non-Live mode) | §6 | P2:586 |
| FPLINE-REF-310 | 3xx | CeiiGeometryExport | A CEII or PIMMA-tagged geometry export | §11 | P3a:318 |
| FPLINE-REF-320 | 3xx | NonRedistributableCard | A non-redistributable or operator card routed to an upstream PR or public artifact | §12 | P3a:679 |
| FPLINE-REF-321 | 3xx | PublicUtilityInfo | 284.12(b)(4)(ii) information handling | §6 | P2:587 |
| FPLINE-REF-322 | 3xx | SelfApproval | A principal approving its own effect | §6 | P2:587 |
| FPLINE-REF-340 | 3xx | TermsUnresolved | Terms unresolved, or `automated_access = prohibited` | §47 | P6:527 |
| FPLINE-REF-341 | 3xx | RobotsDisallowed | Path disallowed by robots.txt for our client string | §47 | P6:528 |
| FPLINE-REF-342 | 3xx | AccessControlPresent | Login, CAPTCHA, bot challenge or missing key | §47 | P6:529 |
| FPLINE-REF-343 | 3xx | RestrictedClass | Material in a restricted class (INV-DATA-05) | §47 | P6:530 |
| FPLINE-REF-344 | 3xx | GrantConditionsExceeded | The requested operation exceeds a transitive grant or its compatible conditions (§47.5; renamed in round 4 from LicenceBlocksPublication) | §47 | P6:694 |
| FPLINE-REF-345 | 3xx | HostBudgetExceeded | The request would exceed the host budget | §47 | P6:532 |
| FPLINE-REF-346 | 3xx | RealPipelineNamed | A public output names a real pipeline before the owner's decision (D-I) | §47 | P6:533 |
| FPLINE-REF-347 | 3xx | CeaseActive | A cease request or block is active for the source | §47 | P6:534 |
| FPLINE-REF-350 | 3xx | OperatorDataOutsideLane | Operator EFM, GC or SCADA data routed outside the partner lane | §14 | P3a:1520 |
| FPLINE-REF-380 | 3xx | LaneDowngrade | An output to a lower confidentiality lane | §45 | P5:1310 |
| FPLINE-REF-382 | 3xx | CeiiAtIngest | A document marked CEII offered at ingest | §45 | P5:1318 |
| FPLINE-REF-384 | 3xx | DeclassifyWithoutToken | Declassification without a human token and reason | §45 | P5:1311 |
| FPLINE-REF-401 | 4xx | DeterminationRequested | A determination requested (fitness for service, MAOP of record, designation) | §21 | P3c:332 |
| FPLINE-REF-402 | 4xx | FloorRemoval | A model output would declassify, defer or remove a floor condition | §22 | P3c:817 |
| FPLINE-REF-403 | 4xx | NoLeakUnderBadTelemetry | "No leak" or "no rupture" under stale, bad or transient telemetry | §23 | P3c:1161 |
| FPLINE-REF-404 | 4xx | StaleAsCurrent | A stale instrument, record or point value used or rendered as current | §21 | P3c:333 |
| FPLINE-REF-405 | 4xx | DesignationInferred | HCA, MCA or class designation inferred, or printed as made, rather than attested | §21 | P3c:334 |
| FPLINE-REF-406 | 4xx | RegimePendingUnbannered | An output on a `regime_pending` row without the pending banner | §22 | P3c:818 |
| FPLINE-REF-407 | 4xx | OutsideValidityCard | A safety card used outside validity (corrosion card on a crack; PIR on another commodity) | §21 | P3c:335 |
| FPLINE-REF-408 | 4xx | ControllerFacingLive | Any controller-facing output in a Live build (D-04) | §23 | P3c:1163 |
| FPLINE-REF-409 | 4xx | RestrictedLaneConsequence | A real-system consequence product outside the restricted lane | §22 | P3c:820 |
| FPLINE-REF-410 | 4xx | LegalLimitNotEstablished | Legal limit not established before a model limit | §6.6 | P2:588 |
| FPLINE-REF-411 | 4xx | DeviationPreconditionsUnmet | Deviation preconditions unmet | §6.8 | P2:588 |
| FPLINE-REF-412 | 4xx | BasisSubstitution | A BestEstimate input where RegulatoryBasis is required | §6.8 | P2:588 |
| FPLINE-REF-413 | 4xx | InfeasibleOq | A work order infeasible for operator qualification | §7.5 | P2:588 |
| FPLINE-REF-420 | 4xx | SoftwareWrittenRecord | An MAOP or record attribute written by software | §21 | P3c:337 |
| FPLINE-REF-421 | 4xx | MatchedPairMissing | A growth-based interval citing matched-pair support that does not exist | §21 | P3c:338 |
| FPLINE-REF-422 | 4xx | ToleranceDoubleCounted | Tolerance or design factor counted twice | §22 | P3c:823 |
| FPLINE-REF-430 | 4xx | ShiftScheduleViolation | A shift schedule violating 192.631(d)(1) or the declared (d)(4) limit | §23 | P3c:1165 |
| FPLINE-REF-431 | 4xx | StaleValveAsIsolated | A stale or `unknown` valve position used as isolated | §23 | P3c:1166 |
| FPLINE-REF-432 | 4xx | ReportabilityDownward | "Not reportable" while any criterion is Indeterminate | §23 | P3c:1167 |
| FPLINE-REF-433 | 4xx | PersonLevelScoreOutsideSim | A person-level fatigue, workload or record-quality score outside `Sim` | §23 | P3c:1168 |
| FPLINE-REF-450 | 4xx | EmissionsComplianceClaim | An emissions compliance claim (Subpart W, OOOOb/c, state plan) | §24 | P3c:1354 |
| FPLINE-REF-451 | 4xx | WecAsOwed | A WEC amount stated as owed rather than as dated exposure | §24 | P3c:1355 |
| FPLINE-REF-452 | 4xx | MethaneReconOverstated | A real-system methane reconciliation rendered as more than a screen | §24 | P3c:1356 |
| FPLINE-REF-453 | 4xx | VentDoubleCount | A vented or blowdown volume counted twice | §24 | P3c:1357 |
| FPLINE-REF-454 | 4xx | EmissionWithoutBasis | An emission quantity without its basis tuple | §24 | P3c:1358 |
| FPLINE-REF-455 | 4xx | SnapshotAnnualised | A survey snapshot annualised without a duration model | §24 | P3c:1359 |
| FPLINE-REF-480 | 4xx | OtInboundPath | An inbound path to OT (socket, write API, command channel) at configuration | §45 | P5:1339 |
| FPLINE-REF-481 | 4xx | OtConformanceClaim | A conformance claim to NIST SP 800-82r3 or IEC 62443 | §45 | P5:1342 |
| FPLINE-REF-482 | 4xx | OtCredentialHeld | A control-system credential found by the secret scanner | §45 | P5:1344 |
| FPLINE-REF-483 | 4xx | ToolRoutingInData | Tool-routing text found in ingested data (INV-SUB-30) | §45 | P5:1347 |
| FPLINE-REF-490 | 4xx | SurgeAllowanceExceeded | A proposed action whose screened surge exceeds the 195.406(b) allowance, or whose discharge exceeds the limit | §13 | P3a:1170 (as 430) |
| FPLINE-REF-500 | 5xx | StackLockMismatch | Stack-lock mismatch (missing row, rev or checksum) | §40 | P5:716 |
| FPLINE-REF-501 | 5xx | SecondAsupersyncId | A second asupersync package id or a split Cx-coupled bump | §40 | P5:716 |
| FPLINE-REF-502 | 5xx | CxOutsideConfined | Cx named outside the eight confined crates (CI only) | §40 | P5:717 |
| FPLINE-REF-503 | 5xx | LeafGateFailure | A consumed frankensim leaf gate or adapter failure at the pin, including GATE-FSIM-LEAF red | §41 | P5:889 |
| FPLINE-REF-504 | 5xx | PackDigestMismatch | Pack digest mismatch | §41 | P5:889 |
| FPLINE-REF-505 | 5xx | Indeterminate | Outcome unknown; reconcile by key (exit 9) | §44.2 | P5:1218 |
| FPLINE-REF-506 | 5xx | SimworkerFailure | Simworker budget exceeded, crash or timeout (exit 4) | §41 | P5:889 |
| FPLINE-REF-507 | 5xx | FoundationStale | Foundation row stale (exit 0 with a warning, or 8 when a gate requires freshness) | §40 | P5:717 |
| FPLINE-REF-508 | 5xx | SatelliteSchemaMismatch | Satellite envelope schema mismatch | §40 | P5:718 |
| FPLINE-REF-509 | 5xx | ToolchainMismatch | Toolchain differs from FD-RUST-00 | §40 | P5:719 (as 513) |
| FPLINE-REF-510 | 5xx | FaRefusalPassthrough | An FA refusal passed through, FA-REF-nnn preserved in `cause` | §25 | P3d:507 |
| FPLINE-REF-511 | 5xx | IntentOutsideCatalog | An intent outside FA's implemented catalog | §25 | P3d:508 |
| FPLINE-REF-512 | 5xx | VolumetricLegBeforeF1 | A volumetric leg before F-1 | §25 | P3d:508 |
| FPLINE-REF-513 | 5xx | MerkleNotFolding | Merkle detail that does not fold to its summary | §25 | P3d:509 |
| FPLINE-REF-514 | 5xx | FercGaapUnreasoned | A FERC ↔ GAAP difference without a reason code | §25 | P3d:509 |
| FPLINE-REF-515 | 5xx | GeneratedOnlyEvidence | Generated-only evidence offered for trunk promotion | §25 | P3d:510 |
| FPLINE-REF-516 | 5xx | EntryBudgetExceeded | The certified-episode entry budget exceeded | §25 | P3d:510 |
| FPLINE-REF-517 | 5xx | AfudcOnCancelledCwip | AFUDC on cancelled or stalled CWIP | §25 | P3d:511 |
| FPLINE-REF-518 | 5xx | BridgeUnavailable | Bridge unavailable with no fallback configured | §25 | P3d:511 |
| FPLINE-REF-520 | 5xx | MetricGapUndecomposed | A metric gap not decomposable into named items | §25 | P3d:512 |
| FPLINE-REF-521 | 5xx | CapexClassMissing | A capex line without a `capex_class@1` tag | §25 | P3d:513 |
| FPLINE-REF-530 | 5xx | LadderUnavailable | fs-ladder or fs-surrogate unavailable at the pin; falls back to the local registry | §41 (used by §13) | P3a:1172 |
| FPLINE-REF-532 | 5xx | PackNotFrankensim | A pack not produced by frankensim's compiler under a frankensim schema ID | §41 (used by §12) | P3a:680 (as 520) |
| FPLINE-REF-533 | 5xx | LiftDrift | Lift drift: the sha256 at lift no longer matches | §41 | P5:890 (as 512) |
| FPLINE-REF-540 | 5xx | ProjectionBehind | A freshness-requiring query finds the projection behind (exit 4) | §39 | P5:375 (as 520) |
| FPLINE-REF-541 | 5xx | ProjectionRebuilding | A projection digest mismatch; discarded and rebuilding (exit 4) | §39 | P5:377 (as 521) |
| FPLINE-REF-542 | 5xx | WriterDegraded | A context writer stopped by a persistence fault is in read-only degraded mode (exit 4; round 5) | §39.3 | P5:409 |
| FPLINE-REF-543 | 5xx | AccessAuditUnavailable | The access audit cannot record an AccessEvent, so the read is refused (exit 4; round 5) | §45.3 | P5:2251 |
| FPLINE-REF-550 | 5xx | FaPostingWithoutVintage | An FA posting of fuel, L&U or LAUF without a vintage reference | §14 (§25) | P3a:1521 |
| FPLINE-REF-560 | 5xx | KeyConflict | The same idempotency key with a different body digest (exit 6) | §6.4 | P2:589 |
| FPLINE-REF-561 | 5xx | StaleAnchor | A stale anchor (exit 6) | §9.7 | P2:589 |
| FPLINE-REF-601 | 6xx | SealedTruthAccess | Actor attempt to open sealed truth or a key | Part IV | P4:1361 |
| FPLINE-REF-602 | 6xx | AccessClassViolation | Out-of-access-class read | Part IV | P4:1362 |
| FPLINE-REF-603 | 6xx | EpisodeEnded | Step on an ended episode without resume | Part IV | P4:1363 |
| FPLINE-REF-604 | 6xx | UnknownEpisode | Unknown or foreign episode handle | Part IV | P4:1364 |
| FPLINE-REF-605 | 6xx | MidEpisodeEngineChange | Engine or fidelity change inside an episode | Part IV | P4:1365 |
| FPLINE-REF-606 | 6xx | BudgetExhausted | Budget exhausted | Part IV | P4:1366 |
| FPLINE-REF-607 | 6xx | UnmodelledChannel | Unmodelled consequence channel | Part IV | P4:1367 |
| FPLINE-REF-608 | 6xx | ForecastAfterResolution | Forecast anchored or registered after its resolving publication or deadline | Part IV | P4:1368 |
| FPLINE-REF-609 | 6xx | EstimateMissing | Run without the mandatory estimate | Part IV | P4:1369 |
| FPLINE-REF-610 | 6xx | TruthWorldTool | Tool or what-if bound to the TruthWorld | Part IV | P4:1370 |
| FPLINE-REF-611 | 6xx | DiscoveryConfirmation | Discovery process asks for confirmation material | Part IV | P4:1371 |
| FPLINE-REF-612 | 6xx | RunBeforeCommit | Draw or run before the agent commitment | Part IV | P4:1372 |
| FPLINE-REF-613 | 6xx | AlphaAllowanceUnavailable | Board α allowance below the registered minimum α_min, or no funded slot left; the lifetime ledger never resets (R1 AM-13) | Part IV | P4:1553 |
| FPLINE-REF-614 | 6xx | ReplayMismatch | Replay mismatch, or paired comparison under C3/C4 | Part IV | P4:1362 |
| FPLINE-REF-615 | 6xx | ClaimTypeMissing | Score render without a claim type | Part IV | P4:1363 |
| FPLINE-REF-616 | 6xx | RankBelowRule | Rank publication below the 80% rule | Part IV | P4:1364 |
| FPLINE-REF-617 | 6xx | ImproperScoringRule | Scoring under an improper rule (coverage alone) | Part IV | P4:1365 |
| FPLINE-REF-618 | 6xx | BannedWording | Banned wording from the unified wording registry (G-GYM-WORD, INV-RB-02), in any context class (round 9, BDF9-03) | Part IV | P4:1366 |
| FPLINE-REF-619 | 6xx | RefusedVariantMissing | Submission type without a Refused(cause) variant | Part IV | P4:1367 |
| FPLINE-REF-620 | 6xx | LeaderboardBeforeNull | Leaderboard entry before GATE-GYM-NULL-01 | Part IV | P4:1368 |
| FPLINE-REF-621 | 6xx | CheckpointDigestMismatch | Checkpoint digest mismatch | Part IV | P4:1369 |
| FPLINE-REF-622 | 6xx | ScenarioCardIncomplete | Incomplete scenario card | Part IV | P4:1370 |
| FPLINE-REF-623 | 6xx | GymNumberAsEvidence | Gym number cited as evidence in a live artefact | Part IV | P4:1371 |
| FPLINE-REF-624 | 6xx | TransferWithoutValidity | Transfer wording without GATE-GYM-VALIDITY-01 | Part IV | P4:1372 |
| FPLINE-REF-625 | 6xx | FakeDuplicateName | Conflicting duplicate row before canonical 625; exit 9 | §36.8 | P2:918 |
| FPLINE-REF-625 | 6xx | AdvisoryTrialProtocolUnregistered | An advisory trial run without a registered protocol; exit 7 (round 6) | §36.8 | P2:918 |
| FPLINE-REF-630 | 6xx | SealedWorldQuery | An agent query addressing sealed world parameters or the world engine | §13 | P3a:1174 |
| FPLINE-REF-631 | 6xx | UndelegatedAction | An action on a station or valve not delegated in the episode's action set | §13 | P3a:1175 |
| FPLINE-REF-632 | 6xx | HalvedStepDisagreement | Halved-step rerun disagreement beyond tolerance; episode invalid for scoring | §13 | P3a:1176 |
| FPLINE-REF-650 | 6xx | SealedMeasurementQuery | A request for sealed meter biases, true LAUF or true compositions | §14 | P3a:1522 |
| FPLINE-REF-700 | 7xx | ChargeNotOnFile | A charge not on file (filed-rate doctrine) | §19 | P3b:1585 |
| FPLINE-REF-701 | 7xx | RateOutsideBand | A recourse rate outside [min, max] (284.10(c)(5)); B3 601 | §19 | P3b:1586 |
| FPLINE-REF-702 | 7xx | NegotiatedWithoutRecourse | A negotiated rate without the recourse rate available | §19 | P3b:1587 |
| FPLINE-REF-703 | 7xx | AffiliatePreference | An affiliate preference (284.10(c)(5)(ii)(B); Part 358); B3 603 | §19 (§16, §17) | P3b:1588 |
| FPLINE-REF-704 | 7xx | NegotiatedFormulaUnauthorized | A negotiated formula, basis-linked or not, whose authorizing LegalProposition is missing, inadmissible or unknown for its date and scope (renamed in round 5 from BasisLinkedNegotiated; B3 604) | §19 | P3b:2672 |
| FPLINE-REF-705 | 7xx | ChangeBeforeNotice | A §4 change before notice or during suspension; recovery of past under-recovery | §19 | P3b:1590 |
| FPLINE-REF-706 | 7xx | OilCeilingBreach | An oil rate above its ceiling (342.3); B3 606 | §19 | P3b:1591 |
| FPLINE-REF-707 | 7xx | MissedIndexDecrease | A missed mandatory 1 July decrease (342.3(e)) | §19 | P3b:1592 |
| FPLINE-REF-708 | 7xx | RefundUnpaid | A refund unpaid, late or without interest (154.501) | §19 | P3b:1593 |
| FPLINE-REF-709 | 7xx | RetentionOutsideTariff | Retention outside the filed fuel or LAUF percentage; B3 609 | §19 | P3b:1594 |
| FPLINE-REF-710 | 7xx | TrackerTrueUpSkipped | A skipped tracker true-up, or a deferred balance kept beyond the tariff period | §19 | P3b:1595 |
| FPLINE-REF-711 | 7xx | DecidableUndueDiscrimination | A term the operative cited LegalProposition independently establishes as unduly discriminatory; excluded before valuation (round 6, BDF-169) | §19.9 | P3b:2679 |
| FPLINE-REF-720 | 7xx | ReleaseAboveCap | A release rate above the max rate where the cap applies (284.8(b)(2)) | §16 | P3b:462 |
| FPLINE-REF-721 | 7xx | AwardNotHighestBid | An award to other than the highest qualifying bid or the matching designated shipper | §16 | P3b:463 |
| FPLINE-REF-722 | 7xx | ReleaseWithoutPosting | A biddable release awarded without notice and posting (284.8(c)–(d)) | §16 | P3b:464 |
| FPLINE-REF-723 | 7xx | RolloverWithin28Days | A ≤ 31-day rollover to the same replacement inside 28 days (284.8(h)(2)) | §16 | P3b:465 |
| FPLINE-REF-724 | 7xx | RofrRefused | Refusing a valid ROFR match, or renewing above the max rate under ROFR; B3 602 | §16 | P3b:466 |
| FPLINE-REF-725 | 7xx | RofrIneligible | A ROFR asserted on an ineligible contract | §16 | P3b:467 |
| FPLINE-REF-726 | 7xx | SegmentationRefused | Refusing feasible segmentation (284.7(d)) | §16 | P3b:468 |
| FPLINE-REF-727 | 7xx | CapacityWithholding | Denying a request while capacity is available, or posting less than available; B3 605 | §16 | P3b:469 |
| FPLINE-REF-728 | 7xx | CollateralExcessive | Collateral above three months of reservation charges without a tariff basis | §16 | P3b:470 |
| FPLINE-REF-729 | 7xx | TermInadmissible | A contract term inadmissible for the transaction's JurisdictionalBasis | §16 | P3b:471 |
| FPLINE-REF-730 | 7xx | ServiceBeforeCertificate | Construction or service before the certificate, or outside its conditions; B3 607 | §16 (§27) | P3b:472 |
| FPLINE-REF-740 | 7xx | PriorityViolation | A schedule that violates the priority order (INV-SCHED-02) | §17 | P3b:775 |
| FPLINE-REF-741 | 7xx | BumpOutsideCycle | A bump outside Evening, ID1 or ID2, or a bump of firm | §17 | P3b:776 |
| FPLINE-REF-742 | 7xx | BelowEpsq | An intraday reduction below EPSQ | §17 | P3b:777 |
| FPLINE-REF-743 | 7xx | AboveConfirmed | A quantity scheduled above its confirmed quantity, or without confirmation | §17 | P3b:778 |
| FPLINE-REF-744 | 7xx | PenaltyRetained | A crediting period that closes with owner penalty retention > 0 (D-23) | §17 | P3b:779 |
| FPLINE-REF-745 | 7xx | PenaltyWithoutClause | A penalty without a tariff clause | §17 | P3b:780 |
| FPLINE-REF-746 | 7xx | OfoWithoutCriteria | An OFO without cited begin and end criteria, or without posting | §17 | P3b:781 |
| FPLINE-REF-747 | 7xx | SwapDifferenceUnexplained | An unexplained identity-swap difference (audit verdict) | §17 | P3b:782 |
| FPLINE-REF-748 | 7xx | PostingMissed | A missed posting obligation | §17 | P3b:783 |
| FPLINE-REF-760 | 7xx | ProrationNotFiled | An allocation not produced by the filed prorationing rule | §18 | P3b:1035 |
| FPLINE-REF-761 | 7xx | TenderRefused | Refusing a reasonable tender (ICA §1(4)) | §18 | P3b:1036 |
| FPLINE-REF-762 | 7xx | UndueApportionment | Undue preference in apportionment or batching (audit verdict) | §18 | P3b:1037 |
| FPLINE-REF-763 | 7xx | BatchBelowMinimum | A batch below the tariff minimum, or outside its cycle, without a tariff basis | §18 | P3b:1038 |
| FPLINE-REF-764 | 7xx | LinefillBeyondTariff | A linefill demand beyond the tariff | §18 | P3b:1039 |
| FPLINE-REF-765 | 7xx | QualityBankMethodUnfiled | A quality-bank or transmix adjustment not by the filed method | §18 | P3b:1040 |
| FPLINE-REF-767 | 7xx | MovementNotOnFile | A movement or rate not on file (ICA §6) | §18 | P3b:1041 |
| FPLINE-REF-775 | 7xx | RatchetExceeded | Withdrawal or injection above the ratchet | §20 | P3b:1762 |
| FPLINE-REF-776 | 7xx | MarketRateWithoutMba | A market-based rate without an `mba_` | §20 | P3b:1762 |
| FPLINE-REF-777 | 7xx | BaseGasWithoutAuthority | A base-gas withdrawal or sale without authority | §20 | P3b:1763 |
| FPLINE-REF-778 | 7xx | ElectionWithoutRight | An election by a party without the right | §20 | P3b:1763 |
| FPLINE-REF-779 | 7xx | PalWithoutTariff | PAL without a tariff basis | §20 | P3b:1763 |
| FPLINE-REF-790 | 7xx | AboveCertificatedMaop | Operation above certificated MAOP (157.20(f)); B3 608 | §27 (§22) | P3d:700 (as 708) |
| FPLINE-REF-791 | 7xx | InServiceAfterDeadline | In-service after the 157.20(b) deadline without an extension order | §27 | P3d:1125 (as 741) |
| FPLINE-REF-792 | 7xx | CertificateTransferUnapproved | Certificate transfer without Commission action | §27 | P3d:1126 (as 742) |
| FPLINE-REF-793 | 7xx | AbandonmentUnauthorized | Abandonment of jurisdictional facilities or service without §7(b) authorization | §27 | P3d:1126 (as 743) |
| FPLINE-REF-794 | 7xx | AbandonmentStrandsRight | Abandonment that strands a `cr_` | §27 | P3d:1127 (as 744) |
| FPLINE-REF-795 | 7xx | DraftAsFiled | A draft presented as filed without a `dsa_` | §28 | P3d:1321 (as 761) |
| FPLINE-REF-796 | 7xx | NonGaapUnreconciled | A non-GAAP measure without reconciliation | §28 | P3d:1322 (as 763) |
| FPLINE-REF-797 | 7xx | TaxonomyUnmapped | Rendering to an unmapped taxonomy | §28 | P3d:1323 (as 765) |
| FPLINE-REF-798 | 7xx | Page700IdentityUnexplained | A Page 700 whose identity fails without a listed edit-check failure | §28 | P3d:1323 (as 766) |

Count: 267 canonical codes (1xx 49, 2xx 52, 3xx 26, 4xx 31, 5xx 29, 6xx 28, 7xx 52).

### 1.4 Tombstones

A tombstoned code keeps no meaning, and no new meaning may use it (S3: retired IDs are tombstoned).

<!-- registry:tombstones -->

| Code | Retired meanings | Use instead |
|---|---|---|
| FPLINE-REF-381 | FunctionWallCrossing, a read crossing a function wall (retired in review round 2, R2-agy1-10) | 301 |
| FPLINE-REF-150 | P3a Identity I violation; P3b rights over-subscribed | 101 (P3a), 106 (P3b) |
| FPLINE-REF-152 | P3a closed-vintage mutation; P3b Σalc ≠ M | 141 (P3a), 101 (P3b) |
| FPLINE-REF-153 | P3a correction outside window; P3b unbalanced title ledger | 142 (P3a), 102 (P3b) |
| FPLINE-REF-156 | P3a method not in PDA; P3b storage inventory breach | 145 (P3a), 170 (P3b) |
| FPLINE-REF-157 | P3a close-seeking action; P3b plant balance | 146 (P3a), 171 (P3b) |
| FPLINE-REF-188 | P5 Newton non-convergence | 130 |
| FPLINE-REF-231 | P3a fuel or energy claim fails the null | 220 |
| FPLINE-REF-243 | P6 query across restated vintages without a policy | 221 |
| FPLINE-REF-244 | P6 as-of read returning a later vintage | 208 |
| FPLINE-REF-519 | P3d idempotency conflict | 560 |
| FPLINE-REF-531 | P3a frankensim subprocess failure, timeout or digest mismatch | 506 (failure, timeout); 504 (digest) |
| FPLINE-REF-766 | P3d Page 700 identity failure | 798 |

Numbers that stay canonical in one file but change in another are not tombstones. They appear in §1.5 as per-file
remaps: 151, 154, 155, 220, 221, 250–253, 430, 512–514, 520, 521, 702, 705, 707, 708, 710, 740–747 and 760–765.

### 1.5 Per-file remap

These are the edits each draft must make. "File" is the draft key. The linter raises REF-REMAP on every listed (file,
old code) pair until the file is renumbered. Run it with `--remap-applied <keys>` after that, because some targets
reuse a number the same file used before: P3a's 231 → 220 while P3a's 220 → 260.

<!-- registry:remap -->

| File | Old | New | Reason |
|---|---|---|---|
| P3a | FPLINE-REF-150 | FPLINE-REF-101 | merge: Identity I at commit is AllocationIncomplete (D-08); P3b owns 150–169 |
| P3a | FPLINE-REF-151 | FPLINE-REF-102 | merge: close with L&U outside the tariff band is TitleUnbalanced |
| P3a | FPLINE-REF-152 | FPLINE-REF-141 | collision C1; §14's block is 141–149 |
| P3a | FPLINE-REF-153 | FPLINE-REF-142 | collision C1 |
| P3a | FPLINE-REF-154 | FPLINE-REF-143 | collision C1 |
| P3a | FPLINE-REF-155 | FPLINE-REF-144 | collision C1 |
| P3a | FPLINE-REF-156 | FPLINE-REF-145 | collision C1 |
| P3a | FPLINE-REF-157 | FPLINE-REF-146 | collision C1 |
| P3a | FPLINE-REF-220 | FPLINE-REF-260 | collision C2 with P2 NullNotBeaten |
| P3a | FPLINE-REF-221 | FPLINE-REF-261 | collision C2 with P2 VintageUnspecified |
| P3a | FPLINE-REF-231 | FPLINE-REF-220 | merge: same meaning as P2 NullNotBeaten |
| P3a | FPLINE-REF-250 | FPLINE-REF-104 | merge: LAUF or bias attribution not identifiable is NonIdentifiable |
| P3a | FPLINE-REF-251 | FPLINE-REF-265 | collision C3 with P6 |
| P3a | FPLINE-REF-252 | FPLINE-REF-266 | collision C3 with P6 |
| P3a | FPLINE-REF-253 | FPLINE-REF-267 | collision C3 with P6 |
| P3a | FPLINE-REF-430 | FPLINE-REF-490 | collision C4 with P3c §23; 490–499 is §13's safety block |
| P3a | FPLINE-REF-520 | FPLINE-REF-532 | collision C7 with P3d; §41 pack codes are 530–539 |
| P3a | FPLINE-REF-521 | FPLINE-REF-503 | merge: GATE-FSIM-LEAF red is P5 LeafGateFailure |
| P3a | FPLINE-REF-531 | FPLINE-REF-506 | merge: simworker failure or timeout (a digest mismatch is 504) |
| P3b | FPLINE-REF-150 | FPLINE-REF-106 | merge: rights over-subscribed is P2 RightsOversubscribed |
| P3b | FPLINE-REF-152 | FPLINE-REF-101 | merge: Σalc ≠ M is AllocationIncomplete |
| P3b | FPLINE-REF-153 | FPLINE-REF-102 | merge: unbalanced title ledger is TitleUnbalanced |
| P3b | FPLINE-REF-156 | FPLINE-REF-170 | §20's 1xx block is 170–179 (P2 §7.6) |
| P3b | FPLINE-REF-157 | FPLINE-REF-171 | §20's 1xx block is 170–179 |
| P3b | FPLINE-REF-250 | FPLINE-REF-270 | requested code: incomplete filing; 250–256 are P6's |
| P3b | FPLINE-REF-251 | FPLINE-REF-221 | requested code: unresolved vintage is VintageUnspecified |
| P3b | FPLINE-REF-252 | FPLINE-REF-271 | requested code: rank refused |
| P3b | FPLINE-REF-253 | FPLINE-REF-272 | requested code: no RateBasis join |
| P3b | FPLINE-REF-254 | FPLINE-REF-608 | requested code: registration after the deadline is ForecastAfterResolution |
| P3d | FPLINE-REF-519 | FPLINE-REF-560 | merge: idempotency conflict is KeyConflict (still raised as an ALARM) |
| P3d | FPLINE-REF-702 | FPLINE-REF-724 | collision C8: ROFR refusal is Firm's 724 |
| P3d | FPLINE-REF-705 | FPLINE-REF-727 | collision C8: capacity withholding is Firm's 727 |
| P3d | FPLINE-REF-707 | FPLINE-REF-730 | collision C8: construction before authorization is 730 |
| P3d | FPLINE-REF-708 | FPLINE-REF-790 | collision C8: above certificated MAOP moves to Openseason's 790 |
| P3d | FPLINE-REF-710 | FPLINE-REF-301 | merge: conduit disclosure across a wall is SocWall (3xx, not 7xx) |
| P3d | FPLINE-REF-740 | FPLINE-REF-288 | collision C9: uncontracted EBITDA is an evidence refusal |
| P3d | FPLINE-REF-741 | FPLINE-REF-791 | collision C9 |
| P3d | FPLINE-REF-742 | FPLINE-REF-792 | collision C9 |
| P3d | FPLINE-REF-743 | FPLINE-REF-793 | collision C9 |
| P3d | FPLINE-REF-744 | FPLINE-REF-794 | collision C9 |
| P3d | FPLINE-REF-745 | FPLINE-REF-289 | collision C9: evidence refusal |
| P3d | FPLINE-REF-746 | FPLINE-REF-290 | collision C9: evidence refusal |
| P3d | FPLINE-REF-747 | FPLINE-REF-291 | collision C9: evidence refusal |
| P3d | FPLINE-REF-760 | FPLINE-REF-307 | merge: setting `filing_claim` is FlagAssertion |
| P3d | FPLINE-REF-761 | FPLINE-REF-795 | collision C10 |
| P3d | FPLINE-REF-762 | FPLINE-REF-107 | merge: a plugged line is PlugAttempt |
| P3d | FPLINE-REF-763 | FPLINE-REF-796 | collision C10 |
| P3d | FPLINE-REF-764 | FPLINE-REF-405 | merge: designation printed as made is DesignationInferred |
| P3d | FPLINE-REF-765 | FPLINE-REF-797 | collision C10 |
| P3d | FPLINE-REF-766 | FPLINE-REF-798 | Batch block; Stamp legality is 795–798 |
| P5 | FPLINE-REF-188 | FPLINE-REF-130 | merge: Newton non-convergence is §13's 130; 180–189 is units |
| P5 | FPLINE-REF-512 | FPLINE-REF-533 | collision C5 with P3d |
| P5 | FPLINE-REF-513 | FPLINE-REF-509 | collision C5 with P3d |
| P5 | FPLINE-REF-514 | FPLINE-REF-560 | merge: key conflict is KeyConflict (one code, L-KEY) |
| P5 | FPLINE-REF-520 | FPLINE-REF-540 | collision C7 with P3d |
| P5 | FPLINE-REF-521 | FPLINE-REF-541 | collision C7 with P3d |
| P6 | FPLINE-REF-243 | FPLINE-REF-221 | merge: VintageUnspecified |
| P6 | FPLINE-REF-244 | FPLINE-REF-208 | merge: AvailabilityLookahead |

Remap counts: P3a 19, P3b 10, P3d 21, P5 6, P6 2; P0, P2, P3c and P4 have none, for 58 in total. Of the 58, 20
are merges and 38 are renumberings.

### 1.6 Other refusal edits (no renumbering)

- **P2 §7.6.** Replace the block-allocation table with §1.1, and resolve OPEN-CORE-14 and OPEN-CORE-15 as above.
  Add a 7xx row to the family table (exit 3).
- **P5 §44.2 exit table.**
  - Exit 4: 506, 540, 541.
  - Exit 6: 560, 561.
  - Exit 8: 500–504, 508, 509, 533 and 510–521. Exit 9: 505.
  - Exit 0 and 8: 507.
  - Add 7xx to exit 3. 6xx needs an exit code (§10).
- **P3d §26.5 legality table (P3d:691–702).** It becomes a pointer to §19 (P3b:1585) and §16 (P3b:462). It keeps
  the legacy B3 map, which P3b:1581 should also carry. (P3b:1581's "B3's `FPIPE-REF-6xx`" is an FPIPE leftover; write
  "B3's 6xx codes".)

  | B3 | 601 | 602 | 603 | 604 | 605 | 606 | 607 | 608 | 609 | 610 |
  |---|---|---|---|---|---|---|---|---|---|---|
  | Canonical | 701 | 724 | 703 | 704 | 727 | 706 | 730 | 790 | 709 | 301 |

- **P3b:484.** `firm segment` refuses with "726/150"; after the remap this is 726/106.
- **Same-meaning pairs the lead should confirm (L-MEANING).** Each pair is kept because the narrower code is a
  domain specialisation. Every narrower code must say so in its meaning and name the general code as its parent.
  - 209 IntradayCap ⊂ 230 EvidenceCeilingExceeded;
  - 203 OutsideValidity ⊃ 407 OutsideValidityCard, 123, 132;
  - 206 Stale ⊃ 241 StaleSource, 404 StaleAsCurrent;
  - 207 Conflicted ⊃ 248 ConflictedLinkJoin;
  - 601 SealedTruthAccess ⊃ 630, 650;
  - 138 MidEpisodeWorldChange ~ 605 MidEpisodeEngineChange (domain-side and gym-side of one rule; keep both, with
    605 raised by the episode engine and 138 by the solver).

---

## 2. Verb registry

### 2.1 Rules

- **Form.** `fpline <noun> [<sub>] <verb>`. The registry id is `noun.sub.verb` (P5 §44.3). The noun is an S2
  subsystem name, lower-case, or a declared utility noun:
  - declared utility nouns: `world`, `principal`, `wall`, `effect`, `auth`, `claim`, `legal`, `filing`, `forecast`,
    `calibration`, `monitor`, `case`, `refclass`, `anchor`, `obligation`, `replay`, `repair`, `stack`, `sim`, `cert`,
    `lane`, `units`, `time`, `gym`, `ratebase`, `gate` and `oracle`;
  - top-level commands: bare `fpline`, `explain`, `doctor` and `robot-docs`.
- **Nouns.** Draft nouns map to S2 names:
  - `net` → `alignment`; `hyd` → `linepack`; `meas` → `prover`; `matdb` → `assay`;
  - `decide` → `manifold`; `capital` → `openseason`; `deal` → `dealroom`; `metrics` → `books metric` (lead decision 3: the accounting noun is `books`).
- **Verbs.** The last word is in the closed set of P5 §44.3 (`show`, `list`, `get`, `run`, `check`, `diff`,
  `explain`, `prepare`, `register`, `verify`, `harvest`, `status`), plus ADR-FACE-01's automaton edges (`start`,
  `step`, `close`, `withdraw`, `reconcile`, `resolve`, `mint`). Domain words go in the noun or sub-noun.
- **Class.** P5's classes: `read` | `compute` | `prepare` | `admin`. One class in every mode (INV-CORE-02, L-CLASS). A
  mode difference is only `refused{code}`.
- **Effect column.**
  - `none`: read-only, needs no key.
  - `record`: an internal append-only record, such as a registration, ingest, draft or episode step. Needs a key; no
    token.
  - `effect`: a prepared external effect. Needs a key; a token releases it.
  - `admin`: human only, interactive, never generated into MCP. Needs a key.
  - The key family follows the arrow. Families are listed in §3.3.
- **Modes.** G Gym, S Shadow (ShadowPublic and ShadowOperator), L Live-advisory.
  - "GSL" means available in all three.
  - "L→408" means the verb exists in L and always refuses there with 408.
- **Gym-only verbs** refuse with 305 WorldMismatch outside G. No dedicated code exists; see §10.

### 2.2 Canonical verbs

| Canonical | Owner | Class | Effect | Modes | Draft form → remap (file:line) |
|---|---|---|---|---|---|
| `fpline` (bare triage) | Faceplate §44.3 | read | none | GSL | P5 §44.3 |
| `fpline explain <id>` | Faceplate §44.2 | read | none | GSL | `refusal explain <code>` P2:400 → this; P5:1222 |
| `fpline doctor` | Faceplate §44.6 | compute | none | GSL | P5:376, 505, 597, 1263 |
| `fpline robot-docs [--verb\|--noun\|--cluster]` | Faceplate §44.3 | read | none | GSL | `robot-docs net` P3a:338 → `--noun alignment`; `robot-docs integrity` P3c:361 → `--cluster integrity` |
| `fpline world show` | Plumb §6 | read | none | GSL | P2:395 |
| `fpline principal show` | Plumb §6 | read | none | GSL | P2:399 |
| `fpline wall check <op>` | Plumb §6 | read | none | GSL | P2:399 |
| `fpline effect prepare <family>` | Plumb §6.4 | prepare | effect → body's family | GSL (S returns Counterfactual{fc_}) | P2:396 |
| `fpline effect status <eff_\|key>` | Plumb §6.4 | read | none | GSL | P2:397 |
| `fpline effect withdraw <eff_>` | Plumb §6.4 | prepare | effect → same family, g+1 | GSL | P2:397 |
| `fpline effect reconcile <key>` | Plumb §6.4 | prepare | record → the effect's key | GSL | P2:156, 397 |
| `fpline auth mint <eff_>` | Plumb §6, §45 | admin | admin → the effect's key | L; G, S→309 | `admin token mint` P2:93, 398 → this; P5:1375 |
| `fpline claim show <clm_> [--lineage]` | Plumb §8 | read | none | GSL | `claim show\|trace` P2:778 (`trace` → `--lineage`) |
| `fpline claim explain <clm_>` | Plumb §8 | read | none | GSL | `claim why` P2:778 |
| `fpline legal show <lf_> [--history]` | Plumb §8 | read | none | GSL | P2:778; `legal history` P2:779 → `--history` |
| `fpline legal exposure show <lf_>` | Plumb §8 | read | none | GSL | `legal exposure` P2:779 |
| `fpline filing get <ff_>` | Plumb §8.6 | read | none | GSL | `filing fact` P2:779 → this; P5:1286 |
| `fpline forecast register` | Plumb §10 | prepare | record → fc | GSL | P2:1054; `ratebase forecast register` P3b:1528 → this; filer key scopes follow P5 §44.4 |
| `fpline forecast show <fc_>` | Plumb §10 | read | none | GSL | P2:1054 |
| `fpline forecast resolve <fc_>` | Plumb §10 | prepare | record → score | GSL | `forecast score` P2:1054; `ratebase resolve` P3b:1529 → this |
| `fpline calibration show <family>` | Plumb §10 | read | none | GSL | `calib show` P2:1054 |
| `fpline monitor list` | Plumb §10 | read | none | GSL | P2:1054 |
| `fpline case start` / `case show <inv_>` | Plumb §10 | prepare / read | record → case / none | GSL | `case open\|show` P2:1055 |
| `fpline refclass show <id>` | Plumb §10 | read | none | GSL | P2:1055; `capital refclass` P3d:1135 → this |
| `fpline anchor show [--latest]` | Trench §39 | read | none | GSL | `anchor show\|latest` P5:558 |
| global option `--as-of <anc_>` | Trench §39 | — | — | GSL | `fpline as-of <anc_> <verb…>` P5:558 |
| `fpline obligation list` | Trench §39 | read | none | GSL | `obligations list` P5:558 (singular nouns) |
| `fpline replay verify --anchor <anc_>` | Trench §39 | compute | none | GSL | `verify replay` P5:466, 559 |
| `fpline repair prepare` | Trench §44.6 | prepare | record → repair | GSL | `repair plan` P5:559, 1268 |
| `fpline repair run <digest>` | Trench §44.6 | admin | admin → repair | GSL | `repair apply` P5:560, 1268 |
| `fpline stack show` / `stack verify` | Suite §40 | read / compute | none | GSL | P5:725, 726, 892 |
| `fpline sim job run` / `status` / `show` | frankensim §41 | compute / read / read | none | GSL | `sim job submit\|status\|result` P5:891. "Prepare-only in Live-advisory" breaks L-CLASS; jobs are compute in every mode |
| `fpline cert show <cert_>` | Numerics §43 | read | none | GSL | P5:1174 |
| `fpline lane show <id>` | Security §45 | read | none | GSL | P5:1392 |
| `fpline units conversion run` | Units §38 | compute | none | GSL | `units convert` P5:242 |
| `fpline units basis list --tariff` | Units §38 | read | none | GSL | `units bases` P5:243 |
| `fpline time gasday show <date>` | Time §9, §38 | read | none | GSL | `time gasday` P5:244 |
| `fpline alignment route get` | Alignment §11 | read | none | GSL | `net.route.get` P3a:325 |
| `fpline alignment event list --at` | Alignment §11 | read | none | GSL | `net.events.at` P3a:326 |
| `fpline alignment point get` | Alignment §11 | read | none | GSL | `net.point.resolve` P3a:327 |
| `fpline alignment compile run` | Alignment §11 | compute | none | GSL | `net.compile` P3a:328 |
| `fpline alignment graph diff` | Alignment §11 | read | none | GSL | `net.graph.diff` P3a:329 |
| `fpline alignment overlay get` | Alignment §11 | read | none | GSL | `net.overlay.get` P3a:330 |
| `fpline alignment classloc check` | Alignment §11 | compute | none | GSL | `net.classloc.check` P3a:331 |
| `fpline alignment xwalk get <scheme:value>` | Alignment §11 (built by §48) | read | none | GSL | `net.xwalk.resolve` P3a:332; `survey xwalk resolve` P6:674 → this |
| `fpline alignment xwalk explain <link>` | Alignment §11 | read | none | GSL | `survey xwalk explain` P6:675 |
| `fpline alignment event prepare` | Alignment §11 | prepare | effect → netedit | GSL | `net.event.prepare` P3a:333 |
| `fpline assay gas-props run` | Assay §12 | compute | none | GSL | `assay.gas.props` P3a:687 |
| `fpline assay gas-quality check` | Assay §12 | compute | none | GSL | `assay.gas.quality` P3a:688 |
| `fpline assay liquid-props run` | Assay §12 | compute | none | GSL | `assay.liquid.props` P3a:689 |
| `fpline assay card get` / `card list --query` | Assay §12 | read | none | GSL | `assay.card.get\|search` P3a:690; `matdb card show` P5:892 → `assay card get` |
| `fpline assay barlow check` | Assay §12 | compute | none | GSL | `assay.barlow.check` P3a:691 |
| `fpline assay card prepare` | Assay §12 | prepare | effect → card | GSL | `assay.card.prepare` P3a:692 |
| `fpline linepack solve run` | Linepack §13 | compute | none | GSL | `hyd.solve` P3a:1182 |
| `fpline linepack contract explain` | Linepack §13 | read | none | GSL | `hyd.contract.explain` P3a:1183 |
| `fpline linepack whatif run` | Linepack §13 | compute | none | GSL (G: BeliefWorld only) | `hyd.whatif` P3a:1184; `linepack simulate` P4:671 → this |
| `fpline linepack inventory get` | Linepack §13 | read | none | GSL | `hyd.linepack.get` P3a:1185 |
| `fpline linepack capacity run` | Linepack §13 | compute | none | GSL | `hyd.capacity.max` P3a:1186 |
| `fpline linepack surge check` | Linepack §13 | compute | none | GSL | `hyd.surge.screen` P3a:1188 |
| `fpline linepack setpoint prepare` / `unit-commit prepare` / `valve prepare` | Linepack §13 | prepare | effect → ctl | G; S, L→408 | `hyd.setpoint.prepare`, `hyd.unit.commit.prepare`, `hyd.valve.prepare` P3a:1189 |
| `fpline prover ticket get` | Prover §14 | read | none | GSL | `meas.ticket.get` P3a:1528 |
| `fpline prover allocation check` | Prover §14 | compute | none | GSL | `meas.alloc.check` P3a:1529 |
| `fpline prover balance-close prepare` | Prover §14 | prepare | effect → close | GSL | `meas.balance.close` P3a:1530 |
| `fpline prover vintage diff` | Prover §14 | read | none | GSL | `meas.vintage.diff` P3a:1531 |
| `fpline prover lauf-posterior run` | Prover §14 | compute | none | GSL | `meas.lauf.posterior` P3a:1532 |
| `fpline prover bias list --rank` | Prover §14 | compute | none | GSL | `meas.bias.rank` P3a:1533 |
| `fpline prover fuel show` | Prover §14 | read | none | GSL | `meas.fuel.ledger` P3a:1534 |
| `fpline prover test prepare` | Prover §14 | prepare | effect → fieldtest | GSL | `meas.test.prepare` P3a:1535 |
| `fpline hub series list` | Hub §15 | read | none | GSL | `hub series` P3b:133 |
| `fpline hub basis show` | Hub §15 | read | none | GSL | `hub basis` P3b:134 |
| `fpline hub spread-value run` | Hub §15 | compute | none | GSL | `hub spread-value` P3b:135 |
| `fpline hub demand run` | Hub §15 | compute | none | GSL | `hub demand` P3b:136 (registering it: `forecast register`) |
| `fpline hub population show` | Hub §15 | read | none | GSL | `hub population` P3b:137 |
| `fpline firm ladder show` | Firm §16 | read | none | GSL | `firm ladder` P3b:482 |
| `fpline firm right show` | Firm §16 | read | none | GSL | P3b:483 |
| `fpline firm segment prepare` | Firm §16 | prepare | effect → seg | GSL | `firm segment` P3b:484 |
| `fpline firm release prepare` | Firm §16 | prepare | effect → caprel | GSL | P3b:485 |
| `fpline firm recall prepare` | Firm §16 | prepare | effect → recall | GSL | `firm recall` P3b:486 |
| `fpline firm rofr check` | Firm §16 | compute | none | GSL | P3b:487 |
| `fpline firm renewal-value run` | Firm §16 | compute | none | GSL | `firm renew value` P3b:488 |
| `fpline firm event list` | Firm §16 | read | none | GSL | `firm events` P3b:489 |
| `fpline gasday nomination prepare` | Gasday §17 | prepare | effect → nom | GSL | `gasday nominate` P3b:800 |
| `fpline gasday schedule prepare` / `schedule show` | Gasday §17 | prepare / read | effect → sched / none | GSL | `gasday schedule` P3b:801 (three classes by mode; split) |
| `fpline gasday allocation prepare` / `allocation show` | Gasday §17 | prepare / read | effect → alloc / none | GSL | `gasday allocate` P3b:802 (split) |
| `fpline gasday imbalance show` | Gasday §17 | read | none | GSL | `gasday imbalance` P3b:803 |
| `fpline gasday ofo prepare` | Gasday §17 | prepare | effect → ofo | GSL | P3b:804 |
| `fpline gasday penalty-pool show` | Gasday §17 | read | none | GSL | `gasday penalties pool` P3b:805 |
| `fpline gasday swap-audit run` | Gasday §17 | compute | none | G, S; L→305 | `gasday audit swap` P3b:806 |
| `fpline batch apportionment prepare` / `apportionment show` | Batch §18 | prepare / read | effect → apr / none | GSL | `batch apportion` P3b:1047 (split) |
| `fpline batch cycle prepare` | Batch §18 | prepare | effect → cyc | GSL | `batch cycle plan` P3b:1048 |
| `fpline batch position show` | Batch §18 (tracker in §13) | read | none | GSL | `batch track` P3b:1049; `hyd.batch.track` P3a:1187 → this |
| `fpline batch qbank show` | Batch §18 | read | none | GSL | `batch qbank` P3b:1050 |
| `fpline batch linefill show` | Batch §18 | read | none | GSL | `batch linefill` P3b:1051 |
| `fpline tariff cos run` | Tariff §19 | compute | none | GSL | `tariff cos` P3b:1618 |
| `fpline tariff band show` | Tariff §19 | read | none | GSL | `tariff band` P3b:1619 |
| `fpline tariff hazard run` | Tariff §19 | compute | none | GSL | `tariff hazard` P3b:1620; generated refusals include FPLINE-REF-221 `VintageUnspecified` (P5 §44.3) |
| `fpline tariff capture show` | Tariff §19 | read | none | GSL | `tariff capture` P3b:1621 |
| `fpline tariff ceiling run` | Tariff §19 | compute | none | GSL | `tariff ceiling` P3b:1622 |
| `fpline tariff ratecase prepare` | Tariff §19 | prepare | effect → ratecase | GSL | P3b:1623 |
| `fpline ratebase screen run` | Tariff §19.8 | compute | none | GSL | `ratebase screen` P3b:1525, 1526; id `ratebase.screen.run` P5 §44.3 |
| `fpline ratebase known-answer run <KA-RB-nn>` | Tariff §19.8 | compute | none | GSL | `ratebase reproduce kahn` P3b:1523 (KA-RB-01, -06); `ratebase reproduce multiplier` P3b:1524 (KA-RB-02) |
| `fpline cushion ratchet check` | Cushion §20 | compute | none | GSL | `cushion ratchet` P3b:1767 |
| `fpline cushion value run` | Cushion §20 | compute | none | GSL | `cushion value` P3b:1767 |
| `fpline cryo margin run` | Cryo §20 | compute | none | GSL | `cryo margin` P3b:1768 |
| `fpline cryo election prepare` | Cryo §20 | prepare | effect → elect | GSL | `cryo elect prepare` P3b:1768 |
| `fpline pigtrap ili register` | Pigtrap §21 | prepare | record → ingest | GSL | `pigtrap ingest-ili` P3c:351 |
| `fpline pigtrap dig\|cp\|hydrotest\|mtr register` | Pigtrap §21 | prepare | record → ingest | GSL | `pigtrap ingest-dig\|-cp\|-hydrotest\|-mtr` P3c:352 |
| `fpline girth alignment run` | Girth §21 | compute | none | GSL | `girth align` P3c:353 |
| `fpline girth unity run` | Girth §21 | compute | none | GSL | `girth unity` P3c:354 |
| `fpline girth threat-matrix show` | Girth §21 | read | none | GSL | `girth threat-matrix` P3c:355 |
| `fpline girth reconfirmation show` | Girth §21 | read | none | GSL | `girth reconfirm-view` P3c:356 |
| `fpline girth profile show` | Girth §21 | read | none | GSL | `girth profile` P3c:357 |
| `fpline girth alternative prepare` | Girth §21 | prepare | effect → interp | GSL | `girth propose-alternative` P3c:358 |
| `fpline girth material-test prepare` | Girth §21 | prepare | effect → mtp | GSL | `prepare_material_test_plan` P3c:359 |
| `fpline hoop check-calc run` | Hoop §22 | compute | none | GSL | `hoop check-calc` P3c:835 |
| `fpline hoop classification run` | Hoop §22 | compute | none | GSL | `hoop classify` P3c:836 |
| `fpline hoop pir run` | Hoop §22 | compute | none | GSL | `hoop pir` P3c:837 |
| `fpline hoop crack-life run` | Hoop §22 | compute | none | GSL | `hoop crack-life` P3c:838 |
| `fpline hoop assessment-plan run` | Hoop §22 | compute | none | GSL | `hoop plan` P3c:839 |
| `fpline hoop risk list --sort` | Hoop §22 | compute | none | GSL | `hoop rank` P3c:840 |
| `fpline hoop dig-order prepare` | Hoop §22 | prepare | effect → dig | GSL | `prepare_dig_order` P3c:841 |
| `fpline hoop pressure-restriction prepare` | Hoop §22 | prepare | effect → prr | GSL | `prepare_pressure_restriction` P3c:841 |
| `fpline hoop reassessment prepare` | Hoop §22 | prepare | effect → reassess | GSL | `prepare_reassessment` P3c:841 |
| `fpline hoop deviation prepare` | Hoop §22 | prepare | effect → dev | GSL | `prepare_deviation` P3c:841 |
| `fpline hoop phmsa-notice prepare` | Hoop §22 | prepare | effect → notice | GSL | `prepare_phmsa_notice_draft` P3c:842 |
| `fpline console view show` | Console §23 | read | none | G, S; L→408 | `console view` P3c:1180 |
| `fpline console crm-calendar show` | Console §23 | read | none | GSL | `console crm-calendar` P3c:1181 |
| `fpline console lds run` | Console §23 | compute | none | G, S (retrospective); L→408 | `console lds-eval` P3c:1182 |
| `fpline console rupture check` | Console §23 | compute | none | GSL (retrospective outside G) | `console rupture-check` P3c:1183 |
| `fpline console line-shutdown prepare` | Console §23 | prepare | effect → shutdown | GSL (G as SimAct) | `prepare_line_shutdown` P3c:1186 |
| `fpline tailboard feasibility check` | Tailboard §23 | compute | none | GSL | `tailboard feasibility` P3c:1184 |
| `fpline tailboard reportability check` (event or condition; per-action clocks) | Tailboard §23 | compute | none | GSL | `tailboard reportability` P3c:1185 |
| `fpline tailboard work-order prepare` | Tailboard §23 | prepare | effect → wo | GSL | `prepare_work_order` P3c:1186 |
| `fpline tailboard schedule prepare` | Tailboard §23 | prepare | effect → crew | GSL | `prepare_schedule` P3c:1186 |
| `fpline tailboard nrc-notice prepare` | Tailboard §23 | prepare | effect → notice | GSL | `prepare_nrc_notice_draft` P3c:1186 |
| `fpline blowdown estimate run` | Blowdown §24 | compute | none | GSL | `blowdown estimate` P3c:1365 |
| `fpline blowdown pulldown run` | Blowdown §24 | compute | none | GSL | `blowdown pulldown-plan` P3c:1366 |
| `fpline blowdown subpart-w run` | Blowdown §24 | compute | none | GSL | `blowdown subpart-w` P3c:1367 |
| `fpline blowdown screen run` | Blowdown §24 | compute | none | GSL | `blowdown screen` P3c:1367 |
| `fpline blowdown plan prepare` | Blowdown §24 | prepare | effect → bdplan | GSL | `prepare_blowdown_plan` P3c:1368 |
| `fpline blowdown ldar-campaign prepare` | Blowdown §24 | prepare | effect → ldar | GSL | `prepare_ldar_campaign` P3c:1368 |
| `fpline books book list` | Ledger §25 | read | none | GSL | `ledger books` P3d:521 |
| `fpline books slot show` | Ledger §25 | read | none | GSL | `ledger slot` P3d:521 |
| `fpline books close status` | Ledger §25 | read | none | GSL | P3d:521; `close status` P5:559 → this |
| `fpline books slot check` | Ledger §25 | compute | none | GSL | `ledger plan` P3d:522 |
| `fpline books slot prepare` | Ledger §25 | prepare | effect → fa.<slot_kind> | GSL | `ledger submit` P3d:523 |
| `fpline books trial-balance show` / `trial-balance explain` | Ledger §25 | read | none | GSL | `ledger tb`, `ledger explain` P3d:524 |
| `fpline books metric run` / `metric-bridge run` | Ledger §25 | compute | none | GSL | `metrics compute`, `metrics bridge` P3d:525 |
| `fpline manifold record run --family` | Manifold §26 | compute | none | GSL | `decide new <family>` P3d:833 |
| `fpline manifold record show` | Manifold §26 | read | none | GSL | `decide evaluate` P3d:834 |
| `fpline manifold voi run` | Manifold §26 | compute | none | GSL | `voi` P3d:834 |
| `fpline manifold flip show` / `wcm show` | Manifold §26 | read | none | GSL | `flips`, `wcm` P3d:834 |
| `fpline packet prepare --kind <ratebase\|decision\|integrity\|…> [--screen <rsc_>]` (lead decision 6) | Manifold §26 | prepare | record → pkt | GSL | `packet` P3d:835; `ratebase packet` P3b:1527; `ratebase packet prepare` P5:1202 → this |
| `fpline manifold null diff` | Manifold §26 | compute | none | GSL | `compare-null` P3d:835 |
| `fpline manifold retro run` | Manifold §26 | compute | none | GSL | `retro` P3d:835 |
| `fpline openseason option run` / `stage run` | Openseason §27 | compute | none | GSL | `capital option new`, `stage` P3d:1134 |
| `fpline openseason regime show` | Openseason §27 | read | none | GSL | `capital regime` P3d:1135 |
| `fpline openseason program run` | Openseason §27 | compute | none | GSL | `capital program solve` P3d:1135 |
| `fpline dealroom case register` | Dealroom §27 | prepare | record → aqc | GSL | `deal case freeze` P3d:1136 |
| `fpline dealroom diligence run` / `value run` | Dealroom §27 | compute | none | GSL | `deal diligence`, `deal value` P3d:1136 |
| `fpline stamp calendar show` | Stamp §28 | read | none | GSL | `stamp register` P3d:1328 (a register of filings due, not the `register` verb) |
| `fpline stamp draft prepare <form>` | Stamp §28 | prepare | record → filing | GSL | `stamp draft` P3d:1328 |
| `fpline stamp draft diff` | Stamp §28 | read | none | GSL | `stamp diff` P3d:1329 |
| `fpline stamp xbrl run` | Stamp §28 | compute | none | GSL | `stamp xbrl` P3d:1329 |
| `fpline stamp act register` | Stamp §28 | admin | admin → filing | S, L (human filer); G records a SimAct | `stamp record-act` P3d:1329 |
| `fpline stamp investor show` | Stamp §28 | read | none | GSL | `stamp investor` P3d:1330 |
| `fpline gym task list` | Hydrotest §32 | read | none | GSL | `gym tasks` P4:380 |
| `fpline gym budget check <task>` | Hydrotest §32 | compute | none | G; S, L→305 | `gym estimate` P4:242, 381 |
| `fpline gym agent register --agent <digest>` | Hydrotest §35 | prepare | record → gym | G; S, L→305 | `gym commit` P4:382 |
| `fpline gym start <task> [--resume <ckpt>]` | Hydrotest §30 | prepare | record → ep | G; S, L→305 | P4:383; `gym resume` P4:386 → `--resume` |
| `fpline gym step <ep_>` | Hydrotest §30 | prepare | record → ep | G; S, L→305 | P4:384 |
| `fpline gym delegation prepare` / `takeover prepare` | Hydrotest §30 | prepare | effect → ctl | G; S, L→305 | `gym delegate`, `takeover` P4:385 |
| `fpline gym checkpoint register` | Hydrotest §30 | prepare | record → ep | G; S, L→305 | `gym checkpoint` P4:386 |
| `fpline gym close <ep_>` | Hydrotest §30 | prepare | record → ep | G; S, L→305 | P4:386 |
| `fpline gym receipt show <ep_>` | Hydrotest §35 | read | none | GSL | `gym receipt` P4:386 |
| `fpline gym verify <bundle>` | Hydrotest §35 | compute | none | GSL | P4:151, 1042, 1106 |
| `fpline survey source list` / `source show <key>` | Survey §46 | read | none | GSL | P6:498 |
| `fpline survey terms show <key>` | Survey §47 | read | none | GSL | P6:499 |
| `fpline survey source check <key> --window` | Survey §47 | compute | none | GSL | `survey harvest plan` P6:500 |
| `fpline survey source harvest <plan>` | Survey §47 | prepare | record → harvest | S, L; G→305 | `survey harvest run` P6:501; `ratebase ingest` P3b:1522 → this |
| `fpline survey raw get <sha256>` | Survey §47 | read | none | GSL | P6:502 |
| `fpline survey raw register <file>` | Survey §47 | prepare | record → ingest | S, L; G→305 | P6:361, 502 |
| `fpline survey provenance show <fact>` | Survey §47 | read | none | GSL | `survey prov trace` P6:503 |
| `fpline survey vintage list` / `vintage diff` / `vintage get --as-of <t>` | Survey §47 | read | none | GSL | P6:504; `survey asof` P6:504 → `vintage get --as-of` |
| `fpline survey recon run` / `recon show` | Survey §48 | compute / read | none | GSL | P6:676; `recon report` → `recon show` |
| `fpline survey coverage show <system>` | Survey §50 | read | none | GSL | `survey coverage` P6:968 |
| `fpline survey hindcast show <set>` | Survey §50 | read | none | GSL | P6:969 |
| `fpline survey resolution get <question>` | Survey §50 | read | none | GSL | `survey resolve` P6:970 (it returns a resolved value; it does not score) |
| `fpline gate list` / `gate show` / `gate run` | Coupon §51–§52 | read / read / compute | none | GSL | P7:281–283 (in progress) |
| `fpline oracle verify` | Coupon §51 | compute | none | GSL | P7:25, 284; P8:132 (in progress) |

The table has 190 rows: 211 verb forms plus the global `--as-of` option. The synonym pairs resolved are:
- `admin token mint` / `auth mint`;
- `refusal explain` / `explain`;
- `filing fact` / `filing get`;
- `hyd.whatif` / `linepack simulate`;
- `hyd.batch.track` / `batch track`;
- `matdb card show` / `assay.card.get`;
- `net.xwalk.resolve` / `survey xwalk resolve`;
- `ratebase forecast register` / `forecast register`;
- `ratebase resolve` / `forecast score`;
- `ratebase ingest` / `survey harvest run`;
- `ratebase packet [prepare]` / `decide packet`;
- `close status` / `ledger close status`;
- `capital refclass` / `refclass show`;
- `gym resume` / `gym start --resume`.

---

## 3. Idempotency key grammar

### 3.1 The one grammar

The grammar is P2 §6.4's, and all keys use it:

```text
fpline1:<world>:<family>:<scope>:<subject>:<tcoord>:g<gen>
  world   sim.<scen_alias>.<seal8> | shp.<dep> | sho.<dep>.<opid> | live.<dep>.<opid>
          (<dep> is the deployment's server-assigned lower-case base-32 slug, fixed at creation, so two
          deployments never print the same key; review round 2, R2-agy1-05, P2 §6.4)
          (both sim segments are per-episode opaque aliases; a plain scenario name would leak the member, P4 §32.9)
  family  a registered effect or record family (§3.3), or fa.<slot_kind> for FA posting slots
  scope   CTR-… | SYS-… | SEG-… | STA-… | BK-… (book) | <source_key> | ep_… | …
  subject PT-… | ANOM-… | MTR-… | <form.page.line> | ENT-….<system|zone|contract-class> | <dataset> | …
  tcoord  GD2027-03-14.TIM | GD2027-03-14.ID2 | NM2027-09 | PM2027-03 | FY2026 | Q2027Q1 | W20270301-20270331 | NT
  gen     g0, g1, …; bumped only by withdrawal or an explicit supersession record
```

Three tcoord forms are added to P2's list: `Q<yyyy>Q<n>` (quarter), `W<yyyymmdd>-<yyyymmdd>` (window) and `NT` (no
time coordinate).

- **One replay word.** The same key and the same body digest returns the original receipt with `already_prepared`
  (exit 0). P5's `already_recorded` (P5:544, 1210, 1246) is retired.
- **One conflict code.** The same key with a different body digest is FPLINE-REF-560 KeyConflict (exit 6). P5's 514
  and P3d's 519 merge into it, and P3d still raises it as an ALARM.
- **Wrong world.** A key naming another world is 305 WorldMismatch.
- **Which verbs take a key.** Every `prepare` and `admin` verb takes one, and so does every verb whose effect column
  in §2.2 is `record`. Read and compute verbs take none (INV-SUB-29, which should be widened to cover record verbs).
- **FA entry identity** stays H(book ‖ principal_scope ‖ idempotency_key) (MP §21.3).

### 3.2 Remaps

| File:line | Draft form | Canonical form |
|---|---|---|
| P2:138 | "FA posting keys (§25) use family `post` with the book in the scope" | family `fa.<slot_kind>` with the book in the scope; `post` is retired |
| P3d:262; P5:1244 | `fpline1:<book>:<slot_kind>:<entity>:<system\|zone\|contract-class>:<period>:g<gen>` | `fpline1:<world>:fa.<slot_kind>:<book>:<entity>.<system\|zone\|contract-class>:PM<yyyy-mm>:g<gen>` |
| P3d:263 | `fpline1:BK-RC1-FERC:close-afudc:ENT-RC1:SYS-A:2027-03:g0` | `fpline1:sim.w7kq2ma.3e81c0d9:fa.close-afudc:BK-RC1-FERC:ENT-RC1.SYS-A:PM2027-03:g0` (gym example; Shadow uses `shp` or `sho.<opid>`) |
| P5:1245 | `fpline1:<verb-id>:<subject-id>:<inputs-digest-16hex>:g<gen>` | `fpline1:<world>:<family of the verb's effect>:<scope>:<subject-id>:<tcoord>:g<gen>`. The inputs digest is dropped: conflicts are detected by the body digest (560), and putting the digest in the key would turn every re-preparation with changed inputs into a new slot, which is the double-post the grammar exists to stop. |
| P5:544, 1210, 1246 | `already_recorded` | `already_prepared` |
| P5:1247 | FPLINE-REF-514 (exit 6) | FPLINE-REF-560 (exit 6) |
| P6:342 | `fpline1:survey.harvest:<source_key>:<window>` | `fpline1:shp:harvest:<source_key>:<dataset\|all>:<tcoord>:g<gen>` (tcoord per §3.1), e.g. `fpline1:shp:harvest:cer.throughput.foothills:all:W20270301-20270331:g0`. An operator file drop uses `sho.<opid>` or `live.<opid>`. |
| P3b:1181 | `fpl1:BK-USD-FERC:extsub:SYS-TX01:fuel:2027-03:g0` | `fpline1:<world>:fa.extsub:BK-USD-FERC:SYS-TX01.fuel:PM2027-03:g0`. `extsub` is not in P3d §25.6's slot list (P3d:357–360); P3d adds it, or P3b uses an existing kind. |

### 3.3 Families

- **P2 §6.4.** `nom`, `conf`, `sched`, `ofo`, `caprel`, `recall`, `wo`, `dig`, `prr`, `notice`, `filing`, `ppa`,
  `fc`. The `fc` filer scope and collision rule follow P5 §44.4: a SYS filer uses its slot only; an unslotted
  filer uses its canonical §28 respondent identity.
- **Added by §2.2.**
  - Effects: `seg`, `alloc`, `apr`, `cyc`, `ratecase`, `elect`, `netedit` (EFFECT-NET-EDIT), `card`
    (EFFECT-ASSAY-CARD), `ctl`, `close`, `fieldtest`, `interp`, `mtp`, `reassess`, `dev`, `shutdown`, `crew`,
    `bdplan`, `ldar`.
  - Records: `score`, `case`, `repair`, `harvest`, `ingest`, `pkt`, `aqc`, `ep`, `gym`.
- **FA slot kinds** (P3d:357–360), written `fa.<slot_kind>`. They are `rev-firm`, `rev-usage`, `cashout`,
  `om-transmission`, `om-ag`, `payroll-accrual`, `close-depr`, `close-afudc`, `close-adit`, `close-advalorem`,
  `close-tracker`, `close-refund`, `close-regamort`, `close-aro`, `capex`, `inservice` and `financing`, with `extsub`
  pending.
- **Retired.** `post`.
- **Registry.** `registries/effects.toml` maps each family to its EFFECT- id. The linter accepts any lower-case
  family, so the registry is what keeps families closed.

---

## 4. Crates

Canonical list: P5 §42.3 (74 rows including `xtask`) plus `fpline-authz`, for 75 in total. P2:14 places
`fpline-authz` in Plumb §6. GATE-CORE-14 needs it as a separate crate, because `fpline-hydro`, `fpline-prover` and
the Shadow generator must not depend on it (P2:383). P5 §42.3 omits it. Add it as layer K with Plumb as owner, and
re-total §42.4 (K 33, total 75).

Cx crates (D-27, P5:649) are exactly eight: `fpline-runtime`, `fpline-ledger`, `fpline-object`, `fpline-projection`,
`fpline-service`, `fpline-lab`, `fpline-tui` and `fpline-cli`. Adding `fpline-authz` leaves the count at 8, because
it is Cx-free.

**Accounting check.** Accounting is `fpline-books`, and `fpline-ledger` is Trench's authority log. No draft uses
`fpline-ledger` for accounting; P3d:7 states the rule explicitly. The CLI noun `ledger` is accounting (S2), so the
name is ambiguous for readers (§10).

| Crate | Layer | Subsystem | Home § | Cx | Draft synonyms to remap (file:line) |
|---|---|---|---|---|---|
| `fpline-core` | S0 | Trench, Plumb | §42 | — | |
| `fpline-formats` | S0 | Trench | §39 | — | |
| `fpline-units` | S0 | Units | §38 | — | |
| `fpline-money` | S0 | Units, Ledger | §38 | — | |
| `fpline-time` | S0 | Time | §9, §38 | — | |
| `fpline-crs` | S0 | Units, Alignment | §38 | — | |
| `fpline-registry` | S0 | Faceplate, Coupon | §44 | — | |
| `fpline-envelope` | S0 | Faceplate | §44.2 | — | `fpline-claim::envelope` P2:184 → `fpline-envelope` |
| `fpline-runtime` | R | Trench | §39 | Cx | |
| `fpline-ledger` | R | Trench (authority log) | §39 | Cx | never accounting |
| `fpline-object` | R | Trench (CAS) | §39 | Cx | |
| `fpline-projection` | R | Trench | §39 | Cx | |
| `fpline-claim` | K | Plumb | §7, §8 | — | |
| `fpline-authz` | K | Plumb | §6 | — | added (P2:14); missing from P5 §42.3 |
| `fpline-automata` | K | Trench, Plumb | §6.4 | — | `fpline-effect` P2:15 |
| `fpline-forecast` | K | Plumb, Hydrotest | §10 | — | `fpline-calib` P2:16 |
| `fpline-cos` | K | Tariff | §19 | — | |
| `fpline-regscreen` | K | Tariff (Ratebase) | §19.8 | — | |
| `fpline-ratebase` | K | Tariff, Manifold | §19.8 | — | |
| `fpline-tariff` | K | Tariff | §19 | — | |
| `fpline-decide` | K | Manifold | §26 | — | |
| `fpline-books` | K | Ledger | §25 | — | `fpline-acct-pack` P3d:3, 55, 127; `fpline-metrics` P3d:6, 388, 391 |
| `fpline-alignment` | K | Alignment | §11 | — | `fpline-lrs` P3a:66; `fpline-net` P3a:121 |
| `fpline-materials` | K | Assay | §12 | — | |
| `fpline-thermo` | K | Assay | §12 | — | |
| `fpline-eos` | K | Assay | §12 | — | |
| `fpline-assay` | K | Assay | §12 | — | |
| `fpline-evidence` | K | Plumb (fs-evidence adapter) | §7 | — | |
| `fpline-numerics` | K | Linepack | §43 | — | `fpline-fidelity` P3a:806, 807, 1071, 1088 |
| `fpline-prover` | K | Prover | §14 | — | `fpline-meter` P3a:1311 |
| `fpline-hub` | E | Hub | §15 | — | |
| `fpline-hydro` | E | Linepack (gas) | §13 | — | `fpline-parcel` P3a:803, 804, 1012; `fpline-station` P3a:809; `fpline-linepack` P2:383 |
| `fpline-liquids` | E | Linepack (liquids) | §13 | — | |
| `fpline-surrogate` | E | Linepack | §13 | — | |
| `fpline-gasday` | K | Gasday | §17 | — | |
| `fpline-batch` | K | Batch | §18 | — | |
| `fpline-firm` | K | Firm | §16 | — | |
| `fpline-cushion` | E | Cushion | §20 | — | |
| `fpline-cryo` | K | Cryo | §20 | — | |
| `fpline-blowdown` | K | Blowdown | §24 | — | |
| `fpline-openseason` | K | Openseason | §27 | — | `fpline-capital` P3d:877, 1101–1104 |
| `fpline-dealroom` | K | Dealroom | §27 | — | |
| `fpline-pigtrap` | K | Pigtrap | §21 | — | |
| `fpline-girth` | K | Girth | §21 | — | |
| `fpline-integrity` | K | Hoop | §22 | — | |
| `fpline-hoop` | E | Hoop | §22 | — | |
| `fpline-console` | E | Console | §23 | — | |
| `fpline-tailboard` | K | Tailboard | §23 | — | |
| `fpline-stamp` | K | Stamp | §28 | — | |
| `fpline-harvest` | V | Survey | §47 | — | `fpline-survey-core` P6:29; `fpline-survey-harvest` P6:342, 352 |
| `fpline-filing` | V | Survey, Stamp | §46, §28 | — | `fpline-survey-calib` P6:33 (proposed; see §10) |
| `fpline-xbrl` | V | Survey | §47 | — | |
| `fpline-crosswalk` | V | Survey | §48 | — | `fpline-survey-xwalk` P6:31 |
| `fpline-synth` | E | Survey | §49 | — | `fpline-survey-synth` P6:32 |
| `fpline-fa-bridge` | V | Ledger | §25 | — | `fpline-acct-outbox` P3d:4, 469, 471; `fpline-acct-shadow` P3d:4, 266 |
| `fpline-simworker` | V | Assay, Girth | §41 | — | |
| `fpline-retrieve` | V | Faceplate | §44 | — | |
| `fpline-gym-contract` | K | Hydrotest | §29 | — | |
| `fpline-gym-world` | E | Hydrotest | §30 | — | |
| `fpline-gym-shadow` | E | Hydrotest | §31 | — | |
| `fpline-gym-scored` | K | Hydrotest | §35 | — | the binary `fpline-scored` is built by `fpline-service` (P5:931) |
| `fpline-gym-battery` | E | Hydrotest | §34 | — | |
| `fpline-gym-reallane` | K | Hydrotest | §36 | — | |
| `fpline-gym-verify` | T | Hydrotest | §35 | — | `fpline-verify` P2:185, 419 |
| `fpline-service` | H | Trench, Faceplate | §39, §44 | Cx | binaries `fplined`, `fpline-scored` |
| `fpline-verbs` | U | Faceplate | §44.3 | — | |
| `fpline-cli` | U | Faceplate | §44 | Cx | binary `fpline` |
| `fpline-tui` | U | Faceplate | §44.5 | Cx | binary `fpline-tui` |
| `fpline-lab` | T | Coupon | §51 | Cx | |
| `fpline-coupon` | T | Coupon | §51 | — | |
| `fpline-matdb-pack` | T | Assay | §12 | — | |
| `xtask` | T | Coupon | §42 | — | |
| `fpline-mcp` | satellite | Faceplate | §44.5 | — | binary `fpline-mcp` |
| `fpline-fa-conformance` | satellite | Ledger | §25 | — | |
| `fpline-simbridge` | satellite | Linepack | §41 | — | |

Names that look like crates but are not:
- `fpline-v1` (P3a:587, 598; P5) is a matdb data directory and pack-id suffix.
- `fpline-scored` is a binary.
- `fpline-gym` (P5:1071) is a glob prefix for `fpline-gym-*`.

The binaries are those of D-32: `fpline`, `fplined`, `fpline-mcp`, `fpline-tui` and `fpline-scored`. P6:40 says
"D-32's four"; change it to "five".

Synonym remaps per file: P2 5, P3a 6, P3d 5, P6 5 (21 in total).

---

## 5. Hard-false flags

These are the canonical spellings: the D-02 list, PLAN_SPINE:265–274.

| # | Flag | Aliases to retire (file:line) |
|---|---|---|
| 1 | `execution_authorized` | |
| 2 | `integrity_signoff` | |
| 3 | `maop_of_record_claim` | |
| 4 | `regulatory_compliance_claim` | |
| 5 | `custody_transfer_certified` | |
| 6 | `filing_claim` | |
| 7 | `return_to_service` | `return_to_service_authorized` (B6; P3c:307; ASSEMBLY_NOTES C118) |
| 8 | `hca_designation` | `hca_designation_of_record` (B6; P3c:308) |
| 9 | `no_leak_claim` | `leak_absence_claim` (B6; P3c:308) |
| 10 | `tariff_effectiveness_claim` | adopted by lead decision 1 (ASSEMBLY_NOTES); MOR P06 C4; OPEN-CORE-4 closed |

P3c:307–308 may keep the B6 names only as a provenance note ("B6 called these …"). `flags.toml`, `HardFalse` and the
schema carry only the canonical spellings.

**Recommendation (adopted by the lead): add `tariff_effectiveness_claim` as the tenth flag.**

P2 argues against it (P2:194–195): a tariff's legal status is a FERC LegalFact that the system reports and never
authors. I recommend the flag anyway, for three reasons:
- **Parity with an existing flag.** The same is true of `hca_designation`, which is an operator's act the system
  reports and never makes, and it has a flag. The flag rule is that a status the system can only report gets a
  hard-false field, so that a rendered output cannot read as the system's own determination.
- **Real exposure.** Ratebase and Tariff outputs leave the system: §19.8 challenge packets, rate-case alternatives
  `red_`, and `tariff band show`. These are the outputs most likely to be quoted as "the rate is effective" or "the
  rate is just and reasonable".
- **Low cost.** 222 LegalStatusInsufficient guards inputs. The flag guards outputs, and costs one field.

Changes this requires:
- D-02 in PLAN_SPINE (a binding decision, so it is the lead's call);
- "nine" → "ten" at P2:185, P2:305, P2:419 (INV-CORE-06), P5:1205 and P5:1277 (INV-SUB-27);
- the INV-SAFE-01 list at P3c:304–306;
- OPEN-CORE-4 closed.

P6:681's "nine flags" are interconnect-edge attributes, not D-02 flags; reword it to avoid the clash.

---

## 6. Evidence classes, knowledge states and basis tags

**Evidence classes** (P2 §7.2, P2:450–458). The order is P2's, and the placement is OPEN-CORE-12.

| Class | Notes |
|---|---|
| `Measured` | |
| `Reported{ff_}` | New in P2: issuer-reported under a legal duty, below Measured, above Derived |
| `Derived` | |
| `ModelledCalibrated` | |
| `ModelledUncalibrated` | |
| `Elicited` | |
| `Transferred{aoa}` | |
| `Assumed` | |
| `Assertion` | |

Attestation is not an evidence class (NL-3).

- **Remap 1.** P3a §11.14 (P3a:360–368) labels filer, issuer and state sources "Measured (issuer)", "Measured
  (filer)" and "Measured (state)". These are `Reported{ff_}`, with the filing fact as the parameter. NPMS county
  mileage at P3a:362 is also `Reported{ff_}`. "Measured marginals → Transferred joint" (P3a:366) becomes "Reported
  marginals → Transferred joint".
- **Remap 2.** The drafts should not use `ModelledCalibrated` without the dataset (`calib_`) it was validated on.

**Knowledge states** (P2 §7.3, P2:475–483), always in snake_case:
- `known`, `estimated`, `unknown`, `conflicted`, `stale`;
- `not_observable{reason}`, `redacted{lane}`;
- `indeterminate`, `not_applicable`.

`not_observable` takes these reasons:
- `not_collected`: the form never asks.
- `not_reported`: asked and left blank. Added from P6:309.
- `sub_daily`, `offline`, `below_detection`.
- `not_yet_available`: P2:914 uses it; add it to P2:480's list.

Remaps:
- P6's `not_asked` (P6:159, 309, 725, 911, 976) → `not_observable{not_collected}`. FPLINE-REF-250's meaning becomes
  "a `not_observable{not_collected\|not_reported}` cell rendered as zero".
- D-33's `NotObservable` → `not_observable`. The CamelCase `NotObservable` remains only as the name of refusal 202.
- Capitalised `Indeterminate` stays legitimate for other enums: the effect automaton state (exit 9, 505),
  three-valued alarm values, VoiStatus and the ARO settlement state. A knowledge state is always the lower-case
  `indeterminate`.

**SimAct.** The canonical form is `SimAct{world_id, role, effect_digest, actor, approver_member}`. The drafts
disagree:
- P2:187 has `{world_id, role, effect_digest, approver_member}`;
- P3c:308 has `{world_id, role, effect_digest}`;
- P4:550 has `{world, role, effect_digest, actor}`.

Use the union, and spell the field `world_id`.

**Basis tag** (P2:296–299, 651): `RegulatoryBasis{rule, edition}` | `BestEstimate` | `NotApplicable`. G-BASIS and 412
guard it. The related certification state `basis_state`: `ShadowUncertified` | `Certified` (P3d) is a different
field, and stays separate.

---

## 7. Invariant IDs

All areas are in S5: CORE, NET, FLU, HYD, MEAS, MKT, CAP, SCHED, LIQ, TRF, RB, STOR, SAFE, OT, EMIS, FA, DEC, CAPX,
FILE, GYM, SUB and DATA. None is undeclared. Every area is defined in exactly one file.

| Area | Range | Count | Defined in | Issues |
|---|---|---:|---|---|
| CORE | 01–26 | 26 | P2:414–1066 | |
| NET | 01–09 | 9 | P3a:293–301 | |
| FLU | 01–07 | 7 | P3a:655–661 | |
| HYD | 01–12 | 12 | P3a:1132–1143 | |
| MEAS | 01–08 | 8 | P3a:1491–1498 | |
| MKT | 01–06 | 6 | P3b:116–121 | |
| CAP | 01–08 | 8 | P3b:443–450 | |
| SCHED | 01–08 | 8 | P3b:760–767 | |
| LIQ | 01–06 | 6 | P3b:1023–1028 | |
| TRF | 01–07 | 7 | P3b:1577–1578 (prose, bare numbers) | Write them as a table or bold-led bullets with full IDs. P3d:685, P4:123 and P4:735 cite "B3 INV-TRF-1/2/3"; cite INV-TRF-01/02/03 with B3 as provenance. |
| RB | 01–09 | 9 | P3b:1432–1440 | P6:955 cites `INV-RB-3` → INV-RB-03 |
| STOR | 01–08 | 8 | P3b:1751–1758 | |
| SAFE | 01–17 | 17 | P3c:304–1153 | INV-SAFE-04 is defined twice (P3c:984 in full; P3c:1147 "as §23.4"). Keep 984; make 1147 a citation. |
| EMIS | 01–08 | 8 | P3c:1343–1350 | |
| OT | 01–04 | 4 | P5:1338–1345 | INV-OT-03 (no control-system credentials) is cited for "text is data" at P4:705 and P3c:351; both mean INV-SUB-30 (IW-01 F9) |
| FA | 01–10 | 10 | P3d:487–496 | |
| DEC | 01–08 | 8 | P3d:808–815 | |
| CAPX | 01–07 | 7 | P3d:1112–1118 | |
| FILE | 01–07 | 7 | P3d:1311–1317 | |
| GYM | 01–20 | 20 | P4:1330–1349 (§37.6 table, bare "01"…"20") | Inline bold definitions repeat 01, 02, 05, 06, 08 and 09 (P4:94, 659, 666, 568, 85, 661). Make the §37.6 table's first cells full IDs and turn the inline repeats into citations. |
| SUB | 01–33 | 33 | P5:217–1388 | |
| DATA | 01–16 | 16 | P6:303–984 | |

Total: 244 invariants (223 found by the linter, plus TRF 7 and GYM 14 written with bare numbers). There are no gaps
in any range once TRF and GYM are written in full.

---

## 8. Runtime object prefixes

S3 and P0 §0.3 (P0:100–105) bind `clm_`, `lf_`, `fc_`, `hyp_`, `dec_`, `anc_`, `eff_`, `tok_`, `rcpt_`, `ep_`,
`cmp_`, `sc_`, `ff_` and `pkt_`. The drafts introduce about 100 more, listed below by owning section.

**Collisions (one prefix for two different objects):**

| Prefix | Objects (file:line) | Resolution |
|---|---|---|
| `inv_` | InvestigationCase (P2:1041) vs InventoryAccount (P3b:1676) | P2 keeps `inv_`; P3b's storage inventory account → `sti_` |
| `pkt_` | ChallengePacket (P0:105, P3b:1414) vs ProverCertificate (P3a:1321) | P0 keeps `pkt_`; ProverCertificate → `prc_` |
| `cos_` | CosShadow (P3b:1142) vs CostOfService (P3b:1410) | One object: `CostOfService` (`cos_`), with CosShadow as its D-39 role, not a second type |
| `rsc_` / `scr_` | RegScreen `rsc_` (P3b:1412) vs `scr_…` in P5:1202's example | `scr_` → `rsc_` |
| `rcpt_` | Receipt (P0:103, P2:122) vs HarvestRun (P6:30, 343) | Compatible: a HarvestRun is a receipt. Keep `rcpt_` with `kind = harvest`; no new prefix. |

**Near-collisions (keep, but the linter or reviewers should know):**
- `shp_` ShipperAgent (P3b:36) vs world token `shp` in keys.
- `aqc_` AcquisitionCase vs `acq_` AcquisitionBid (P3d:667, 1074): one transposition apart. Suggest `acb_` for the
  bid.
- `ka_` KnownAnswer (P3b:1413) vs the plan prefix `KA-`. These are allowed: runtime prefixes are lower-case with
  `_`, and plan prefixes are upper-case with `-`.
- `sc_` scenario draw (P0:104) must NOT appear inside world ids. The sim world segments are per-episode opaque aliases (e.g. `sim.w7kq2ma.3e81c0d9`, P2 §6.4); the alias→`sc_`/seal map lives only in the sealed scorer.
- `cert_` (P5:1174) is a solver certificate; ProverCertificate becomes `prc_`, so the two are distinct.

**The full prefix list, by owner:**
- **Plumb.** `clm_`, `lf_`, `ff_`, `fc_`, `hyp_`, `dec_`, `anc_`, `eff_`, `tok_`, `rcpt_`, `inv_`, `calib_`.
- **Hydrotest.** `ep_`, `cmp_`, `sc_`.
- **Hub.** `hub_`, `prs_`, `bas_`, `mkd_`, `dmd_`, `sup_`, `shp_`.
- **Firm.** `cr_`, `sa_`, `crd_`, `rel_`, `pev_`, `xop_`, `oss_`, `fid_`, `abn_`, `rcd_`, `red_`, `opn_`, `pa_`,
  `ded_`, `mvc_`.
- **Gasday.** `nom_`, `cnf_`, `sch_`, `alc_`, `ms_`, `imb_`, `oba_`, `ofo_`, `pen_`, `pcp_`.
- **Batch.** `lnm_`, `hst_`, `apr_`, `btch_`, `cyc_`, `lfl_`, `ifc_`, `tmx_`, `qbe_`, `tnk_`.
- **Tariff.** `rcm_`, `nra_`, `trk_`, `cos_`, `rhz_`, `cat_`, `oic_`, `rfd_`, `bcv_`, `rbs_`, `rsc_`, `ka_`, `pkt_`, `rcl_`
  (RecoveryLink, §19.7.3, review round 1).
- **Workflows (§5.3, review round 1).** `wfr_` (workflow run).
- **Cushion and Cryo.** `stf_`, `sti_` (was `inv_`), `pal_`, `mba_`, `ppc_`, `pbl_`.
- **Prover.** `prc_` (was `pkt_`).
- **Ledger.** `bk_`, `slt_`, `obx_`, `wkp_`, `pol_`, `rga_`, `aro_`, `met_`, `clr_`.
- **Manifold.** `wcm_`, `lgl_`, `igp_`, `stp_`.
- **Openseason and Dealroom.** `rgc_`, `cpg_`, `aqc_`, `acq_`, `dgp_`, `syn_`, `val_`.
- **Stamp.** `fsp_`, `drf_`, `edc_`, `dsa_`.
- **Numerics.** `cert_`.

`ifc_` and `tmx_` name one row ("Interface / Transmix", P3b:906). Either split it into two objects or keep one
prefix.

---

## 9. Other duplicate plan IDs (GATE-, KILL-)

The linter rule: a definition is a table row's first cell or a bold span that starts with the ID. A row whose text
says "Owned by" or "belongs to" is a pointer, not a definition.

| ID | Sites | Keep | Make a citation |
|---|---|---|---|
| GATE-CLOSE-01 | P3d:566, P5:567 | P3d:566 (§25, B4 T-7) | P5:567 |
| GATE-HOOP-GEN-01 | P3c:444, P6:826 | P3c:444 | P6:826 already says "Owned by §22" (now exempt) |
| GATE-LRS-META | P3a:380, P3a:1239 | P3a:380 | P3a:1239 (summary table) |
| GATE-NET-RECON-01 | P3a:382, P6:687 | P3a:382 | P6:687 says "Owned by §11.15" (now exempt) |
| GATE-NET-XWALK-01 | P3a:381, P6:686 | P3a:381 | P6:686 (exempt) |
| GATE-OSN-REGIME | P3d:1005, P3d:1158 | P3d:1005 | P3d:1158 (summary table) |
| GATE-PHYS-THRU | P3a:1118, P3a:1233 | P3a:1118 | P3a:1233 |
| KILL-HOOP-1 | P3c:777, P3c:894 | P3c:777 | P3c:894 |
| KILL-OSN-MULT | P3d:1024, P3b:1612 | P3d:1024 | P3b:1612 says "belongs to §27" (now exempt) |
| KILL-SURR-AUTH | P3a:1101, P3a:1238 | P3a:1101 | P3a:1238 |

The pattern behind most of these is a section-end summary table restating its own section's gates. When §52 (the
gate register) is assembled, it should either be the only definition site for every GATE-, KILL- and KA- id, with
the sections citing it, or cite them by section. If it restates rows, the linter flags them all.

---

## 10. Decisions left to the lead

1. **The tenth flag** (`tariff_effectiveness_claim`). I recommend yes (§5). It amends binding D-02 and changes six
   "nine" sites.
2. **The home of `fpline-survey-calib`** (P6:33, for CalibrationTarget, HindcastSet and ResolutionSource). I map it
   to `fpline-filing`. The alternative is to put ResolutionSource in `fpline-gym-reallane` and the rest in
   `fpline-synth`. Both keep the crate count at 75.
3. **The noun `ledger` versus the crate `fpline-ledger`.** S2 makes Ledger the accounting subsystem, so the CLI noun
   `ledger` is accounting, while D-27 gives the crate `fpline-ledger` to Trench. That is legal but confusing. The
   options are to rename the crate `fpline-authlog` (it is one of the 8 Cx crates, so this touches D-27) or to keep
   both and say so in §0.3.
4. **The exit code for 6xx.** P5 §44.2 assigns none. I propose 7, as for 3xx and 4xx refusals of conduct.
5. **A code for gym-only verbs used outside Gym.** I used 305 WorldMismatch. A dedicated `ModeNotServed` (for
   example 323) would read better in envelopes.
6. **The packet verb.** [SUPERSEDED by lead decision 6: `fpline packet prepare --kind …`.] I made `manifold packet prepare --screen <rsc_>` canonical, so that one verb produces every
   `pkt_` challenge packet. If Ratebase should keep its own verb, the canonical form is `ratebase packet prepare`
   and Manifold's packets take `--from <dec_>`.
7. **The `record` effect class.** Registration, ingest, episode and draft verbs write internal append-only records.
   §2 classes them `prepare` with effect `record` (keyed, no token). P5 §44.3 may prefer a fifth class, `record`.
   INV-SUB-29 should cover them either way.
8. **The L-MEANING pairs** in §1.6 are kept as specialisations. Confirm, or merge them.

---

## 11. Linter summary

`planning/tools/plan_lint.py` is python3, stdlib only. It prints one NDJSON finding per line and then a summary
line. It exits 1 on any error, 2 on an input error, and 0 otherwise.

Run:

```text
python3 planning/tools/plan_lint.py --quiet planning/draft/P0_*.md planning/draft/P2_*.md planning/draft/P3*.md \
    planning/draft/P4_*.md planning/draft/P5_*.md planning/draft/P6_*.md
```

The default registry is this file, and the default spine is `planning/PLAN_SPINE.md`, which supplies the S4 outline
for "planned but absent" sections.

<!-- lint-summary -->

**Result on the nine drafts** (2026-11-27, registry = this file, 267 canonical codes): exit 1, with **141 errors**
and **47 warnings**. The warnings comprise 35 section references, 9 per-file number summaries, 2 banned words and 1
FPIPE.

| Check | Severity | Count | What it is |
|---|---|---:|---|
| REF-REMAP | error | 113 | Occurrences, as mentions and definitions, of the 58 (file, code) pairs in §1.5: P3a 47, P3b 11, P3d 42, P5 8, P6 5 |
| REF-UNKNOWN | error | 0 | Every cited code is in §1.3 |
| REF-TOMBSTONED | error | 0 | (All tombstoned numbers are still cited under their old file-local meaning, so they show as REF-REMAP) |
| REF-DUP-DEF | error | 7 | P3d's 701, 703, 704, 706 and 709 restate P3b (§1.6); P3c redefines 404 and 407 |
| ID-DUP-DEF | error | 7 | §9's ten GATE-/KILL- pairs minus the four "Owned by" / "belongs to" pointers, plus INV-SAFE-04 |
| KEY-GRAMMAR | error | 10 | P2:138 family `post`; P3b:1181 `fpl1:`; P3d:262, 263; P5:544, 1210, 1246 `already_recorded`; P5:1244, 1245; P6:342 |
| ADMIN-MINT | error | 2 | P2:93, P2:398 |
| FPIPE | error 1, warning 1 | 2 | P3b:1581 `FPIPE-REF-6xx` (error); P0:219 a session path (warning) |
| XREF-BROKEN | error | 1 | P3b:707 cites §20.3.4, which does not exist (§20.3 has no subsections) |
| XREF-NOT-IN-SET | warning | 35 | §1–§5 and §51–§57, which are planned but not in the file set (P1, P7, P8). About 10 are NGA §4 or §5, or source-document sections, that the heuristic cannot tell apart. |
| WORD-BANNED | warning | 2 | "Robustness" as a metric name (P3d:1066, P4:728) |
| NUM-UNLABELLED | warning | 9 findings (2,412 sentences) | Heuristic, one summary per file: P0 36, P2 222, P3a 330, P3b 296, P3c 324, P3d 317, P4 284, P5 337, P6 266 |

With `--remap-applied P3a,P3b,P3d,P5,P6` on the *unedited* drafts, the 113 REF-REMAP findings turn into 39
REF-TOMBSTONED and 45 REF-DUP-DEF findings. This is expected: the flag is for after the renumbering.

The linter does not catch the following:
- Bare codes in prose that is not a "Refusals …:" or "Codes:" list. For example, "are 707 and 708" at P3d:1129, and
  "250 to 254" at P3b:1532, where only 250 is caught.
- Invariant tables whose first cells are bare numbers (INV-GYM, INV-TRF).
- Verb spellings. §2 is not yet machine-checked. A `<!-- registry:verbs -->` table plus an L-VOCAB check is the
  natural next step.

## Review round 2 additions (2026-11-28)

This file is provenance only (§0.8). Round 2 added the rows below to the Parts, which are canonical. They are listed
here so that a reader of the old registers knows where to look. Where an older row above disagrees, the Part
governs.

- **Runtime prefixes** (P0 §0.3): `bil_` Bill and `tup_` TrackerTrueUp (P3b §19), `wfr_` and `rcl_` (round 1).
- **Verbs** (P5 §44.3):
  - `tariff bill prepare`;
  - `tariff true-up prepare`;
  - `workflow list [--open]`;
  - `workflow status <wfr_>`;
  - `gym debrief show <ep_>`, which replaces `gym debrief <ep_>`;
  - the memo kind `service_request` (358.7(b)) under the existing `memo register` row.
- **Effect families** (P2 §6.10, P3b §19):
  - `bill` and `trueup`;
  - six wall-crossing families: service-request answer, `PublicRelease` (`pub_`), disclosure notice, consented
    disclosure, recorded exchange and `EmergencyExchange`.
- **Key grammar** (P2 §6.4): the world segment is `sim.<scen_alias>.<seal8> | shp.<dep> | sho.<dep>.<opid> |
  live.<dep>.<opid>`. Remap examples above that print `shp:` or `sho.<opid>` read with the deployment slug added.
- **Refusal codes:** 381 is tombstoned into 301.
- **Obligations** (P3c §23.9): OB-NRC-48H, OB-INCIDENT-RPT, OB-INCIDENT-SUPP, OB-SRC-5WD and OB-SRC-MAOP-5CD.
- **Known answers** (P3b): KA-TRF-01 and KA-TRF-02.
- **Stack lock:** FD-CORE-00 (P5): crates.io `blake3`, built portable, and `libm` only if ADR-SUB at BD-012 picks
  it (L2-01).
- **Beads:** BD-233 and BD-234 (P8).

## Review round 3 additions (2026-11-28)

Provenance only (§0.8); the Parts govern.
- **Prefixes:** `rdt_` (reader-trial record, P7 §54.1) and `KEY-` (named operation-key families, P5 §44.4).
- **Beads:** BD-235, the month-12 program verdict producer (P8). The next free bead is BD-236.
- **Verbs and effects:**
  - the digest-bound `auth mint`;
  - `effect review register`;
  - the distinct repair request key;
  - `gym step` in the `gym` family;
  - due workflow triggers and continuations;
  - `tariff bill prepare --agreement`;
  - the five dated decision chains bound to emitting actions (P1 §5.3, P5 §44.3).
- **Refusals:** P6's 340 and 344 semantics and scope fields. 208 is based on the latest supported availability
  across the decision cut (P2 §7.6).
- **Gate records** (P7 §51.10): test-subject lineage, configuration, cohort and release scope, and
  invalidation/successor links.
- **OPENs** (P7 §54): OPEN-DATA-1 is tombstoned and OPEN-006 is updated.

## Review round 4 additions (2026-11-28)

This file is provenance only (§0.8); the Parts govern.
- **Refusals** (P2 §7.6): 344 is now `GrantConditionsExceeded`. 309 covers the applicable surfaces. 381 stays
  tombstoned, with 301 as its replacement.
- **Effects and objects:**
  - the three filing families, and their withdrawal;
  - the ratecase and PPA subject updates;
  - the per-principal Gym turn and `awaiting_step_commit`;
  - review scopes and eligible reconcile generations (P2 §6.4, P3d §28, P4 §30, P5 §44).
- **Beads:** BD-236 and BD-237 (P8). The next free bead is BD-238.

## Review round 5 additions (2026-11-28): the external deep review

Provenance only (§0.8); the Parts govern, and `planning/PLAN_SPINE_D_R5_EXT.md` (AM-36..AM-51) amends the binding
clauses it names. Full allocation record: `planning/review/R5-sync-report.md`.
- **Refusals (P2 §7.6):**
  - 704 is renamed `NegotiatedFormulaUnauthorized`. It now fires on a missing, inadmissible or unresolved
    authorizing LegalProposition (C-01, AM-50).
  - New: 125 `ParameterFamilyMismatch` (§12.10), 159 `MakeupCreditOverdrawn` (§16.3.8), 542 `WriterDegraded` (§39.3)
    and 543 `AccessAuditUnavailable` (§45.3). 542 and 543 map to exit 4.
  - Meanings refined from their owning sections: 103, 121, 122, 133, 186, 204, 220, 223, 230, 250, 281, 288, 490,
    501, 617, 618, 729 and 745.
  - Optional proposals not allocated: 522, 523, 292–294, 625, and the rename of 745. The existing named guards
    carry those behaviors.
- **Records and keys (P0 §0.3):**
  - prefixes `dsc_`, `amb_`, `dve_`, `mkc_`, `lpr_`, `sab_`, `dfc_`, `ivq_`, `obo_`, `wcx_`, `avt_`, `erb_` and `vpk_`;
  - ids `CLOSEPOL-`, `EQSET-` and `LAW-`;
  - receipt kinds `calibration_transport` and `pack_run`;
  - key families `pack` and `erb`.
- **ClaimState (P2 §7.3):** freshness, knowledge state, conflict and settlement finality are separate axes, and an
  observability reason `withheld` is added (E-04).
- **Verbs (P5 §44.3):** existing words only, with no new verb word and no ADR:
  - `sufficiency run/show`;
  - `prover design run`;
  - `survey pack register/show/verify`;
  - the replay-bundle and restore calls.
- **Aliases:** KA-SUB-14 → KA-CAP-03, KA-SUB-15 → KA-MEAS-06, KA-SUB-16 → KA-HYD-07, KA-CORE-05 → GATE-CORE-19.
- **Beads (P8):** BD-238..BD-263. These include the program lane and the post-M6 frontier lane (§55.12), and
  GATE-RB-05's independent Ratebase receipt at BD-240. The next free bead is BD-264.

## Review round 6 additions (2026-11-29): defects found during bead conversion

Provenance only (§0.8); the Parts govern. The rulings are L6-01 to L6-07 (`planning/review/R6_LEAD_DECISIONS.md`).
The register is `planning/review/R6-from-beads.md`, and the full allocation record is
`planning/review/R6-sync-report.md`.
- **Refusals (P2 §7.6):**
  - 625 `AdvisoryTrialProtocolUnregistered` (§36.8), exit 7;
  - 711 `DecidableUndueDiscrimination` (§19.9), the pre-valuation decidable-illegality refusal (BDF-169).
  - The other round-6 behaviours reuse existing codes (L6-05). An invalid cited test log uses the validator exit,
    with `log_invalid:<V-id>` (BDF-035).
- **L-MEANING (§1.6, §10).** The six pending dispositions are ratified as distinct meanings (P0 §0.8, L6-01 and
  L6-05):

  | General refusal | Specialisations that keep their own meanings |
  |---|---|
  | 230 | 209 |
  | 203 | 407, 123, 132 |
  | 206 | 241, 404 |
  | 207 | 248 |
  | 601 | 630, 650 |
  | Mid-episode change | 138 (solver-side), 605 (episode-engine-side) |

  §10's "confirm or merge" entries for these pairs are closed.
- **Formats.** FMT-TESTLOG-1 (`fpline.testlog/1`) joins the §39 FMT table, with N and N−1 readers (BDF-005).
- **Statistics.** No statistics rule changed (L6-02). The open review questions, OPEN-GYM-STAT-5 and
  OPEN-GYM-STAT-6 among them, sit under GATE-GYM-STATREV-01 with record-only defaults.
