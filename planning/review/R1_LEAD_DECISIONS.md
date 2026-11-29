# Round 1: lead decisions on cross-Part items

These decisions bind every integrator. They override an integrator's own agree/disagree call for the items named
here, so that the canonical copy and its pointers land consistently across Parts. Record each item in your
dispositions as `agree (lead)`, `somewhat (lead)`, `disagree (lead)` or `deferred (lead)`.

## Cut/merge and owner fit (cc2)

| Item | Decision | How |
|---|---|---|
| R1-cc2-01 WorkflowCards | **Accept** | Use the ids exactly as the item gives them (WF-01..09). `workflow` becomes a declared utility noun in §44.3; its verbs come from the closed list (`list`, `show`, `run`). `workflow run` behaves like `question run`: it runs read and compute steps, stops at the first `prepare` step, returns that step as a `next_action`, and never runs `admin`. P1 holds the canonical definition; P5, P7 and P0 add their rows. |
| R1-cc2-02 Binding sources and ADR-LEAD-01..07 | **Accept** | As written |
| R1-cc2-03 D-21 release rule and budget stated once | **Accept** | Keep the canonical copy the item names. The others become pointers. The statistics track amends the canonical copy later, so do not edit its substance now. |
| R1-cc2-04 RecoveryLink | **Accept** | As written |
| R1-cc2-05 Company agenda | **Accept, renamed** | `agenda` is not in the closed verb list. The verb is `fpline company agenda show` (`company.agenda.show`, read). |
| R1-cc2-06, -08, -09, -12, -15, -17 | **Accept** | The canonical copy is the one each item names |
| R1-cc2-07, -10, -11, -13, -16 | **Accept** | Use the proposed ids, such as BET-13, GATE-WORK-01, GATE-CEO-PLAY-01 and SCN-DECLINE-01; the lead checks them for collisions afterwards |
| R1-cc2-14 Move provenance registers out of the plan | **Reject** | The owner asked for a self-contained plan built with the named skills, and these registers record that work. Keep Appendices B, G and I in the plan. |
| R1-cc2-18 Appendix E as an index | **Defer to round 2** | The statistics amendments cite Appendix E.12 and E.13 definitions. Appendix E is not restructured while they are open. |

## The licence rider (cc1-02, cod1-01)

The lead read `frankensim/LICENSE` lines 12–62. `cmp` confirms the file is byte-identical in asupersync,
frankensqlite, franken_accounting and franken_mining. Restricted Parties are OpenAI, Anthropic, their affiliates and
anyone acting for them. The owner, Jeffrey Emanuel, is the licensor. The plan does not interpret the rider
(NONGOAL-012).

| Item | Decision | How |
|---|---|---|
| R1-cc1-02 Rider OPEN understates its scope | **Accept** | Make these changes in RISK-01, OPEN-001, §55.1, BD-001 and Appendix A.6, as written: (b) gets a decision date before BD-001; the Blocks column widens; BD-001 records the implementing-agent roster; cite the whole block L12–62, including L46–49. |
| R1-cc1-02's procedural wording | **Keep it** | The decision stays the owner's. Text may say that the owner decides and what the decision blocks. It must not say what the rider permits. |
| R1-cod1-01 Frankensim lifts | **Somewhat** | The rider is the same in asupersync and fsqlite, so moving M0 away from frankensim lifts does not remove the exposure. **Do not** replace the lift rows or the hash and det plans. **Apply** only the closure-inspection part: verify the M0–M2 wedge and RegCo profiles from a checkout that holds only declared inputs, inspect the resolved build, test and tool closures and the source/fixture manifest including copied code, and record covered dependencies under D-12 before build, tool delivery or evaluation. The P7 integrator adds the conditional alternative to OPEN-001: if the owner's ruling bars covered use by the implementing families, the independently sourced hash and det providers of R1-cod1-01 become the M0 path. |

## The statistics items (agy1-stats)

These items are not in your bundles. They follow a separate track: Gemini review, Codex re-audit, then a Claude
third-family audit. They will be integrated after that, into P4, P7 and P9. P4's non-statistics items wait for that
integrator too, so that only one agent edits P4.

## Ids and registries

A new refusal code, verb, gate or OPEN id goes under "Registry requests" in your dispositions. Use the id the reviewer
proposed. The lead checks it for collisions and allocates any free numbers after integration.
