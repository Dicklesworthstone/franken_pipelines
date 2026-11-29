# Round 4 items routed to P9

<!-- from R4-cod2.md -->
### R4-cod2-10 — Record the scope of the steady-state result in H.9

**Classification** marginal · **Category** correctness · **Confidence** high

**Affected sections** Appendix H.9

The history currently uses the persistence of the outline as evidence about convergence. The R3 diff includes new state transitions, operation identities, evidence eligibility and milestone paths. A reader deciding whether to import the plan needs the distinction between retaining the table of contents and having stable implementation contracts. Link the detailed check instead of restating its per-Part counts.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -18915,1 +18915,2 @@ Appendix H.9 — status
-  - Round 3's changes outside statistics were mostly bindings and corrections. They did not restructure the plan.
+  - Round 3 kept the Part outline and changed executable contracts and acceptance paths across Parts.
+    The round-4 cod2 check records remaining structural findings in `planning/review/R4-cod2.md`.
```

