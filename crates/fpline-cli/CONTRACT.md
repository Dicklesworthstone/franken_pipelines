# fpline-cli (`fpline`)

- **Authoring bead:** `BD-045` (`fpl-bd-045-q8j`)
- **Earliest consuming bead:** `BD-046` (`fpl-bd-046-k82`)

## Purpose

Expose Faceplate commands through the `fpline` binary (`Layer::U`):
1. Offline public discovery (`fpline stack show`, `fpline robot-docs`,
   `--schema`, `--help`) with zero ambient I/O.
2. Daemon-backed M0 commands (`doctor`, `log show|verify`, `anchor show|diff`,
   `repair prepare|run`, `filing ingest|query`, `tariff search`, `cert show`,
   `snapshot export-public`) over a local Unix domain socket to `fplined`
   without linking `fpline-service`.
3. §39.11 F1 stopped-daemon handling: serves only a pre-exported stale Public
   snapshot when explicitly provided for `anchor show`, and refuses every other
   read and write with exit `4` and a schema-valid `FMT-ENV-1` refusal envelope.

## Verify an installed capture (BD-041)

With an operator credential, run `fpline oracle verify OR-BARLOW-192-105`
to check the active capture. Use `--oracle-version 1` to select a specific
version, including one superseded by an erratum. Supply `--expected-digest`
with the 64 lowercase hex digits of a record digest obtained independently
to check the identity of that capture.

Without an independent pin the command checks local consistency only.
`--json` includes the version, any successor, reviewer, both CAS roots,
byte counts, record digest and index digest. A new version changes the
index digest while retaining the old record digest. Verification needs an
existing store on the daemon host. It never runs the capture command.

## Inspect an eCollection RSS capture (BD-052)

Use a running Unix m0 daemon and its operator credential. Set `FPLINE_SOCKET` and
`FPLINE_CREDENTIAL_FILE` to the matching socket and operator file. This reads an
existing capture. It makes no outbound request. In this example `DATA_DIR` is
the daemon's data directory, `RSS` is a retained FERC XML file, and `OBSERVED`
is the retrieval time in UTC Unix seconds **from that capture's records**.
Use the actual world from `fpline world show` in the key.

```sh
WORLD=sho.deplocal.1
sha=$(shasum -a 256 < "$RSS" | cut -d ' ' -f 1)
key=$(printf '%s:%s:raw:ecollection:%s.%s:NT:g0' fpline1 "$WORLD" "$sha" "$OBSERVED")
stage="$DATA_DIR/ops/ecollection"
mkdir -p -m 700 "$stage"
(set -C; umask 077; cat "$RSS" > "$stage/$sha.xml") &&
fpline --json filing ingest --record-kind ecollection_rss \
  --staged-rss-sha256 "$sha" --retrieved-at-unix-secs "$OBSERVED" \
  --key "$key"

fpline --human ratebase screen --recipe ecollection_feed \
  --cid C000633 --form-filter 6q --year 2026 --only-eligible-downloads
fpline --json ratebase screen --recipe ecollection_feed --limit 50
```

Stage as the daemon owner in a trusted directory. For retries, repeat the
ingest command with the same key and arguments. A committed retry uses its
receipt even if the staging file has moved. A month capture also needs
`--feed-scope month --feed-year YYYY --feed-month M` and a distinct key.
For an XML file small enough for a **1 MiB encoded request**, substitute
`--raw-rss-file "$RSS" --expected-sha256 "$sha"` for the staged option.
The checked-in [one-item excerpt](../fpline-harvest/tests/fixtures/ecollection/README.md)
illustrates filing 393407. Its file hash identifies only that excerpt.
For that excerpt and an illustrative timestamp of `1796256000`, the
expanded example key is
`fpline1:sho.deplocal.1:raw:ecollection:84eb363ce308dbe9a1b305c7a60071bde70ac2f92104b540dfd10cbdb998ba1e.1796256000:NT:g0`.
Use the capture's own retrieval time for an actual ingest.

