# Round 4 items routed to P6

<!-- from R4-cod2.md -->
### R4-cod2-08 — Close the optional archive monitor on the evidence it owns

**Classification** structural · **Category** robustness · **Confidence** high

**Affected sections** §47.12, §52.3 GATE-DATA-04, BD-071 and BD-103

BD-071 is an intentionally optional terminal bead. BD-103 assigns the EBB parser's fuzz target to it, but its row has only monitor and outage acceptance. The §47.12 monitor also requires retention-probe freshness and complete capture of expiring transactional windows. Connect those requirements to the same optional bead and record the parser's acceptance there under FINAL D-12 and D-13.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -14161,1 +14161,1 @@ §47.12 — monitor summary
-| GATE-DATA-04 | EBB archive health: ≥ 99% of expected cycle snapshots per pipeline over 30 days; no missed 90-day transactional window; a `RetentionProbe` per pipeline × dataset no older than 35 days | Monitor only; no M0–M2 gate depends on it (D-13) | Week 1 after approval |
+| GATE-DATA-04 | EBB archive health monitor and fault fixtures as defined in §52.3 | Monitor only (D-13) | Week 1 after approval |
@@ -15434,1 +15434,1 @@ §52.3 — GATE-DATA-04 owner
-| GATE-DATA-04 | §47 | D · EBB archive health (D-13) | Expected cycle snapshots per pipeline | Monitor: ≥ 99% over 30 days, no missed 90-day window (284.13(b) access is 90 days); gates nothing in M0–M2 | From owner approval of OPEN-EBB-HARVEST (default: no collection, probes included) | — |
+| GATE-DATA-04 | §47 | D · EBB archive health (D-13) | Expected cycle snapshots and transactional windows per pipeline, last admitted RetentionProbe per pipeline and dataset, and injected outage/schema-drift cases | Monitor reports ≥ 99% of expected snapshots over 30 days, no missed 90-day window, RetentionProbe age ≤ 35 days, and an alarm for every seeded outage or drift. Before a full admitted window exists, report its coverage and pending status. BD-071 records monitor evidence outside milestone closures | From owner approval of OPEN-EBB-HARVEST (default: no collection, probes included) | — |
@@ -17067,1 +17067,1 @@ §57.3 — BD-071 optional evidence
-| BD-071 | [fault] GATE-DATA-04 archive monitor with injected outages and schema changes | test | WP-06 | BD-069 | ≥ 99% of expected snapshots over 30 days; every injected outage and drift raises an alarm; detailed logging | A monitor only, run if collection is approved; no milestone gate depends on it. |
+| BD-071 | [fault] GATE-DATA-04 archive monitor and the EBB parser's optional fuzz smoke | test | WP-06 | BD-069 | Record the §52.3 archive health and fault outcomes with detailed logging. Exercise the EBB HTML parser's GATE-SEC-01 fuzz smoke on 10⁶ inputs as assigned by BD-103, with its own result | Runs inside the approved archive lane. No milestone gate depends on it. |
```

