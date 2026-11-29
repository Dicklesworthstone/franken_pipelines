# B09 resumed enrichment proposals

The stopped worker's A-01 through A-13 are in `B09-proposals-partial/proposals.md`. This file continues that review.

### B09R-01 · Split BD-210 (fpl-bd-210-79bq)

At M3 decomposition, assign a harness child, separate SYS-HYD-1 and scale workload test children, a fault-control child and a long-step known-answer child. One registered throughput producer combines the two workload results on the same candidate configuration. Test children consume BD-209's (fpl-bd-209-1hqm) scope-matched accuracy evidence and BD-042's (fpl-bd-042-c2s) logging. Seed both a fast inaccurate run and an accurate slow run.

Grounding: FINAL D-15/D-19, §13.14, §51.10, §52.3 GATE-PHYS-THRU and GATE-PHYS-LONGSTEP, §55.6 and the stopped worker's BD-210 draft.

### B09R-02 · Design BD-210 (fpl-bd-210-79bq)

[DESIGN, proposed at enrichment] Adopt the performance report field names in BD-210.cod.md. Include a versioned configuration block and both solver-only and full end-to-end times in the same evidence record. Keep hardware measurements outside the deterministic trajectory digest.

Grounding: FINAL D-19 and §13.14 require the reported values and scope but do not fix their serialization names.

### B09R-03 · Stage producers for BD-215, BD-223, BD-226 and BD-231

At decomposition, add a concrete GATE-WF-01 producer to each acceptance closure (fpl-bd-215-24on, fpl-bd-223-5nd4, fpl-bd-226-keq3, fpl-bd-231-3i9t). Name the required action and record producers by branch, mode and due clock. In M4 also assign separate GATE-ROBOT-02, GATE-CEO-PLAY-01 and GATE-WORK-01 packet-stage producers. Preserve the distinct continuous company and ShadowPublic replay witnesses at M6.

Grounding: §51.10, §52.3 GATE-GATE-01 and GATE-WF-01, and §57.5 BD-223 call for these child producers. The imported closures currently have only the named epic dependencies.

### B09R-04 · Stage timing for BD-218 (fpl-bd-218-3ci8)

Name the producer for KA-CAPX-01's looping-ratio fixture and whether it must be eligible in the M3 cut or is first consumed in M4. The M3 milestone appears in §52.3's row, while §55.6 omits it and §55.7 assigns it to BD-218 with the M4 capital suite. Preserve the independent ≤1% comparison either way.

### B09R-05 · Decision clock producer for BD-222 (fpl-bd-222-0n26)

At decomposition, bind the `OB-UNGS-BRA` replay to both the Cushion storage scope producer and the dated obligation/clock producer. Give the child a case with a due date crossing a simulation epoch and prove same occurrence after a restart. The acceptance summary names the domain gates, while §57.5 also explicitly commits the clock.

Grounding: §20.2, §39.7, §55.7 and BD-222.

### B09R-06 · Separate partner and base receipts for BD-225 and BD-226

Register a base closure disposition producer under BD-226 (fpl-bd-226-keq3) and a partner-only intake/release producer under BD-225 (fpl-bd-225-zzsu). Exercise approved-but-unsigned and approved-but-failed-OT receipts. The base witness must be available without a successful partner run; the separate partner producer consumes active owner, agreement and OT witnesses.

Grounding: §51.10, §52.3 GATE-DLV-05 and GATE-OT-01, §55.8 and the BD-226 dependency firewall.

### B09R-07 · Registered API evidence for BD-229 (fpl-bd-229-446w)

Give the §55.9 as-of API read script its own named `pass` stage and producing child at M6 decomposition, with the OPEN-SUB-12 ADR and an approved client/transport witness. Preserve KILL-LIVE-CR as its independent dependency and routing hard stop. An eligible static result alone does not prove the API read.

Grounding: §44.5, §51.10, §52.3 GATE-GATE-01 and KILL-LIVE-CR, §55.9, and BD-231's explicit API pass requirement.

### B09R-08 · Donation ownership for BD-230 (fpl-bd-230-i1gm)

At M6 decomposition, tie the `fs-gasnet` adoption or timed fallback to the child that supplies the actual submitted donation receipt and D-15-qualified gas solver fixture. BD-209 (fpl-bd-209-1hqm) supplies manufactured numerical proof, but BD-230's direct predecessors name the EOS, card and corrosion donations only. Preserve any eligible transitive solver dependency and make the actual donation receipt producer explicit.

Grounding: §41.6, §55.9, §56.5 and §57.5 BD-230.
