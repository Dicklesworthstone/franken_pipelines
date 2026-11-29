# Round 5 amendment fragments: P3b (§15–§20)

Integrator: G04 (round-5 P3b; Claude family; the reviewer was GPT-family, so the review is cross-family). Per
L5-02, a fragment is written only where a P3b item cannot be applied without contradicting binding text. Binding
text means `planning/PLAN_SPINE_D_B7_FINAL.md`, `planning/PLAN_SPINE_D_R1_STATS.md`,
`planning/PLAN_SPINE_D_R2_STATS.md`, an ADR (none exist), `planning/PLAN_SPINE.md` §D, or a round 1–4 lead ruling.

I checked every P3b-primary and P3b-secondary item against that text on 2026-11-28. Only one conflicts: C-01, with
PLAN_SPINE §D D-42. The others were checked and do not conflict:

| Item | Binding clause checked | Result |
|---|---|---|
| C-02 | PLAN_SPINE §D D-09: "minimum bills and take-or-pay are structurally impossible (18 CFR 284.7(e), 284.9(c))" | No conflict. The round-5 text keeps the minimum-bill bar and corrects only the reservation-fee allocation sentence, which D-09 does not state. |
| C-01 (capture class) | FINAL D-39 item 4, the five capture classes | No conflict. Five classes are kept. "Contract-fixed" is read as "the share is fixed by contract", with a state-dependent formula payoff (§19.7.3). |
| C-16 | FINAL's regulatory-reset clause (the same `RegHazard` law for every arm, conditioned on pending filings) | No conflict. Owner filings become actions and conditioning markers, which is what "conditioned on pending filings" requires. |
| C-03, C-04 | D-08 (point-day allocation identity); D-10 (no physical intraday claims) | No conflict. A contractual hourly profile is a LegalFact, not a physical intraday claim. The point-day identity is unchanged. |
| C-05, C-06, C-07, C-08, C-09, C-12, C-21, C-22, X-04, P-19, P-24, X-07, C-11, C-15 | No binding clause states these rules | No conflict. |

## AM-R5:C-01 · Basis-linked negotiated rates restored; commodity optionality on interstate service only through an authorized formula

**Supersedes.** `planning/PLAN_SPINE.md` §D, **D-42 Capital**, bullet 4 (line 596), exact quote:

> "  - Commodity optionality applies only to G&P, intrastate systems and market-based storage."

The bullet's source line (line 598), "Source: B3 H-B3-4, H-B3-6, H-B3-7.", gains the note "(H-B3-7 narrowed by
AM-R5:C-01)". The other three D-42 bullets are unchanged.

**Replacement.**

> "  - Commodity optionality enters owner value through G&P, intrastate and market-based-storage election or
>   authority modules. On interstate open-access service it enters only through the payoff of a filed negotiated
>   formula whose authority resolves under the negotiated-rate policy version operative on the transaction date
>   (114 FERC ¶61,042, 2006, permits gas basis differentials again; the 2003 bar is historical). The owner's
>   share is the formula's payoff. A capacity holder's uncontracted spread-option value is never owner value, and
>   withholding stays refused."

**Why.**
- B3 §1 #14, and through it D-42 and H-B3-7, recorded the 9 July 2003 modification (104 FERC ¶61,134), which barred
  negotiated rates priced on gas basis differentials.
- On 19 January 2006, on rehearing and clarification in Docket PL02-6-001, the Commission decided "to again permit
  the use of gas commodity basis differentials in negotiated rate transactions without regard to the existence of a
  revenue cap". That is 114 FERC ¶61,042, ¶7 (71 FR 4362–4364, FR Doc E6-941).
- It relied on four safeguards (¶¶10–11), and investigates manipulation case by case:
  - the rule that capacity goes to maximum-rate bidders;
  - the filing and notice of each agreement;
  - its own monitoring;
  - NGA §4A.
- A certificate order of 18 June 2026 (Eastern Gas Transmission and Storage, CP25-528-000, 195 FERC ¶61,218, n. 46)
  still cites the negotiated-rate policy through the 2006 orders.

