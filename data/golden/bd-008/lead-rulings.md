# Golden Harmonized Lead Rulings (BD-008)

Verbatim authoritative quotations of the eight harmonized lead rulings bound by BD-008:
- **ADR-LEAD-01 through ADR-LEAD-07:** `planning/draft/ASSEMBLY_NOTES.md`, section "Lead decisions on REGISTRIES.md open points (binding)" (lines 319–338), plus post-P5 harmonization amendments (lines 361–364, 374–375).
- **ADR-LEAD-08:** `planning/review/R9_LEAD_DECISIONS.md`, item `L9-03` (lines 40–45), cited in place of `ASSEMBLY_NOTES.md` (P0 §0.8; P8 §57.3 BD-008 ADR-set note).

Pinned by BLAKE3 digest in `data/golden/bd-008/manifest.json`.

---

## ADR-LEAD-01 (`planning/draft/ASSEMBLY_NOTES.md:319-326`)

> ## Lead decisions on REGISTRIES.md open points (binding)
>
> 1. **`tariff_effectiveness_claim` becomes the TENTH hard-false flag.**
>    - Reason: whether a tariff is legally in force is a LegalFact status that only FERC orders establish. The system
>      must never assert it.
>    - Amend D-02 and every "nine flags" site to "ten".
>    - The canonical spelling of the return-to-service flag is `return_to_service` (one name). Remove
>      `return_to_service_authorized`.

## ADR-LEAD-02 (`planning/draft/ASSEMBLY_NOTES.md:319,327-328,361-364`)

> 2. **Survey calibration crate.** `fpline-survey-calib` maps to `fpline-survey`, as its `calib` module, not to
>    `fpline-filing`. Calibration and hindcast sets belong to Survey (Part VI).

Post-P5 binding amendment (`planning/draft/ASSEMBLY_NOTES.md:361-364`):

> ## After P5 harmonization (lead, binding)
>
> - **Survey calibration.** There is no `fpline-survey` crate. Calibration and hindcast code is the `calib` module of
>   `fpline-harvest`. This amends lead decision 2.

## ADR-LEAD-03 (`planning/draft/ASSEMBLY_NOTES.md:319,329-330`)

> 3. **The accounting CLI noun is `books`,** matching `fpline-books`. The noun `ledger` is retired from the CLI to
>    avoid confusion with the Trench crate `fpline-ledger`. The Trench log noun is `log`.

## ADR-LEAD-04 (`planning/draft/ASSEMBLY_NOTES.md:319,331`)

> 4. **6xx (gym) refusals get exit code 7.**

## ADR-LEAD-05 (`planning/draft/ASSEMBLY_NOTES.md:319,332`)

> 5. **Gym-only verbs outside the gym** refuse with FPLINE-REF-305 (mode not permitted).

## ADR-LEAD-06 (`planning/draft/ASSEMBLY_NOTES.md:319,333-335`)

> 6. **One packet verb.** It is `fpline packet prepare --kind <ratebase|decision|integrity|…>`, and the top-level
>    noun `packet` matches the Packet plane. There are no aliases. `ratebase packet prepare` and
>    `manifold packet prepare` are remapped.

## ADR-LEAD-07 (`planning/draft/ASSEMBLY_NOTES.md:319,336-338,361,374-375`)

> 7. **`record` becomes the fifth verb class.** It appends a human or field observation or attestation to the
>    authority log. It is not an effect on the world and needs no release token. It does need an authenticated
>    principal.

Post-P5 verb-class harmonization (`planning/draft/ASSEMBLY_NOTES.md:374-375`):

> - **Verb classes.** Five: read, compute, prepare, record and admin (REGISTRIES §2.1, P5 §44). Gym is a mode, not a
>   class. Release is `fpline auth mint`, an admin verb. (This corrects an earlier lead note.)

## ADR-LEAD-08 (`planning/review/R9_LEAD_DECISIONS.md:40-45`)

> - **L9-03 · ADR-LEAD-08 is allocated (group G, BDF9-42).**
>   - The served envelope renders FMT-ANCHOR-1's `(seq, digest)` heads only for the contexts the caller's lane may
>     read. This is lane-scoped anchor rendering.
>   - Storage, sequence numbering and INV-SUB-32 are unchanged.
>   - The ADR is recorded at M0 with ADR-LEAD-01 to ADR-LEAD-07 (P0 §0.8; BD-008). The served form is versioned with
>     N and N−1 readers.
