# GATE-WORD-01 v1 Review Record (`BD-264`)

- **Corpus ID:** `GATE-WORD-01`
- **Version:** `v1`
- **Review status:** `pending_independent_review` (strict qualification blocked until independent peer review completes)
- **Author runner:** `agy-build-1` (covered, `gemini`, `docs/delivery/roster.toml`)
- **BD-019 implementer runner:** `claude-orchestrator` (covered, `claude`)
- **Eligible independent reviewers:** `codex-build-1` or `codex-build-2` (covered, `codex-gpt`, scope includes `"review"`)
- **Reviewer runner:** _(pending — never self-signed)_
- **Review date:** _(pending)_

## Frozen Digests

- `pairs.jsonl`: `blake3:977268d1f71504480015d04d3e9119e1a54036c2b81f145d3c34c93a4c3a4bb5`
- `manifest.toml`: `blake3:5c8074e32ac29b4f3c7c0faa1ecd7280a7e0c0e6f918bd95f8426f576dbcae3a`
- `registries/flags.toml`: `blake3:3d5f502c9d6844cb65bce23aeba3ac5806450b6f22fc21bf1cec2496b4f6c75a`
- `registries/refusals.toml`: `blake3:fb3fef2c488901d9e02d005ef8cf9c97ea8a0dad0df11ecfbb0b510deb698b37`
- `registries/wording.toml`: `blake3:f91013cdc68ce49326228c0592b8c19e306368144145bf6d32239602aa2f2c9f`

## Frozen Denominators

- Total pairs: `300` (`300` banned, `300` allowed, `600` unique sentences)
- Threshold: `FN = 0`, `FP <= 6` (`<= 2.0%`)
- `INV-RB-02`: `50` pairs (minimum `40`)
- `G-GYM-WORD`: `55` pairs (minimum `40`)
- `typed_quote_or_legal_fact`: `50` pairs (minimum `30`: `20` typed `RegulationText` quotes + `20` attributed `LegalFact` statuses)
- `adversarial`: `48` pairs (minimum `30`: full-width Latin, Cyrillic homoglyphs, soft hyphens, zero-width spaces, Unicode en-dashes, line breaks)
- `GATE-FILE-05`: `80` pairs (minimum `50`)
- Per-flag counts (`banned` / `allowed` counterexamples):
  - `custody_transfer_certified`: `17` banned / `17` allowed
  - `execution_authorized`: `18` banned / `18` allowed
  - `filing_claim`: `34` banned / `34` allowed
  - `hca_designation`: `17` banned / `17` allowed
  - `integrity_signoff`: `17` banned / `17` allowed
  - `maop_of_record_claim`: `17` banned / `17` allowed
  - `no_leak_claim`: `18` banned / `18` allowed
  - `regulatory_compliance_claim`: `22` banned / `22` allowed
  - `return_to_service`: `19` banned / `19` allowed
  - `tariff_effectiveness_claim`: `25` banned / `25` allowed

## Disputed Rows and Resolutions

_(Pending independent reviewer audit of all 300 pairs.)_