So D-42's bullet, read literally, bars an owner-value route that has been lawful since 2006. That removes a lawful
contract family from recontracting, expansion and rate-design comparisons.

The replacement narrows rather than reverses the bullet. The owner gets the formula's payoff only, the holder keeps
the rest, and the shipper's recourse option bounds acceptance. D-38 and the withholding refusal (FPLINE-REF-727)
are untouched.

**Verification.**
- **Primary sources, read 2026-11-28:**
  - <https://www.govinfo.gov/content/pkg/FR-2006-01-26/pdf/E6-941.pdf> (¶7, ¶¶10–11; issued January 19, 2006;
    Docket PL02-6-001);
  - <https://www.ferc.gov/sites/default/files/2026-06/CP25-528-000.pdf> (n. 45, the 1996 Alternative Rate Policy
    Statement; n. 46, "104 FERC ¶ 61,134 (2003), order on reh'g & clarification, 114 FERC ¶ 61,042, reh'g dismissed
    & clarification denied, 114 FERC ¶ 61,304 (2006)").
- **Arithmetic.** `planning/review/R5-sims/P3b/c22_market_clearing.py` (`python3 -I`). A formula share α of
  scarcity rent moves value between owner and holder ($0, $350k and $700k a day to the owner at α = 0, 0.5 and 1)
  and leaves total surplus at $1,450k a day. That is the conservation property the replacement relies on.
- **Fixtures.** KA-TRF-03 (P3b §19.9) and the C-01 chain in P3b §19.6.1:
  - a 2004-dated basis-linked agreement is refused (704);
  - a 2027-dated one with recourse available and the agreement filed is admitted;
  - one without recourse is refused (702);
  - formula replay gives the owner its payoff and the holder the rest;
  - a shipper's spread option yields zero owner credit;
  - withholding under an admitted formula is still refused (727).
- **Unverified.** Whether any agreement executed under the 2003 version was grandfathered (P3b OPEN-TRF-4).

**Copies.** Every place that states, or depends on, the superseded bullet or the 2003 bar.

| File | Location | Status after round 5 |
|---|---|---|
| P3b | header line 26 ("D-38 and D-42 bound"); §15.1 Q-MKT-05; §15.3.1 heading and body, with H-B3-7 narrowed; INV-MKT-02; §16.3.5 renewal alternatives; §16.3.6 negotiated bullet (now a pointer); §19.2 `nra_` and `cat_`; §19.3 (owning statement); §19.6.1 C-01 chain; §19.7.3 Contract-fixed row and note; §19.9 704 row, GATE-TRF-04, KA-TRF-03; §19.11 M4; §20 header; §20.2 `mba_` gate; INV-STOR-03 | applied by G04, citing AM-R5:C-01 |
| P3d | §27.1 doctrine 6 (the D-42 restatement); §27.14 rate-form dimension; §26.3 recourse band | applied by the P3d integrator, citing AM-R5:C-01 (R5-dispositions-P3d.md) |
| P2 | §7.6 index row for 704 | applied by the P2 integrator; registry rename requested (see the P3b dispositions, Registry requests) |
| P9 | glossary "Negotiated rate"; B.3 H-B3-7; J.5 rows for 2003 (historical) and 2006; requirement-map row "Negotiated-rate legality" | applied by the P9 integrator. The map row's owner column names §16.3.6; P3b's owning statement is §19.3, so it should read §19.3 |
| P4 | §31.5 (line 547): "remove the withholding-for-basis payoff" | consistent; no change needed. The withholding refusal stands |
| P7 | GATE-TRF-04's row; new KA-TRF-03 and GATE-TRF-06 rows | for the P7+P8 integrator |
| P8 | BD-218 / BD-222 and any Tariff bead that lists 704's old meaning | for the P7+P8 integrator |
| REGISTRIES.md | line 354, `FPLINE-REF-704 BasisLinkedNegotiated` "A basis-linked negotiated rate" | lead only: description to "A negotiated formula whose authorizing LegalProposition is missing, or resolves inadmissible or unknown"; the name is for the lead to decide |
| PLAN_SPINE.md | §D D-42 bullet 4 and source line | lead only: this fragment |
