# P-03 corrected transcript, version 1

| Capture field | Value |
|---|---|
| Oracle reference | P-03, §13.5 and Appendix E.1 |
| Source | `planning/review/R5-sims/P3a/p02_p03_p04_checks.py` |
| Preserved transcript | `planning/review/R5-sims/P3a/p02_p03_p04_checks.out` |
| Captured | 2026-11-29 19:40:09 EST, PR7 B10 |
| Publisher version | R5-sims original source, corrected display version 1 |
| Licence | Repository LICENSE |
| Inputs digest | SHA-256 `a9b09ed41a6dced6a51c061fa43b0fd3b8aadba93ec55e420a6e23a03f796293` for the source containing the pinned inputs |
| Preserved output digest | SHA-256 `3c2e0881a98289b241d773bc6fd3067b13c424c272d24fdd3c3294d654531456` |
| Corrected output digest | SHA-256 `ee8eda391169b17c84ce63a76e6ce018b6a8f006e611529c980f1dd647ba56a6` |
| Reproduction | `python3 -I -B planning/review/R5-sims/P3a/p02_p03_p04_checks.py`, then replace stdout line 6 with the reviewed display from B10’s capture. All other lines are identical. |
| Captured by | Codex PR7 B10 worker |
| Non-author reviewer | Codex PR7 lead integration, a separate session |
| Review timestamp | 2026-11-29T20:38:56-05:00 |

The pinned runner exited 0 under Python 3.15.0 and reproduced the original transcript byte for byte.
For the rejected construction, substituting Re into 64/Re gives φ(ṁ) = 16πDμ·sign(ṁ)·√(ṁ² + ε²).
The limits are ±16πDμε and the right-minus-left difference is 32πDμε. Independent decimal arithmetic yields
one-sided magnitude 0.0001133786312221609 kg²/s² and jump +0.0002267572624443217 kg²/s².
The reviewer verified the original script, original stdout and candidate digests, and all 14 candidate lines.
The only change is the line that labelled the one-sided magnitude as the expected full jump.

Supply the reviewed transcript and this capture to BD-243 for the specification bundle and to BD-244/BD-372 for
replay provenance. BD-209 continues to compare the analytic admitted-law result. The original script and transcript
remain available at their pinned digests. Candidate admission and CAS binding remain governed by §§51.3 and 57.7.
