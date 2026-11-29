# B03 enrichment proposals

## 1. Make the public identity inputs reachable from BD-072

BD-072 (`fpl-bd-072-ytt`) needs PHMSA OPID and NPMS county-mileage snapshots and EIA-176 company identifiers. Its direct dependencies provide official FERC filing facts (BD-055, `fpl-bd-055-v6n`) and CER key points plus EIA weekly storage (BD-058, `fpl-bd-058-ykt`). Neither row explicitly delivers those identity source pins. [DESIGN, proposed at enrichment] Give BD-063 (`fpl-bd-063-g42`) explicit ownership of the M0 OPID and county mileage snapshot that §47.9 already assigns to `phmsa.files`, and give one WP-08/WP-10 task explicit ownership of the public EIA-176 NGQS company snapshot. Add dependencies from BD-072 to the relevant producer(s) if no existing transitive edge already delivers their qualified snapshots. Keep archive acquisitions outside the closure.

## 2. Specify the crosswalk calibration report before scoring

§11.15, §48.3 and GATE-NET-XWALK-01 require ±0.05 calibration per decile. They leave the bin boundary convention and disposition of missing bin support unstated. [DESIGN, proposed at enrichment] BD-073 (`fpl-bd-073-7rk`) freezes the bin convention before evaluation and records support, mean confidence, empirical match frequency and their gap for each bin. The gate owner settles missing support before recording the verdict. Preserve the ≥100 audit sample, ≥0.98 precision at `known` and ±0.05 calibration thresholds.

## 3. Distinguish GTN work order from archive dispatch priority

§56.4 and §57.3 start the approved backfill with BD-068 (`fpl-bd-068-ehb`), upstream of Alliance/Viking BD-069 (`fpl-bd-069-zjv`). §47.8 dispatches earliest proven expiry first and breaks ties in favor of Alliance/Viking, with forward budget from day one. [DESIGN, proposed at enrichment] Make the BD-068 → BD-069 dependency represent availability of the collector and the first GTN tests. Put the common approval-scoped forward budget and expiry scheduling in their shared harvester so this dependency cannot delay expiring Alliance/Viking snapshots until a full historical GTN backfill completes. Keep both stages outside all milestone acceptance closures.

## 4. Align the two KA-RB-01 routes on the binding statistic

The BD-076 row's abbreviated note puts the median, mean and weighted mean over the inclusive decile band. FINAL D-11 and §19.8.5 calculate the median over all eligible CIDs and trim only the two means. [DESIGN, proposed at enrichment] Give BD-076 (`fpl-bd-076-ff8`) an explicit full-cohort median witness for both workpapers and reuse the exact rule in BD-077 (`fpl-bd-077-19a`) after its independent input selection. Carry the controlling formula into the §57.3 wording in a later plan pass. Keep exact CID sets, weights and tolerance.

## 5. Assign the Epping eTariff watch explicitly

§47.9 lists eight eTariff systems including Epping, while the BD-063 row and M0 dataset inventory list seven. BD-062 (`fpl-bd-062-9v1`) captures Epping independently for KA-RB-02. [DESIGN, proposed at enrichment] Set explicit stage ownership for Epping's recurring diff separately from its one-off dossier, and make the seven-system M0 count or eight-system watch cohort explicit. Preserve the ≥50 status-history fixture, the pinned Epping docket fixture and its current graph.

## 6. Bind PPI variants to the operative notice at the oracle boundary

The C-02 summary and BD-065's original note conflate the regulation's seasonally adjusted PPI-FG language with a specific notice's inputs. §19.6 and 91 FR 29125 show July 2026 explicitly used `WPUFD49207` and one-decimal annual figures. [DESIGN, proposed at enrichment] Keep the 14 published notices in BD-061 (`fpl-bd-061-5qs`), the cited series/vintage pins in BD-065 (`fpl-bd-065-8of`) and the six-decimal reconstruction in BD-078 (`fpl-bd-078-6j2`). Have the handoff bind each notice to the exact source series, release, calendar, annual precision and offset. Preserve the historical 0.000068 miss and correct the summary in a later plan pass.
