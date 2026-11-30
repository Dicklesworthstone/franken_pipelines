# Part II — Refusal Register (Fixture Excerpt)

### 7.6 Refusal codes (the registry)

Refusals are typed values with a plain sentence, a `fix` hint and `next_actions`. Live codes and tombstones are generated in ascending integer code order from the canonical refusal registry.

<!-- generated: refusals live -->
| Code | Family | Exit | Name | Meaning | Owner |
|---|---|---|---|---|---|
| FPLINE-REF-101 | 1xx | 3 | AllocationIncomplete | Allocations at a point and gas day do not sum to the measured quantity (±0) at commit (D-08) | §7.6 |
| FPLINE-REF-301 | 3xx | 7 | SocWall | Read or conduit disclosure crosses a Part 358 Standards of Conduct wall | §6.10 |
| FPLINE-REF-307 | 3xx | 7 | FlagAssertion | Output asserts or sets a D-02 hard-false flag's content | §6.5 |
| FPLINE-REF-500 | 5xx | 8 | StackLockMismatch | Resolved dependency pin, checksum, source, or confinement disagrees with franken-stack.lock | §40.2 |
| FPLINE-REF-501 | 5xx | 8 | SecondAsupersyncId | One BuildProfile resolves more than one asupersync package identity (INV-SUB-16) | §40.3 |
| FPLINE-REF-625 | 6xx | 7 | AdvisoryTrialProtocolUnregistered | Advisory trial analysis lacks a verified preregistered protocol or exceeds its registered scope | §36.8 |
| FPLINE-REF-704 | 7xx | 3 | NegotiatedFormulaUnauthorized | Authorizing LegalProposition missing, inadmissible or unknown for the transaction's date and scope (AM-50) | §19.3 |
<!-- end generated -->

Retired refusal codes are tombstoned and never reused:

<!-- generated: refusals tombstones -->
| Code | Retired meanings | Use instead |
|---|---|---|
| FPLINE-REF-150 | P3a Identity I violation; P3b rights over-subscribed | 101 (P3a), 106 (P3b) |
| FPLINE-REF-381 | FunctionWallCrossing, a read crossing a function wall (retired R2-agy1-10) | 301 |
| FPLINE-REF-766 | P3d Page 700 identity failure | 798 |
<!-- end generated -->

Surrounding prose after both refusal blocks stays untouched by regeneration.