Read `data.submissions[].documents` for the official public XBRL and HTML
descriptors. Repeat the same selection with `--cursor TOKEN` until
`data.next_cursor` is null. The first page fixes the anchor. Use `--as-of`
to start at a specific retained anchor, and `--cut-unix-secs` for a retrieval
cut within it. Check `coverage_gaps`, `parse_gaps`, `conflicting_submission_ids`
and their counts before relying on the results. See the
[service contract](../fpline-service/CONTRACT.md#ecollection-inventory-bd-052)
for timestamp and completeness limits.

## Load annual Form 2 and Form 6 filings (BD-055)

Use a running Unix m0 daemon and its operator credential, with `FPLINE_SOCKET`
and `FPLINE_CREDENTIAL_FILE` set as above. The input is a zip archive of XBRL
filings as FERC published them, such as `ferc2-xbrl-2025.zip` or
`ferc6-xbrl-2025.zip` from Catalyst Cooperative's public-domain "PUDL Raw FERC
Form 2" and "Form 6". First unpack FERC's taxonomy for each form and year as the
[service contract](../fpline-service/CONTRACT.md#annual-filings-from-fercs-own-files-bd-055)
describes. Nothing here makes an outbound request.

```sh
python3 scripts/load_annual_filings.py --list ferc2-xbrl-2025.zip
python3 scripts/load_annual_filings.py --data-dir "$DATA_DIR" --world sho.deplocal.1 \
  ferc2-xbrl-2025.zip ferc6-xbrl-2025.zip

fpline ratebase screen run --recipe page520 --year 2025
fpline ratebase screen run --recipe page520 --year 2025 --cid C000962
fpline ratebase screen run --recipe page700 --year 2025
fpline ratebase screen run --recipe page700_restated --year 2024
```

Run it as the daemon's owner. The company and the year come from each filing.
Filings go in by publication time, so a company's corrected filing is stored
last and is the one the screens count. A refused filing is listed with its
reason, the others still go in, and the exit status is 1. Running it again
stores nothing twice.

## Replay one harvested series (BD-051)

Choose the anchor for the ledger cut and use `--as-of` for the decision time.
For example, with a retained source and its extracted facts in `series.json`,
run the following commands using the SHA-256, admission anchor and decision
anchor from the capture and admission receipts.

```sh
fpline survey provenance show "$RAW_SHA256" --as-of "$ADMISSION_ANCHOR" --json
fpline survey vintage get --bundle-file series.json --anchor "$DECISION_ANCHOR" \
  --source-key ferc.form2 --respondent-id C000640 --period-key FY2025 \
  --schedule p.521 --concept-or-line line_1 --as-of 2026-08-19T23:59:59Z \
  --read-mode operational --policy latest_as_known_at --require-resolved --json
```

Put the source receipt's `raw_sha256`, `cas_blake3` and `batch_digest` in
each fact's provenance as `raw_sha256`, `cas_blake3` and
`harvest_receipt_digest`. The fact's `admission.anchor_id` must identify the
retained parser admission cut and `admission_seq` its CELL-SRC sequence.
Supply independent evidence in `admission.available_to_decider`. An optional
`--cut-seq` may narrow the operational anchor. Widening it refuses 208.

For public reconstruction use `--read-mode historical`. A late acquisition can
qualify when the fact's evidenced `public_availability` interval ends by
`--as-of`. The selected raw receipt still has to exist at an explicit anchor.
Without `--anchor` the daemon evaluates only the supplied bundle. In either
mode, `verified_raw_source` covers the retained bytes and receipt alone.
Parser output, timing assertions and amendment edges come from the bundle.

## Inputs

CLI arguments plus `--json` / `--human`, optional `--socket` (`FPLINE_SOCKET`),
`--credential-id` (`FPLINE_CREDENTIAL_ID`), `--token` (`FPLINE_TOKEN`),
`--idempotency-key`, and `--public-snapshot` (`FPLINE_PUBLIC_SNAPSHOT`).

With no connection, `anchor show` accepts the four fields written by
`snapshot export-public` — a canonical anchor ID, lane `public`, `stale: true`
and projection backend `segments-only` or `fsqlite`. An explicit `--anchor`
or `--cut` must match the file. An explicit `--latest` requires a live daemon.
An unavailable cut or invalid export gives 542 (exit 4). The offline result
reports `access_record_written: false`, `served_offline_f1: true` and the
`snapshot_blake3` of the bytes read. Compare this digest with the receipt
from the exporter to verify the file against a trusted copy.

## Outputs

`question list --coverage --milestone M1` includes outstanding M0 and M1
questions and their owners. Ordinary milestone filtering remains exact.
`question run <id>` accepts the slots shown by `question show <id>`.
Both the named and positional ID spellings bind once. A typed
`caller_submit` action requires an explicit, separate invocation.
An `await_outcome` stop describes a missing precondition and supplies no key.

For `Q-RATES-02`, supply `--company-id`, `--movement` and `--index-year`
from the installed movement declaration. `Q-REGR-01` also requires
`--fact-id` from the screen's filing inputs. `Q-RATES-05` selects a
Page 520 member by `--company-id` and `--report-year`. `Q-RATES-07`
remains the screen registration preview. In Shadow and Live,
`Q-RATES-08 --registration-id fc_…` verifies a retained forecast receipt.

`log show` exposes `--limit`, `--as-of` and `--cursor` through help and robot docs.
The next page uses the first page's published anchor. Omit `--as-of` or
repeat that exact anchor on subsequent pages. On refusal 305 start
a fresh authorized read. An exact `--context` and `--batch` lookup excludes
paging and returns `batch_status`. A `no_visible_match` result leaves the
outcome uncertain. Repeating the write may duplicate it.

One flushed `FMT-ENV-1` terminal NDJSON line on stdout carrying the ten
hard-false flags. Human summaries and SLO-SUB-06 wall-clock microsecond timings appear
exclusively on stderr when `--human` or a TTY is active. Designed exits are
`0` and `2..=9` (never `1`).

Each Unix connection returns one object containing `exit`, `human` and
`envelope`, a bare LF and EOF. The client bounds the body at 1 MiB and
applies one deadline across reads. It checks the typed terminal against the
requested verb and checks explicit cuts on successful `anchor show` and
`anchor diff` calls. Pre-dispatch transport and unknown-verb refusals retain
their own identities. An incomplete, extra or mismatched reply after connection
produces 505 with exit 9. The client never retries a possibly committed write
or switches to an offline snapshot after dispatch.

`filing.get` discovery includes the complete typed source-record schema and the
existing scalar-row format. Source records expose exact integer strings,
independent accuracy declarations, nil/text/date variants, original provenance,
issuer vintage and the served storage cut. Restricted views have a distinct
bounded shape. `allow_older_cut` is explicit in discovery; current disclosure
rights remain independent of a historical `as_of` value.

`tariff cos run --cid <CID> --year <year> --rules p700-v1 --vintage
latest-at-cut [--as-of <anchor>]` computes from the owner's installed Page 700
input set at that exact served cut. Its embedded schema preserves all seven
canonical source-filing views, signed USD minor-unit strings, the computed and
filed totals, and their residual. The complete result is internal and
screen-only, with production and row-oracle qualification explicitly not
evaluated. Guarded missing-component refusals contain no fabricated amounts.
This command has no record effect or idempotency key; it takes no money inputs.

`fpline explain <id> [--as-of <anchor>]` follows a packet to its recorded
screen and lists the source FilingFact IDs for source-backed screens and packets.
The envelope anchor identifies the lookup cut. The separate `cut_anchor_id`
identifies the archived calculation's input cut. A filing ID resolves to its
verified capture and admission evidence under the reader's current permissions.
Older scalar filing IDs select their last revision at the served cut. Hidden
or future records produce the same missing-record response.

## Invariants

- Offline discovery reads no ambient files, session, wall clock, or network.
- `fpline-cli` depends only on `fpline-verbs` and `fpline-runtime` (never
  `fpline-service`).
- Malformed or uninstalled invocations exit `2` without echoing untrusted user
  arguments.
- Stopped-daemon calls exit `4` (`FPLINE-REF-542`) with a fix hint instead of
  guessing or returning partial data.

## Refusals

When human output is enabled, the final guidance on stderr is a read command
under `Fix` for the same configured session, or a disposition and reason code.
The CLI never executes it. Missing transport and uncertain writes carry
`await_outcome`. A retry of an uncertain write must reuse the original key and body.

- Exit `2`: usage / parser diagnostics (`faceplate.diagnostic`).
- Exit `4`: `FPLINE-REF-542` when `fplined` is down (§39.11 F1).
- Exit `5`: local I/O or embedded catalog corruption.
- Exit `9`: `FPLINE-REF-505` if daemon socket drops mid-reply (status unknown).
- All domain/auth/conflict exits (`3`, `4`, `6`, `7`, `8`, `9`) pass through
  verbatim from `fplined`'s terminal envelope.

## Determinism class

`Exact` on offline build snapshots; daemon replies preserve the anchor and
determinism class reported by `fplined`.

## Evidence class of outputs

CLI transport and discovery wrapper; carries `FMT-ENV-1` hard-false flags.

## Validity domain

M0 BuildProfiles `m0` and `m0-kill-fsql` (feature `m0`), offline public build
metadata, and local Unix-socket `fplined` RPCs.

## Oracles

`tests/offline.rs` (embedded lock rows, digest, schema, discovery, negative
argument non-echo) and `tests/daemon_f1.rs` (stopped-daemon exit 4 across
reads/writes and stale F1 Public snapshot serving).

## Forecast membership (BD-965)

`forecast real-lane evaluate --registration-ids-json '["fc_0123456789abcdef"]'`
accepts an optional `--as-of` anchor. The private read accepts 1 to 128 IDs
and reports the exact eligible set within the selected world. Duplicate IDs
count once. This mode rejects schedules, cards and caller-supplied evidence.
In schedule mode, `timing_candidate` describes the claimed time only.
Use `forecast show <id> --verify` to check an individual resolution.

## Gym approvals (BD-149)

Use the authenticated simulation gateway and the world alias from the
admitted episode. The contract fixture supplies a scope, subject and
month. Keep the original business key through delivery.

```text
fpline effect prepare recontract --body BODY_JSON --key KEY_G0
fpline effect list --awaiting-release --family recontract
fpline effect status KEY_G0
fpline effect prepare recontract --body BODY_JSON --supersede KEY_G0 --review-answers ANSWERS_JSON --key KEY_G1
fpline effect status KEY_G1
fpline effect reconcile KEY_G1 --key REPAIR_G0
```

A renewal body carries `choice` equal to `renew`, integer `months`,
`recipient` and `purpose`. A turnback has zero months. An answer names
each open question and its evidence digest. A successor keeps the same
workflow and advances exactly one generation. When delivery is uncertain,
use the repair command from the current status. Repeat that repair key
to recover its outcome. The actor sees the simulated action only from
release onward. Every D-02 flag stays false.

The gateway admits the registered synthetic window. The billing daemon
retains its own authorized bill and true-up docket. Neither path sends
instructions to a real operator.

## Known gaps

Reference-host SLO-SUB-06 qualification belongs to `BD-282`; full abnormal
transport matrix (`KA-SUB-18`) belongs to `BD-183`.
