# ADR-LEAD-01: Ten D-02 Hard-False Flags and Canonical Spelling `return_to_service`

- **Status:** Accepted
- **Date:** 2026-11-29
- **Origin / Provenance:** `planning/draft/ASSEMBLY_NOTES.md:319-326` ("Lead decisions on REGISTRIES.md open points (binding)", item 1); `COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md` §0.8, §6.5 ("Hard-false flags (D-02)").
- **Enforcement:** `xtask check-flags` (BD-007), `fpline-envelope` `HardFalse` ZST (BD-020), `GATE-CORE-02`.

## Context

Earlier drafts varied between nine and ten D-02 hard-false flags and used two spellings for the return-to-service flag. Whether a tariff or rate is legally in force is a `LegalFact` status established exclusively by FERC orders (NGA §4(d)–(e), 18 CFR §154.501(a)(1)), which the system must never assert.

## Decision

1. **Ten hard-false flags.** D-02 is amended from nine to **ten** hard-false flags by adding `tariff_effectiveness_claim` as the tenth hard-false flag. Every envelope emits all ten flags as `HardFalse` (`false` in every build, every world, with no boolean setter):
   1. `execution_authorized`
   2. `integrity_signoff`
   3. `maop_of_record_claim`
   4. `regulatory_compliance_claim`
   5. `custody_transfer_certified`
   6. `filing_claim`
   7. `return_to_service`
   8. `tariff_effectiveness_claim`
   9. `hca_designation`
   10. `no_leak_claim`
2. **Sole canonical spelling.** The canonical spelling of the return-to-service flag is `return_to_service` (one name). The earlier draft synonym `return_to_service_authorized` is removed and forbidden.

## Consequences

Every robot schema, envelope, and `registries/flags.toml` row carries exactly these ten flag names wired `false`, enforced statically by `xtask check-flags` on all CI lanes (L1–L4).
