# fpline-service (`fplined`)

- **Authoring bead:** `BD-046` (`fpl-bd-046-k82`)
- **Earliest consuming bead:** `BD-047` (`fpl-bd-047-rdx`)

`fpline replay verify --anchor <id>` authenticates an operator session and
checks the committed frame prefix on disk, whole-cut context heads, causal
references and ledger state roots. It replays the scalar filing projection from
verified source CAS. A matched serving cut returns its projection digest.
If the derived index has drifted, doctor gates reads with 541 and supplies the
replay command. Replay restores the configured backend after its reconstructed
digest matches the original seal. A verification failure returns 614. Historical
cuts report `historical_reconstruction` because previous anchor archives contain
ledger roots and omit historical projection seals. Replaying a historical cut
preserves the serving index. Replay verifies the CAS inputs of this projection.

## Purpose

Ship the Layer-H `fplined` service binary with roles `daemon` (local Unix
domain socket, zero TCP listeners, zero outbound network I/O) and `harvester`
(sole outbound fetch role), integrating the Layer-R Trench (`fpline-runtime`,
`fpline-object`, `fpline-ledger`, `fpline-projection`), server-issued session
credentials, durable authorize-before-dedup idempotency, `doctor`, `log verify`,
paged `log show`, lane-scoped `anchor show`, `anchor diff`, reviewed
`repair prepare` / `repair run`, `cert show`, `explain`, `packet prepare`,
F1 Public snapshot export, and (under feature `m0`) wired domain verbs
`tariff ceiling`, `ratebase pct`, `ratebase kahn`, `forecast register` /
`forecast show` / `forecast resolve` (with private `0o600` reveal vault), and
`crosswalk normalize`.

The daemon publishes `public-snapshot.json` in the data directory when it
starts serving and after a request advances the published anchor. It closes
the connection before refreshing this derived file. Refresh failures go to
stderr and leave the request outcome unchanged. The operator command
`snapshot export-public` uses the same publisher and returns the file path
and BLAKE3 digest or refusal 542 on a publication failure. Only a retained
anchor ID, the Public lane, a stale marker and the projection backend enter
the export. The publisher refuses to replace an unrecognized file.

## Synthetic approval window (BD-149)

Only the `role-scorer` binary opens the private BD-148 state. An optional
`approval.json` pairs a zero-based `run` with a `roster` in the format of
`fixtures/gym/approval/reviewers.json`. Its canonical digest must equal
the registered ensemble commitment. The owner supplies a private
`approvals/` directory alongside `draws/` and `journal/`. A partial
installation fails closed. Without these additions the host continues
to serve custody alone.

The actor's kernel UID selects the registered principal. Each accepted
operation replays the previous authenticated cuts and appends one cut
under the custody writer lock. A cut binds the episode, world, prior
root, request, public projection and simulated consequences. The private
TruthWorld applies a contract decision for one scope, subject and month.
Only applied payloads enter that transition. A dropped acknowledgement
leaves the intent available for lookup after restart. No external
dispatch occurs.

The scorer owner alone advances review time, records trusted reads and
witness changes, and reads the episode log root. Closing must cite the
current root. The gateway accepts only the actor projection. It evaluates
`effect.check` on its last visible snapshot without contacting the scorer,
advancing the clock, queuing a review or disclosing a reviewer.

`e2e_bd_149_worlds` uses the separated Linux users and gateway binaries
from the BD-148 lab. It selects the `--approvals` branch of
`tests/e2e/bd149_worlds_automaton.sh`. The original branch continues
to check billing and withdrawal. The scorer test covers synthetic cases
only. Its receipt cannot certify the integrated BD-331 world, the
cross-mode gate or a human evaluation.

## GTN archive replay and collection order (BD-068)

An operator with public and operator read access can run
`fpline gate run KA-DATA-10` on an M0 daemon. With no evidence, the
disposition is `unavailable`, both conditional GTN consumers report
`NOT-RUN` and the request count is zero. The command never contacts a
publisher, issues a plan, registers a gate or supplies operational input.
The live probe stays `NOT-RUN` even when a historical replay succeeds.

To examine an export, add `--archive-history <file> <blake3>` to daemon
startup. Use the independently retained digest of the exact file. The
daemon checks it, binds the active world and keeps one read-only result
until restart. Check a repeat with
`fpline gate run KA-DATA-10 --expected-digest <evaluation_digest>`.
A changed result returns 614. Live mode refuses this command.

The executable [example](../../tests/e2e/bd068_gtn_backfill.py) creates
synthetic pages. Version 1 accepts a bounded owner export of GTN Historical
OAC. The original publisher responses from November 2026 are required for
the historical golden. An export alone cannot establish their authenticity.

* The UTF-8 JSON file is at most 1 MiB. Use `schema=fpline.archive-history/1`,
  `world`, `anchor`, `source=ebb.gtn`, `dataset=ebb.oac`, inclusive ISO gas
  days `first` and `last`, Unix seconds `evaluated_at` and `valid_from`, and
  the original `terms_digest`. Supply `odr` with `approval_receipt`, and
  `revoked_at` with `revocation_receipt`. Use null for both members of
  absent pairs. `previous_probe` is a digest or null. The owner supplies
  the permission history, request inventory and original anchor.
* Each `expected` entry names a `gas_day` and independent `locations` and
  `cycles` arrays. A response cannot define its own denominator. Version 1
  expects one posting per point and cycle per batch. Distinct singleton
  batches retain different posting vintages.
* Each entry in `pages` carries `request` and `batch` digests, `first`,
  `last`, a zero-based row `offset`, `requested_at`, `observed_at`, HTTP
  `status`, Boolean `admitted`, and `sha256` of the exact UTF-8 `body` string.
  A batch covers one or two consecutive gas days. Its JSON body contains
  `total`, `unit=MMBtu` and `rows`. Each row has GTN `tsp=006912885`,
  string `location`, `gas_day`, `cycle`, UTC `posted_at` and exact integer
  `design`, `operating`, `scheduled` and `oac` tokens. Each emitted posting
  keeps its page hash and JSON pointer. The schedule is a reported quantity.
* Use `catalogue=[]` or include bounded questions with `gas_day`, `first`,
  `last`, `witness` digest and `class` of `purchasable`,
  `independently_archived` or `absent`. Outside the evidenced interval the
  answer is unknown. No catalogue answer admits purchased bytes.

Append the missing original pages and replay to resume. Repeated delivery
of the same request has no effect. A distinct retry costs one request and
its body bytes. A gap retains the first missing offset. A successful two-day
comparison needs both complete singletons and the same keys, quantities
and vintages in the range. It establishes at most two days. Request and
duration estimates are lower bounds before paging, retries, narrower terms
or further forward demand. The first observed day never proves a floor.

Under the existing source-policy lock, `GovernedCaptureStore::prepare_archive`
selects from the service owner's admitted queue by proven expiry, then
Alliance, Viking, GTN and NBPL. The owner supplies the schedule and expiry
receipts. The store returns expired and budget-deferred IDs alongside any
durable dispatch. The shared pipeline counter reserves the last 20 of 60
requests for forward work. Earlier forward requests also count toward
the first 40. The caller persists original bytes with the ordinary response
path and reconciles pending requests before retrying. Queue selection gives
no network authority.

## Offline EBB archive health (BD-071)

On an M0 daemon, an operator with public and operator read access can run
`fpline gate run GATE-DATA-04`. Without evidence it returns `pending`,
`basis=no_evidence`, no observation time, and zero observed counts. This
command never visits a source, grants permission, or registers a gate record.
Live mode refuses gate runs. The current customer index is a separate lane.

For a replay, add `--archive-monitor <file> <blake3>` to daemon startup.
Supply the 64 lowercase hex characters from independent custody of the exact
file. The daemon checks the pin once, binds the world, and keeps the result
in memory. A restart without this option returns to the empty state.
Use `fpline gate run GATE-DATA-04 --expected-digest <evaluation_digest>`
to check a result. A mismatch returns 614. The input digest covers the source
bytes. The monitor digest canonicalizes calendar order and admitted evidence.
The evaluation digest also covers the input pin, installed source catalog
digest and recorded request outcomes.

The offline owner supplies one JSON object of at most 1 MiB. Unknown, duplicate
and missing fields are invalid. Use integer Unix seconds and lowercase hex
digests. The executable example is `fixture()` in
[`bd071_archive_monitor.py`](../../tests/e2e/bd071_archive_monitor.py).
Its inputs are synthetic.

* Set `schema` to `fpline.archive-monitor/1`. Supply `world`, `window_start`,
  `evaluated_at`, `admitted_monitor_days`, `calendar` and `requests`.
  The UTC date of `window_start` must match the first calendar gas day.
* Each calendar row has `pipeline` (ebb.alliance, ebb.viking, ebb.gtn or
  ebb.nbpl), `dataset`, ISO `gas_day`, `cycle_or_window`, `schema_digest`
  and a Boolean `transactional`. Provide contiguous dates for one window.
  Use only archive feeds listed on that pipeline's installed source card,
  as in the OPEN-EBB-HARVEST decision packet. The separate `ebb.ioc` customer
  index and `sys.gas.*` service feeds are excluded.
* Each request has `request_digest`, `pipeline`, `dataset`, `requested_at`,
  `odr` (decision ID or null), Boolean `approved`, `kind` (snapshot or
  retention_probe), and `result`. A null result records a request without
  admission. Exact duplicate requests count once. Conflicting IDs fail.
* A result has `observed_at`, Boolean `active` at admission, and a distinct
  `receipt_digest`. Snapshot results also have `gas_day`, `cycle_or_window`,
  `status` (complete, partial, unsupported, outage or revoked), `raw_sha256`,
  `original_vintage` (ISO date or UTC timestamp) and `schema_digest`.
  The same raw response may support several independently identified slots.

The owner supplies the scoped period, expected calendar and historical
permission observations. The evaluator cannot authenticate the supplied
permission history or discover omitted requests. The inclusive period runs
from `window_start` through `evaluated_at`. Count requests by `requested_at`
and admissions by `observed_at`. Only approved retention probes with a
result can have earlier requests. Earlier admitted probes count separately
as `prior_probe_receipts` and still establish freshness.
The 30-day comparison requires both the admitted clock and 30 distinct
calendar dates. Coverage uses complete slots, with a 99% minimum, zero
missed transactional windows and a probe no older than 35 days per pair.
Denied operations raise a 340 alarm even during a partial window. Read
`status` and `alarms` in the response. Exit zero indicates that computation
completed. This optional diagnostic and the separate HTML parser smoke are
outside milestone acceptance.

## Installed capture verification (BD-041)

`oracle.verify` requires `OperatorRead` and reads only the existing
`oracles/` store under the service data directory. The operator installs a
complete, closed Coupon store there, including its `.oracle.lock`, CAS
directories and `oracles.fpln`. The request accepts `oracle_id`, an optional
positive `oracle_version` and an optional `expected_digest` of the capture
record. Verification checks both payloads under a shared lock and returns
metadata only. A missing version is a domain refusal, a busy writer returns
a conflict and an unverifiable store or pin returns `ReplayMismatch`.
This read has no ledger anchor and creates no gate witness.

## Annual filings from FERC's own files (BD-055)

`filing.ingest` with `record_kind=xbrl_instance` and only the filing,
`company_id` (the FERC identifier, such as `C010477`) and `report_year` reads
Page 700 of a Form 6 or Page 520, the gas account, of a Form 2. The filing
itself says which form it is. It is read with the taxonomy FERC published for
that form and year; years 2021 to 2025 are covered. The operator unpacks that
taxonomy, with the standard schemas it imports, anywhere under
`taxonomies/form6-<version>/` or `taxonomies/form2-<version>/` in the data
directory. Documents are recognised by SHA-256, so names and folders do not
matter, links are not followed, and a missing or altered document is refused
by its address. Lines the filer left out are absent, never zero, and
`require_complete=true` refuses them. A line that was filed but cannot be used,
for example in the wrong unit, stores nothing and gives its reason under
`unusable`. Where the filer types a name, such as the pipeline system or what an
itemized entry is for, the stored fact and the reply keep it under `members`.
Amounts are stored to six decimals. A finer one is rounded, half to even, if the
filer's `decimals` claims no finer accuracy, and the filed text is kept under
`rounded_from`; if it does claim more, the filing is refused with 101.

Column (c) of Page 700 repeats the year before. Those amounts are stored under
schedule `700(c)`, with the report year of the filing that gave them, so they
never replace or mix with what the company filed for that year. The reply lists
them under `year_before`. One that cannot be stored is listed there with its
reason and does not stop the filing.

The filing travels inside the request as `raw_xbrl`, which must fit the 1 MiB
RPC limit, or waits in the data directory. For a waiting file the operator sends
`staged_xbrl_sha256` with an idempotency key, on a Unix m0 Shadow or Live node
and with both FilingWrite and OperatorRead. Only
`ops/filings/<lowercase-sha256>.xbrl` is read, under the ownership, permission
and link rules of a staged eCollection feed, up to the size the decoder accepts,
and only if its bytes match that name.

Other forms and schedules still need `concept_map_toml`, `taxonomy_package` and
`request`, and so does `admission_context`, because the admitted record holds
its own taxonomy for replay.

## Adding up stored Page 700 filings (BD-074)

`ratebase.screen` with `recipe=page700`, `year` and `company_id` adds lines 1
to 4, 7c and 8 of the stored filing and takes away filed line 9. It reads the
amounts `filing.ingest` stored, at `as_of` or the current cut, and nothing is
typed in. A blank line is refused with 270 and named; it is never read as zero.
Sums are exact. Amounts are shown in cents, half to even, and
`rounded_to_cents` says when a stored amount was finer than that.

Without `company_id` the reply covers every company with stored Page 700
amounts for the year. Those that do not add up within one dollar come first,
largest difference first, then those with a blank line. The counts span the
whole year; `limit` and `row_offset` page the rows, and a later page must repeat
the first reply's anchor as `as_of`. A company that filed again counts once, by
the filing stored last, and the reply for one company lists its other stored
filings. A filing with no Page 700 amounts at all stores nothing, so it is in
neither count.

Line 10, revenue, is shown as filed. The reply makes no comparison of revenue
with cost, which needs the rate basis and stays with `rev_cos`. Every reply is
`screen-only`. Amounts typed in as `line1_cents` to `line9_cents` are still
accepted and take precedence.

## What a company's next filing changed (BD-074)

`ratebase.screen` with `recipe=page700_restated`, `year` and `company_id` sets
each Page 700 line the company filed for `year` beside column (c) of its filing
for the year after. `change` is the second less the first, exact to six
decimals. A line that only one of them gives has a null on the other side and no
change. A line counts as changed when it differs by more than one dollar, barrel
or barrel-mile, because filers round. Without a stored filing for either year,
or without a line in common, the reply is refused with 270 and says which.

Without `company_id` the reply lists the companies with a changed line and only
those lines, largest change in cost of service first, then largest change in any
dollar line. `compared` and `line_counts` give the denominators. Companies that
filed the year but not yet the next are counted in `without_next_filing`. When a
company filed a year more than once, the filing stored last is used. Paging works
as for Page 700.

The reply shows that two filings differ. It does not say why, or which is right.
Every other screen keeps using what was filed for the year.

## Comparing stored gas accounts (BD-055, BD-083)

`ratebase.screen` with `recipe=page520` and `year` compares, for each pipeline
system, gas received (Page 520 line 16) with gas delivered and line 32 (lines 30
and 32), and the same sum with filed line 34. It uses the census rule of BD-083:
within 1 Dth or one millionth of the receipts. It reads the amounts
`filing.ingest` stored, at `as_of` or the current cut. A blank line leaves its
comparison null and is never read as zero; `blank_totals` names it. Line 32 is
shown as filed and is not described as a measured loss or as a balancing entry.

With `company_id` the reply gives every line the company filed for each of its
systems. Without it the reply covers every company with stored Page 520 amounts
for the year: accounts that do not match come first, largest difference first,
then those with a blank line, then the rest. Each count carries its own
denominator and spans the whole year. Paging and refiled years work as for
Page 700. Every reply is `screen-only`. It is not the KA-RB-04 census, which
fixes its population, vintages and evidence in advance.

## eCollection inventory (BD-052)

`filing.ingest` with `record_kind=ecollection_rss` takes one XML input and
an explicit `retrieved_at_unix_secs`. Inline `raw_rss` uses the normal RPC
limit. On Unix m0 Shadow and Live nodes the operator can instead send
`staged_rss_sha256` with an idempotency key. Both FilingWrite and OperatorRead
are required before deduplication. Only the daemon owner's regular, stable
`ops/ecollection/<lowercase-sha256>.xml` under the data directory is read.
The reader checks ownership and directory permissions, refuses links at the
staging components and file, and caps input at 16 MiB. It verifies the digest
before writing to CAS. No caller-provided filesystem path crosses the socket.

`ratebase.screen` with `recipe=ecollection_feed` revalidates retained XML
against its source, snapshot and inventory digests. The latest observed
evidence determines the displayed status and filters. Conflicting evidence
at the same latest instant is withheld and reported. Rows sort by filing ID
as text. A page contains up to 100 whole rows and may end sooner for wire
size. A continuation binds the principal, policy epoch, world, anchor,
selection and inventory fingerprint. Only the page size can change.
`form_counts` and gap counts cover the whole cut before filtering.
`filtered_submission_count` spans all pages. The response lists the first
32 coverage gaps, parse gaps and conflicting IDs of each kind.

File offsets are zero-based half-open ranges in `source_sha256`, at the
one-based RSS item `source_record`. The first capture of the selected
evidence owns the exact locators even if later captures repeat the same
item. `published_unix_secs` and `updated_unix_secs` are publisher claims.
`first_seen_unix_secs` and `last_seen_unix_secs` use capture times supplied
by the operator. A nonzero `legacy_capture_count` warns that older receipts
could have used the historical fallback time.

These inputs carry no harvester receipt or independently verified first
public disclosure. A link describes a file and grants no download permission.
Official inventory reconciliation and original document acquisition remain
separate. `complete_cohort` stays false and `require_complete` refuses with
270. The [CLI example](../fpline-cli/CONTRACT.md#inspect-an-ecollection-rss-capture-bd-052)
shows both input modes.

## Inputs

Unix-socket NDJSON requests bearing server-issued `SessionCredential`, peer UID,
audience, verb ID, JSON argument object, and optional canonical idempotency key.

The daemon allows five seconds by default to receive a complete LF-terminated
frame. Partial reads share one monotonic deadline. Expiry closes the connection
before dispatch. After dispatch, writing the entire reply has a fresh budget of
the same length. A lost reply can follow a committed write, so the caller must
reuse the original idempotency key on retry. The I/O limits do not measure
operation latency or qualify SLO-SUB-08.

### Record an M0 Ratebase verdict

Use one explicit input anchor and candidate commit throughout the run.
The nine blocking producers and the two separate reports are listed by
`fpline gate show GATE-RB-01` in `child_stages`. Register their CI receipts
on the same subject (`--subject M0`), scope, profile, anchor and commit.
The blocking receipts must cite retained CELL-SRC content with
`--input-digest`. The two spine producers must cover the same raw objects
in the same order.

```sh
fpline gate run GATE-RB-01 --cut "$cut" --commit "$commit"
fpline gate register --gate-id GATE-RB-01 --anchor "$cut" --commit "$commit" \
  --outcome "$disposition" --expected-digest "$verdict_digest" --key "$key"
fpline gate show "$record_id"
fpline gate run --from-record "$record_id" --expected-digest "$verdict_digest"
fpline gate check --gate-id GATE-RB-01 --commit "$commit"
```

Take `disposition` and `verdict_digest` from the compute response. For
`NOT-RUN`, add `--reason incomplete` to registration. Use a CI credential
and a fresh gate key per changed request. Retry the same body and key if
the reply is lost. Computation is unavailable in Live-advisory. The
read-only check remains available there.

One eligible blocking failure is enough to register `FAIL`. The response
names the failing receipts and the new record to cite in `stop_request`.
The lead owns the stop decision. A later passing measurement alone cannot
resume delivery. Each record retains its blocking children, report
attendance, downstream claim permissions and test log. Inspect an individual
record for the log bytes and any failure diagnostics. Replay uses the gate
and decision history at registration, while check considers later changes.
The composite validates registered evidence. It does not run the filing
oracles or certify that a controlled test capture represents an official filing.

### Check a Ratebase release candidate

For each Ratebase release candidate, the operator supplies
`--ratebase-issues <commit> <issues.jsonl>` when starting the M0 daemon. Use
the Beads export from that candidate and pin the exact same commit in
`gate run GATE-RB-05`. Each candidate can be installed once per boot. The
daemon reads at most 64 MiB per export and retains only the traversal result.
The operator is responsible for matching the supplied export to the commit.
The daemon does not authenticate the checkout or fetch tracker data.

Use `xtask check-closure --issues <issues.jsonl> --json` to check the export.
For a passing audit, pass `--closure-passed true --closure-count N` with its
count excluding BD-240. A count disagreement or forbidden path prevents
publication. Without the configured snapshot, a positive request stays
incomplete. Receipt encoding v2 binds the reachable graph digest alongside
the candidate cut. Reordering rows and editing unrelated issue notes do not
change the digest. Keep historical v1 receipts under their original digests.

## Outputs

One schema-valid `FMT-ENV-1` terminal `Envelope` + designed exit code (`0` or
`2..=9`, never `1`) per request. `doctor` returns `{id, status, evidence, fix}`
rows including active BuildProfile (`m0` vs `m0-kill-fsql`), projection backend
(`fsqlite` vs `segments-only`), and `OPEN-SUB-13` candidate-only durability.

## Invariants

- **Shared-UID principal isolation (§44.5):** caller-supplied principal fields
  are never trusted; every call authenticates a MAC'd server-issued credential.
  Bumping `policy_epoch` terminates older sessions immediately.
- **Transport identity (§44.5):** Unix requests authenticate against the
  connected process's kernel UID and the fixed `fplined` audience. The optional
  legacy wire UID is ignored. Bootstrap credentials bind the current process's
  effective UID, never the data directory owner. Credential lookup uses the
  already pinned runtime's safe Linux/macOS/BSD adapter and fails closed when
  unavailable; it adds no unstable feature or native dependency.
- **Authorize before dedup (§44.4):** authentication, role checks, and surface
  checks execute strictly before idempotency lookup or replay.
- **Record-time evidence (BD-026/BD-046):** service-owned filing, decision,
  screen, packet and forecast appends observe one trusted record clock before
  CAS or private-vault mutation and reuse that evidence for their published
  anchor. Clock failure or an observation earlier than any retained context
  head refuses before those writes. The default is the system wall clock with
  the shared conservative manual uncertainty; it claims no authenticated clock
  or publisher timing. An injected provider supplies explicit evidence for
  deployments and deterministic execution. A supplied owner-decision date is
  retained separately; its omission uses the same record observation.
  Reviewed repair observes before switching generations and checks the
  approved retained prefix. The resulting anchor reuses that observation;
  existing repair approval and recorded-loss restrictions still apply.
- **No unreviewed repair (§44.6):** `repair run` requires interactive-human
  surface (`309` on MCP/Agent), a matching prepared digest, and unchanged heads
  (`561` exit 6 on drift); old segment generations are retained and replays
  never switch generations twice.
- **F2 damage discipline (§39.11):** proven uncommitted F2(a) torn tails can be
  quarantined with bytes preserved; F2(b) and F2(c) never auto-repair.
- **No listener (`OPEN-SUB-12`):** Unix domain socket only; no TCP socket.
- **Filing evidence and cuts (BD-026):** startup replay, `filing.get`,
  `filing.query`, and `packet.prepare` require an explicit verified CAS root,
  byte equality with the committed payload, and matching fact identity.
  A batch cannot supply two revisions of the same fact. An allowed older-cut
  fallback pins values, vintages, refusals, and retry actions to the actually
  served cut; damage outside an earlier selected cut does not contaminate it.
- **Reader questions (BD-048)** validate every supplied slot before dispatch.
  The executor rejects a result or expected refusal served at a different anchor with
  561. At the first write it stops. Only registered, role-eligible actions
  appear in the envelope. Unavailable writes remain in `data.next_action`
  with their unmet precondition. No question reserves a key or appends data.
  The three suggestions in `world.show` bind the question ID and visible
  anchor for replay through `question.run`.
  Coverage includes pending declarations through the selected milestone.
  An active card leaves this list only when `gate.check` selects passing
  GATE-QST-01 evidence for its ID with the current questions registry digest
  among its inputs. A suite-wide result alone cannot establish card coverage.
- **EBB decision support (BD-067)** `fpline open show OPEN-EBB-HARVEST`
  includes `ebb_decision_packet` for OPEN-010 and its aliases. The pinned
  decision history keeps its existing access rules. The packet separately
  identifies the installed source catalogue by epoch and digest. Each
  pipeline lists its endpoint template, registered terms and robots reading,
  and the dataset and action pairs that require review. All pairs share
  the displayed host and pipeline limits. Every pair defaults to zero
  requests. The GTN OAC figures use the fixed §47.8 interval. The 30-day
  scenario requires proof of complete responses after approval.
  A resolved queue item alone authorizes no requests. The independently
  admitted `ebb.ioc` customer index cannot be substituted for an archive.
  OPEN-DATA-8, OPEN-DATA-9 and OPEN-DATA-10 still require separate decisions.
- **Source questions (BD-048)** `fpline question run Q-DATA-01 --feeds 48.6`
  lists the registered inputs to §48.6 and reads each source's terms at the
  latest anchor. A named feed such as `ferc.552` also works. Matching is exact.
  The run refuses an older cut, more than 64 matches, or a mismatch between
  the catalogue and the returned terms. `no_matching_sources` means the
  registry has no matching entry. `blocked` identifies a policy obstacle in
  at least one source. Even `requires_admission` leaves publication subject
  to a separate decision for the actual artifact, recipients and use.
- **Filing provenance (BD-048)** An operator can run
  `fpline question run Q-DATA-02 --fact-id "$FACT" --as-of "$ANCHOR"`.
  Use the extracted fact ID (`ff_` and 64 lowercase hex digits). Omit
  `--as-of` to pin the current anchor. The service verifies the source
  token and locator, then checks that the issuer revision, admission,
  source and retained objects agree with the vintage read. The answer
  includes the extraction coordinates and hashes without the source
  token or amount. Add `--cut-unix-secs SECONDS` to ask whether this
  fact was the latest known at that decision time. A missing or hidden
  chain (246), unavailable evidence (208) or unspecified vintage (221)
  yields an expected refusal in the step trace. A superseded fact (207)
  fails the command. None of these paths returns partial evidence.
- **Filing changes (BD-048)** Run
  `fpline question run Q-DATA-03 --subject C001060 --from "$START" --to "$END"`.
  Substitute an exact capture source key such as `ferc.ecollection` for
  the CID to follow a source. Omit `--to` to use the selected anchor.
  The read requires operator access and returns up to 32 visible admissions
  after the start through the end. Each entry in the `anchor.diff` step
  names the fact in `subject`, its issuer vintage, the original source
  key and SHA-256, and the FERC CID when present. Pass the fact ID to
  Q-DATA-02 at the same end anchor to inspect the extraction. Follow the
  returned `anchor.diff` action until `complete` is true. Empty pages make
  no claim about filings outside the current reader's access.
- **Boundary coverage (BD-048)** Run
  `fpline question run Q-DATA-04 --system main --company-id C001060 --year 2025 --as-of "$CUT"`.
  Only the installed system is required. The optional CID and case year
  disambiguate the deployment. The selected case sets the last complete
  reporting year. Read `steps[0].envelope.data.coverage` for the heat basis,
  adverse bound and all three years of annual and quarterly receipts ratios.
  A failed panel answers the question with nested refusal 254 and
  `answered_by_expected_refusal=true`. An unavailable or inaccessible panel
  still fails the question. Provisional coverage has `qualified=false`.
  No answer designates a system slot or changes the authority head.
- **Company identity (BD-048)** An operator can compare two identifiers with
  `fpline question run Q-DATA-06 --company-id C000101 --opid 47 --history-id HISTORY --policy-id POLICY --cut-unix-secs SECONDS --disclosure-use-file USE.json`.
  Supply an admitted history and policy and a typed `internal-crosswalk`
  disclosure use. The example identifiers are synthetic. Use `--as-of` to
  pin a ledger anchor and `--valid-at-unix-secs` to look up an earlier or
  later effective date. Valid time defaults to the decision time.
  The answer includes both joins, their confidence and the explanation for
  every selected link at the same cut. Only a completed pair can return
  `same_company`. Conflicting links (248) and confidence below 0.98 (210)
  give an explicit refusal answer. Missing or restricted evidence stops
  the run. The question accepts up to eight links per issuer and 768 KiB
  of combined step envelopes.
- **Ratebase questions (BD-096)** run the strict tariff check before the
  PCT calculation. A breach or missed decrease preserves the original
  refusal evidence. An undecidable screen or missing RateBasis join stops
  packet preparation. The provenance question follows only a fact used by
  the selected calculation. A Page 520 company and year restrict the returned
  evidence keys while the comparison and all denominators cover the entire
  frozen panel. Forecast receipt verification uses the retained log proof
  and the forecast reader's visibility rules. Timing verification alone
  does not establish a counted forecast outcome.
- **Paged operator logs (BD-045/046)** read the retained publication selected
  by `as_of` or the current anchor if omitted. Unknown or retired selections
  refuse with 561. A continuation binds the reader, role set,
  caller surface, world, policy epoch, context, cut and next visible position.
  Only page size can change. The context and anchor can be repeated or omitted. The daemon
  keeps 256 log positions independently of anchor diffs. After restart, eviction,
  scope mismatch or a retired cut, an operator receives 305 and a fresh
  `log.show` action without any information from the rejected cursor.
- **Paged filing evidence (BD-020/026/092):** `filing.query` returns at most
  100 rows (default 100) and limits the encoded row array to 768 KiB per page.
  Each row cites its CELL-FIL sequence and source CAS digest. Supply the same
  filters and aggregate choice with `next_cursor` as the next request's
  `cursor`. The authenticated cursor pins the principal, epoch, world, query,
  anchor and position in amount/ID order. The page size may change. Aggregates
  cover the complete filtered set at that cut. A single oversized row refuses
  with 201. A mismatched cursor refuses with 305.
- **Source-extracted discovery (BD-026/035/051/092):** `filing.query
  --source extracted` selects canonical `ff_` facts from the captured filing
  authority. It requires an exact `parser`, `parser_version`,
  `vintage_policy` (`as-originally-filed` or `latest-as-known-at`) and
  `decided_at_unix_secs`. The decision time cannot exceed the served anchor or
  current owner clock. Company, form, admitted schedule page, expanded XBRL
  concept and reporting-year filters select typed facts without flattening
  quantities, nil, withdrawn, money or text values into scalar amounts.
  The default operational read selects records available to the deciding principal.
  With `read_mode=historical-public`, the served anchor bounds retained evidence
  and the timestamp bounds the independently witnessed public release. A later
  acquisition can qualify only when the owner has admitted a publication
  witness for those exact bytes with its entire time interval inside the
  cutoff. Each reconstruction row includes the source hash, witness digest,
  supported publication interval and `reconstruction_sources`. Operational
  rows carry `decision_sources`. Rows are ordered by content-addressed fact ID; continuations bind the
  original cut, authenticated principal, owner reader scope, current policy,
  registry and selectors. Complete retained-scope permission is required before
  any source archive is opened: a hidden revision cannot revive an obsolete
  visible fact. A withheld scope returns no rows, counts or cursor. Amount
  filters and aggregates remain exclusive to `source=projection` (the default).
- **Forecast recovery (BD-038):** every committed forecast requires exactly one
  matching private opening. Resolution state comes from verified CELL-FCST
  records, with exact outcome bits, receipt variant and proof bytes, disclosure
  evidence, and void reason replayed against the committed digest and scores.
  Cached vault resolution flags are not authority. An indeterminate append
  retains its opening, returns `505`, and blocks fresh writes pending recovery.
- **Forecast review and corrections (BD-038):** `forecast.show` exposes the
  frozen registration, private opening, original resolution and ordered
  correction history only to its author or an authorized repair administrator,
  at the requested anchor. `forecast.resolve --correction` appends an evidenced
  `withheld` or `uncounted` disposition using an explicit same-world canonical
  `fc` key and the current proof digest as a predecessor witness. Every correction
  retains its evidence in CAS, extends the preceding proof, and preserves the
  original score. Restart and historical reads replay the chain; corrections
  cannot grant counted eligibility. Receipt authentication remains unverified.

## Refusals

After authentication and cut selection, dispatch renders the first eligible
read in the refusal's typed fixes. It checks the session roles and the complete
argument set, including the served cut and original fact ID on a vintage retry.
Commands never carry credentials, transport options, administrative options or
write keys. Without a callable read, human output gives a disposition and reason
code. The same role check removes ineligible read suggestions from both
`refusal.fix` and `next_actions`, including nested causes. The exit code and
evidence are preserved. Retrying still requires normal authentication.

- `305 WorldMismatch`, `306 RoleNotHeld`, `309 MintSurface` (exit 7)
- `540 ProjectionBehind`, `541 ProjectionRebuilding`, `542 WriterDegraded` (exit 4)
- `560 KeyConflict`, `561 StaleAnchor` (exit 6)
- `307 FlagAssertion`, `608 LateRegistration`, `617 ImproperScoringRule`, `618 BannedWording` (exit 7)

## Determinism class

`Exact` for ledger/projection/digest operations; `BitwisePortable` for framing
and anchor commitments.

## Evidence class of outputs

Service envelopes carry `FMT-ENV-1` hard-false flags and `OPEN-SUB-13`
candidate-only durability declarations pending `BD-109`.

## Validity domain

M0 BuildProfiles `m0` (`projection-fsqlite`) and `m0-kill-fsql`
(`projection-segments`), local Unix socket transport, and M0 contexts.

## Oracles

`tests/service_contract.rs` tests doctor checks, reviewed repair prepare/run
(including 309 MCP refusal, 561 stale head refusal, old-generation retention,
and idempotent replay), shared-UID principal isolation and policy-epoch
revocation, durable authorize-before-dedup idempotency (560 conflict + replay),
paged `log.show` cursor pinning under concurrent append + cursor-reuse refusal,
`cert.show` authorization, F1 Public snapshot export, restart projection and
forecast-vault replay, monotonic anchor numbering across restarts, `explain.id`
(including tombstone `381 -> 301`), `packet.prepare` wording enforcement, wired
M0 engines (`ratebase.pct`, `ratebase.kahn`, `forecast.register`/`resolve`,
`crosswalk.normalize`), and real Unix-socket client/server round-trips.

`tests/filing_get_cut.rs` covers missing/corrupt sources, payload and subject
binding, duplicate revisions, and earlier-cut isolation. The unit regression
in `filing_read.rs` installs a replayed older projection to exercise an actual
readiness fallback. `tests/forecast_recovery.rs` covers all supported forecast
laws, both receipt variants, voids, missing/altered/duplicate openings, cached
flag tampering, incomplete resolution evidence, and indeterminate-write reveal
retention. These regressions are not power-loss or external-proof qualification.

`tests/forecast_lifecycle.rs` covers private opening verification, immutable
scores, multiple corrections and historical cuts, current proof materialization
on retries, sidecar loss, revoked reviewer privileges, validation before any
CAS mutation, broken or duplicated correction chains, missing evidence, and
indeterminate-append recovery. CLI parser and discovery regressions cover the
same fields and keep private forecast reads off the F1 Public snapshot path.

`tests/socket_identity.rs` exercises the real Unix transport with a forged wire
UID, a credential bound to another UID, omitted legacy identity metadata,
audience substitution and malformed fields. Denials leave `CELL-FIL` unchanged
and expose no anchor or protected data. Runtime regression
`credential_lookup_preserves_blocking_socket_reads` checks that the adapter
restores blocking mode before the service reads its request. These tests require
execution through the repository's existing remote verification path.

`tests/record_time.rs` covers a single advancing clock observation per write,
preserved source and uncertainty in durable batches and anchors, byte-for-byte
durable state on failed or backward clocks, the cross-context time floor,
restart and idempotent replay with an unavailable clock, independent legal
decision dates, and refusal before a reviewed repair switches generations
when the clock is unavailable or precedes a retained head. These newly authored
Rust tests require remote execution.

## Private forecast membership (BD-965)

The `registration_ids` mode of `forecast.real_lane.evaluate` reopens each
commitment at one retained cut and applies current access checks. A missing or
unauthorized registration prevents a partial reply. Registration replay
reconstructs the prepared identity from the ledger and verified CAS bytes.
Neither the cache nor a protocol disposition grants scoring eligibility.

The `counted`, `excluded`, `pending` and `nowcast` totals partition the unique
requested IDs. `authenticated` overlaps these groups and includes timing-only
verification. `admissible` counts independently verified observed resolutions
with a counted or nowcast disposition. Only the pre-period counted subset is
eligible for prospective scoring. Rows and eligible IDs use ascending ID order.
Each private route groups one frozen question and reports its first exclusion in
that order. The counts describe the submitted set within `world_scope`.
Shadow results supply no live evidence. This read confers no gate authority
and makes no claim of paired skill or complete cohort coverage.

## Known gaps

Reference-host SLO-SUB-08 (`<= 5 s`) qualification belongs to `BD-282`; full
multi-process key matrix belongs to `BD-281`; power-loss durability
qualification (`OPEN-SUB-13`) belongs to `BD-109`.

Older filing records without retained CAS evidence and older forecast resolution
records without complete replay operands fail closed; recovery requires the
original evidence. Forecast replay verifies internal consistency, not the
signature or trust chain of an external TSA or transparency-log receipt.

The bootstrap still uses private credential files. Replacing that delivery path
with OrgSpec-issued inherited socket credentials, including same-UID process
isolation, remains outstanding under §44.5; kernel UID verification alone does
not establish that property.

## Durable governed capture (partial BD-050)

`survey raw get <sha256>` and `survey provenance show <sha256>` accept the
64 hexadecimal digits of the source SHA-256, a `sha256:` prefix, or the
existing `raw_<16 hex digits>` identifier. Both verify the entire object
against its receipt at the retained `CELL-SRC` cut. Provenance omits body
bytes. Missing or broken chains refuse 246 and a conflicting
`--expected-sha256` refuses 247.

For large objects, start with `survey raw get <sha256> --limit 262144`.
Append the decoded `raw_hex` of each page in order. Repeat with the same
digest and limit, `--as-of <first reply anchor>` and
`--byte-offset <next_offset>` until `next_offset` is null. Each page reports
`page_bytes` and the full object's `bytes`. A short ID also needs
`--expected-sha256` for continuation. An unpaged result that exceeds the
wire limit refuses 201 without truncation.

Manual intake requires a human harvester, a canonical HTTP(S) locator and
resolved terms. A caller's keyless declaration cannot override a keyed,
walled or private source card. At a registered host the named source must
match that host and have valid terms. These checks also apply when reading
earlier manual registrations. Independent manual comparisons at other
hosts remain manual evidence and do not count as governed coverage.

Staging with `survey source harvest --key` binds the canonical `harvest`
key to the principal, world and request. An identical retry returns
`already_prepared` and the original staging data without creating another
plan. A changed request refuses 560. A staging receipt proves queueing only.
The worker evaluates current authority at dispatch. Direct socket clients
retrying a request ID also check the pending and archived plan bytes.
Both staging and status can change durable state, so both refuse Gym (305)
and MCP or agent callers (309).

Eligible manual registrations retain public read access. Under `m0`, reading a
local loopback capture also requires operator or harvester access and a
current, identical grant in the local shadow world, even at an earlier cut.
Changing the grant refuses 344. The daemon verifies the raw object before
committing a new capture from the outbox. Replay checks the per-request
binding against the entire committed payload. Older route-only bindings
still suppress repeat requests and do not authorize reads. Live governed
captures retain the separate source and disclosure checks described below.

Under `m0`, `harvest_store::GovernedCaptureStore` composes actual admitted
`HarvestPlan` requests, the shared host governor, CAS and `CELL-SRC`. It borrows
the authority owner's existing ledger and CAS rather than opening a second
writer. The caller supplies the authenticated owner scope, current source and
disclosure policy snapshots, viewer and explicit record-time evidence, and
serializes policy changes with these operations.

`ServiceNode::with_governed_capture` exposes the shared-store operation to a
Shadow or Live harvester owner. It derives the world and writer binding from
the node, reconciles the supervisor after the operation, and publishes the
current source head even when a subsequent step returns an error. Its anchor
uses the committed source batch's supplied time evidence. The daemon role
cannot use this owner entry point.

`prepare` durably records the spent reservation and governor checkpoints before
returning a transport handoff. `finish_response` and `finish_failure` preserve
the exact observation and publish one authority batch before installing new
in-memory state. Accepted raw bytes retain their SHA-256, CAS identity, request,
source bindings, permissions, labels and retrieval time. Refused, partial,
unchanged and HTTP 304 responses do not create a new raw capture. Indeterminate
publication stops the adapter until the existing stores are reopened.

`recover` scans all capture records, refuses a different owner or governor
configuration, verifies CAS evidence, replays each actual reserve/complete
transition and compares its checkpoint bytes. Pending attempts remain spent;
reopening never returns them as new dispatches. Exact repeated observations
return their committed receipt, and changed observations conflict. Retries and
redirects require the actual completed predecessor and matching endpoint.

`read_raw` selects one exact `RawHandle`, even when several captures share the
same bytes. It requires a fresh `ReplayOpen` admission for the same source
bindings and complete transitive rights manifest. Current Artifact permissions
must cover the actual content digest for every source; retained labels still
apply. Conditional-validator restoration uses the same current replay check
and verifies the original committed capture. `record_policy_fence` durably
prevents rollback to an older or conflicting policy epoch.

`tests/harvest_store.rs` composes real source admission, governor, CAS and ledger
implementations with synthetic source-policy inputs. It exercises accepted and
conditional capture across restart, spent pending reservations, uncertain
responses, retries, idempotent completions, policy fences and current replay
rights, distinct provenance for identical bytes, missing retained objects,
inconsistent confidentiality metadata, failed publication and the existing-node
owner entry point. These tests supply no live transport or native durability
qualification.

This is a storage-owner API, not a live HTTP harvester command. Trusted policy
loading, transport/session integration, publisher-time evidence, FilingAct
construction, complete collection coverage and native durability qualification
remain with their existing owners. Raw capture receipts grant none of those
properties.

### Retained captures, RSS handoff and document work

`read_raw_at` and the eCollection RSS handoffs derive source admission from the
verified original CELL-SRC raw delta, including its ordinal and supported commit
time. HTTP 304 responses retain that original admission. Current replay rights
and the exact retained cut are checked before the parser receives any bytes.

A capture acquired under a prospective artifact identity can use
`SourceRequest::replay_material` with explicit current grants for its actual
SHA-256. `read_material` requires the source and disclosure policy pins in a
retained source event, preserves every original binding and restriction, and
provides the canonical material audit and policy ContextRef for a subsequent
CELL-FIL ingestion. It creates no grant and supplies no publication timestamp.

`select_document_work` groups repeated RSS descriptors by document task,
chooses the earliest retained observation, preserves a committed plan, and
returns its pending, completed or reconciled latest attempt. Reconciled work
retains the termination receipt and requires a new retry ordinal after backoff.
If the retained plan was
omitted, the caller must reload it; a newer poll cannot replace its provenance
or silently redispatch an uncertain request. The synthetic integration cases
exercise real capture, CAS, ledger, parser and restart paths. These APIs do not
supply HTTP transport, automatic scheduling or complete collection coverage.

### Recovery of interrupted acquisition

`reconcile_terminated` completes the budget transition for a retained pending request or uncertain response only after the source owner supplies evidence that the finite transport invocation actually returned, exited or was reaped. A restart, elapsed deadline or missing response alone cannot release the reservation. The handoff binds the exact request, committed reservation, invocation identity, start/deadline/end times and 1–65,536 bytes of retained termination evidence. The invocation window is bounded to one hour; the owner still authenticates the external execution evidence.

Reconciliation appends a separate durable event and preserves the original reservation and any uncertain response. It admits no raw bytes, advances no data coverage and refunds no budget. The actual governor applies deterministic failure backoff and pause rules. Replaying the original request returns `PrepareOutcome::Reconciled`; only the next freshly admitted retry ordinal for the same endpoint can dispatch after the backoff. A reconciled request rejects later transport completions, changed termination evidence conflicts, and one ended invocation cannot settle a second request.

Current source and disclosure permissions are checked before reconciliation diagnostics. Stronger retained labels remain effective on replay and retries. Recovery verifies termination CAS evidence, causal references and before/after checkpoints, then independently reproduces the governor transition. Supplied record-time evidence must follow every retained context head before source mutations write any CAS bytes.

`tests/harvest_recovery.rs` supplies seven synthetic integration cases using the real governor, CAS and ledger for crash/restart recovery, malformed responses, spent-token retention, retry backoff, invocation reuse, current rights and retained labels, evidence conflict/corruption and global record-time preflight. These authored tests do not establish live HTTP behavior or an executed Rust/gate result.

## Durable extracted filings (partial BD-026/035/051/055)

Under `m0`, `ServiceNode::admit_extracted_filing` connects an actual
`AdmittedExtraction` and its `FilingAct` to CAS and `CELL-FIL`. It requires the
authenticated Harvester owner, FilingWrite capability, exact decider scope,
current trusted disclosure context, original successful raw capture, and a
separately retained availability witness. The raw SHA-256, source receipt,
extractor provenance, immutable fact and act identities, and explicit issuer
or parser predecessors must agree before any write. A captured response never
supplies a missing publication or decider-availability time.

The owner retains canonical fact and act archives plus a `filing.admitted`
authority event with exact causal references and authenticated whole-record
disclosure headers. Current permissions for both captures and both intrinsic
records are checked before CAS reads; restored records must match their
headers. Complete archive persistence additionally requires Artifact rights.
Fresh writes observe the trusted record clock once after authorization,
validation and idempotency lookup. Exact retries reuse the retained receipt
and can succeed with an unavailable new clock. Projection and anchor
reconciliation use actual committed evidence.

For `survey.vintage.get`, `input_basis = supplied_bundle` identifies a
caller-supplied series. Unanchored results have no served ledger anchor.
When a fact resolves at an explicit anchor the daemon returns
`verified_raw_source` after checking current access, the CAS manifest, the
source key and the exact CELL-SRC batch. The `kind` distinguishes manual
`raw.register` from governed `harvest.run`. Operational reads also check
the supported times of admission, raw registration and their causal
predecessors. A `complete_coverage` event can list excluded `period_key`
values in `missing_windows`. Those periods keep their prior validation
time. The digest covers the eligible series and its amendment paths.

For a retained filing, use
`fpline survey vintage get --fact-id "$FACT" --anchor "$ANCHOR"`.
This form returns `input_basis = retained_filing` and requires current
access even at an older anchor. It rejects supplied series options.
The default `exact_admission` identifies the issuer revision for that
specific fact, including an original later amended. With
`--cut-unix-secs SECONDS`, `operational_as_known_at` requires the
requested fact to win selection at that time. The decision cannot fall
after the anchor's earliest supported time.

A measured class K failure of KA-DATA-04 blocks both read modes with 614,
including older anchors. A subsequent measured pass must match the stage,
subject, scope and build profile. Request flags can add a refusal and cannot
clear a committed failure. Listing and comparing vintages remain available.

`ServiceNode::read_admitted_filing` resolves a retained anchor itself and
reconstructs the typed `FilingHistory` from verified authority and CAS evidence.
Operational eligibility requires the entire supported record-time interval
and every transitive causal dependency to precede or equal the decision cut.
An uncertain predecessor therefore cannot become knowable through a more
precisely timed successor. Issuer amendments and parser re-extractions remain
separate chains. HistoricalPublic is explicitly labelled reconstruction;
unknown availability, unordered amendments, missing vintage policy and
AsUsedBy without an admitted Order input manifest remain refusals.

Legacy `filing.fact` rows retain their existing behavior and never become
typed filing evidence. These methods are owner APIs; loading trusted policy,
qualifying external issuer/publication evidence and adding a live transport
command remain separate work. Current recovery conservatively requires rights
to every typed record in the requested decision scope and cut, so an unrelated
restricted record can hide another cell in that scope.

`tests/filing_store.rs` exercises the real XBRL decoder, extraction mapper,
governed source capture, CAS, ledger and typed selection across restart. It
covers old cuts, issuer amendments, parser corrections, absent publication
proof, denied scopes and sources, exact retries, unavailable fresh clocks,
private archive diagnostics and transitive clock uncertainty. Source policies
and issuer acts are synthetic fixtures; the tests require execution through
the repository's prescribed Rust runner.

### Reference gas days and cycles

`fpline time gasday show 2027-07-01 --calendar CAL-NAESB-CCT --cycle TIM`
uses the pinned America/Chicago clock. The reference day starts at 09:00
local time. The calendar and zone are optional. An uninstalled calendar
or zone refuses with 184. The built-in schedule remains a synthetic
reference pending independent tariff review.

Select TIM, EVE, ID1, ID2 or ID3 to see nomination, confirmation, scheduling
and flow-start instants in UTC. JSON `cycle_schedule` contains Unix seconds,
elapsed hours to flow start, the bumping rule and the digest of the local
cycle table. The timezone snapshot has its own digest. A nonintegral elapsed
hour count is null. The per-cycle `oac_schedule` has no D + 3 cutoff.
`--include-nonotice` adds that separate clock, including a typed unavailable
monthly revision when a governing business calendar is missing.

### Exact unit inspection

`units basis list` and `units conversion run` require PublicRead. The public
list contains declared symbols and cited constants. For example,
`fpline units conversion run --value 101.325 --from kPa --to psia` returns
the exact fraction. Unqualified Dth and MMBtu use the IT definition. Changing
gas or liquid volume units without named bases requires an explicit
`--same-base` acknowledgement. Gauge pressure requires atmospheric evidence
(183) and converting gas volume to energy requires a heating-value claim (181).

On an M0 daemon with an installed filing registry, a configured internal
reader with OperatorRead, current internal content entitlement and current
source rights can also run the following commands.

```sh
fpline units basis list --registered --kind std_gas_volume
fpline units basis list --tariff "$tariff_id"
fpline units conversion run --value 1000.000 --from Mcf --from-basis "$source_id" \
  --to '10^3m3' --to-basis "$target_id" --ideal
```

The tariff filter matches an exact source reference. Use `--basis` for one
installed ID. The registry supplies both symbols and definitions. An absent
selection refuses with 184. Incompatible bases refuse with 180. Only explicit
`--ideal` applies the absolute pressure and temperature ratios, and the water
basis must match. The result carries a `modelled_uncalibrated` evidence cap.
JSON includes the original decimal scale, cited factors, exact numerator and
denominator, and a decimal only when it terminates within 18 places.
Inspection leaves `rounding_rule` null and writes no quantity or claim.
A tariff reference alone establishes neither a calendar nor an entitlement.

### Typed filing RPCs and operational forecast inputs

The owner installs `FilingReadConfig` with the unit registry, current disclosure
policy, and a `FilingReader` for each permitted principal. Each reader names the
original `FilingDecisionScope`, purpose and internal typed-value use. RPC
arguments cannot appoint that decider, policy or source grant. Configuration
must be installed again after reopening; an installed policy cannot roll back
or change content within its epoch. Every read observes the current owner
clock independently of its historical knowledge cut.

`filing.get` resolves canonical content-addressed `ff_` identities from the
existing `filing.admitted` authority. It preserves exact values, raw tokens,
accuracy declarations, nil/text/date variants, issuer vintage, storage sequence,
physical source coordinates and mapping provenance. Fact, act, admission, raw
capture and availability-witness CAS identities are explicit. An exact archived
read does not claim that the record was the operationally selected vintage.
Missing, hidden and wrong-vintage targets cannot disclose sensitive CAS
diagnostics. Oversized views refuse as a whole. Legacy scalar ingestion reserves
the canonical extracted-ID namespace and retains its separate row format.

Source-backed `forecast.register` inputs additionally pass the actual
`FilingHistory` operational selection at the original input anchor, using
`LatestAsKnownAt` and the requested immutable identity. Unknown availability,
future admissions and superseded inputs cannot become operational inputs by
advancing the current disclosure clock. The commitment includes the selected
archives, raw and availability evidence, selection digest and material source
and revision commitments. These digests include proof identities as well as
CAS roots; they are not all object addresses.

Registration replay, `forecast.show`, `explain.id`, resolution and correction
recheck that complete selection under current source rights before exposing
private history or cached outcomes. An older forecast cut where the commitment
did not exist returns absence before inspecting its later inputs. Existing
conservative full-scope history disclosure remains in force. The synthetic RPC
integration tests cover restart, frozen cuts, revision selection, availability
uncertainty and current revocation; external timestamp authentication and
independent source qualification remain separate requirements.

### Atomic captured-instance admission

`ServiceNode::admit_captured_xbrl` requires the authenticated Harvester and
FilingWrite capabilities, Harvester process, original decider scope, opaque
retained `CapturedBytes`, pinned taxonomy and concept map, actual FilingAct and
explicit `FilingAvailabilityEvidence`. It parses and validates every observed
mapping cell before writing, then appends one canonical CELL-FIL sequence with
the existing admitted-filing rows and a bounded `filing.admitted.batch`
manifest. History admissions use their actual distinct delta ordinals. Blank
and nil observations and absent/uncollected coverage remain explicit.

Current permissions for the actual raw SHA-256 can enter only through the
retained source-owner material handoff and policy fence. Original captures,
availability witnesses and all inherited restrictions remain bound. Fresh
permission audits preserve semantic request identity while their complete
audit evidence stays in the durable record. A changed source, interpretation
or observed set conflicts with the existing whole-batch key. Exact retries
return the original receipts across restart.

The complete manifest, restored archives, history update and encoded ledger
frame are validated before CAS publication. Recovery verifies the complete
atomic bundle before rebuilding history. Existing single-fact record bytes
and selection semantics remain compatible; bulk ingestion supplies neither
publication qualification nor a claim of complete form coverage. The synthetic
batch tests cover restart, exact values and missing states, partial-failure
refusal, material-policy replay, authentication and backwards record time.

### Source-derived Page 700 computation

The authenticated `tariff.cos` compute handler consumes an owner-installed
`Page700InputSet` from the current filing read configuration. The owner supplies
the admitted seven-cell rules and exact canonical filing identifiers; RPC
callers select CID, year, rules version and a retained cut, with an explicit
`latest-at-cut` vintage policy. Input rows are pinned to that exact anchor,
CELL-FIL sequence and decision time. The service does not rebase a mapping or
accept caller-supplied amounts, filing records or source permissions.

One current owner-clock observation and disclosure context cover the complete
read. Mapping, blank-rule and internal restrictions precede source reads and
semantic diagnostics. Each configured identifier must yield the actual winning
operational filing selection at the frozen cut. Hidden or unavailable inputs
produce a generic refusal; a genuinely omitted component reaches the existing
COS engine's typed incomplete result only after disclosure succeeds.

The handler uses the shared `fpline_cos::cos` implementation and returns all
seven underlying filing views, exact signed USD components and residual, and
the full source and rule commitments. Results stay screen-only with no implied
production or row-oracle qualification. Computation performs no CAS or ledger
writes and creates no durable COS authority. Current owner configuration must
be installed again after restart, so an archived calculation cannot restore a
revoked permission.

### Filing material permissions after acquisition

`ServiceNode::admit_captured_filing` additionally accepts a `FilingMaterial`
containing opaque governed source and witness captures. Each capture must name
the exact raw handle and original completion in the write. When acquisition
used a prospective artifact identity, the owner must first use `read_material`
under explicit permission for the actual response SHA-256. The version-two
filing event retains both material audits, their original and actual source
restrictions, and the exact durable policy references alongside dispatch and
completion references. Current disclosure rights are checked independently
before any CAS diagnostic. Structural source verification streams and hashes
the raw object without collecting another complete payload.

The event cannot be recorded before its material permission check. Fresh
filing writes also reject a clock before the trusted current viewer time and
recheck rights at the actual record observation before creating CAS objects.
An expired grant therefore cannot authorize a write merely because validation
began earlier. These checks leave exact replay free of a new clock observation.

Version-one events preserve their original canonical bytes, input identities
and replay behavior. The material-aware API does not relabel an old admission
or upgrade its idempotency key in place. Added regressions cover unknown
response bytes, material-policy causal references, restart, hidden corrupt
policy evidence, mismatched source handoffs, legacy-key conflicts and grant
expiry between validation and the record clock. Source-owner qualification of
publication and delivery evidence remains separate from byte-specific rights.

Operational filing recovery also honors an earlier explicit `LatestAsKnownAt`
policy time inside a later query cut. Neither later record admissions nor their
CAS diagnostics enter that earlier information set, even when their declared
source availability predates it. A retained-cut/restart regression covers this
separate clock boundary.

## Durable weekly natural-gas storage history

Under `m0`, `ServiceNode::admit_wngsr` parses the exact accepted governed
`eia.bulk` capture from `https://ir.eia.gov/ngs/wngsr.csv` and commits a bounded
`eia.wngsr.admitted` event in CELL-FIL. It requires the authenticated Harvester
service, FilingWrite capability and original decider scope. The owner separately
supplies retained publication, issuer-order and delivery witnesses for those
exact bytes. The service supplies the actual sequence, record-time evidence and
whole anchor; callers cannot substitute parsed values or authority coordinates.

All four inputs preserve their original captures, actual-byte material audits,
current restrictions and causal policy references. Current typed and FreeText
permissions precede source, parser and CAS diagnostics. Fresh writes recheck
rights at the actual record clock. A failed or earlier clock causes no admitted
write; exact replay needs no new clock. Raw evidence remains retained when a
schema change refuses the candidate as a whole.

`read_wngsr_at` resolves a real retained anchor and rebuilds exact snapshots
from their source bytes. It supports `FirstRetained` and `LatestAsKnownAt`,
retains older weeks across rolling reports, preserves explicitly unavailable
values and refuses conflicting bytes at the same issuer order. The eligible
information set includes every supported causal record interval, the source
publication and original-decider delivery evidence. A newer anchor cannot
backdate a later admission. Retrieval, the CSV's civil release display and
service clocks never supply missing publication or delivery evidence.

`read_wngsr_changes_at` uses the same authenticated retained-anchor recovery
to return the publisher's explicit current-week net changes as a separate
guarded quantity. It preserves corrections to the original report, both
printed week boundaries, source locators, admission and first-retained evidence.
Rolling previous-week stocks and implied flow cannot substitute for a reported
change. Missing and annotated latest changes remain visible as such. The read
rechecks current material and text rights, retains every original causal bound,
and replays from the same durable captures after restart. It supplies the source
handoff for BD-324, not a prospective forecast or authenticated disclosure proof.

The existing 1 MiB source, 64 MiB history and 4,096-capture bounds apply before
admission. Recovery checks exact parser/snapshot identities and bounded event
CAS size. Fourteen synthetic integration regressions exercise the real parser,
source admission, CAS, ledger, restart, revisions, frozen cuts, clock uncertainty,
material permission revocation, schema drift, authentication and the separate
weekly-change handoff. They are
written but have not been executed in this environment. Source-owner evidence
qualification, automatic collection and freshness gates remain separate work.

## Durable source-bound Page 700 calculations

Under `m0`, `admit_page700_mapping` freezes seven Page 700 roles against an
actual governed ConceptMap capture and immutable admitted filing seeds. The
service verifies each seed's retained extraction rule, mapping SHA-256,
monetary column, physical concept/context and reporting convention. Seeds
supply identities and cells; subsequent calculations select actual values
from the retained filing authority. No request supplies a copied amount or
an invented admission sequence. Both single-fact and whole-instance atomic
filing admissions are supported.

`compute_page700_cos` resolves a retained anchor and explicit vintage policy,
checks every source and policy dependency at the effective knowledge time,
then uses the existing typed COS calculation. Its view preserves signed
components, exact USD minor units, the filed total, residual, source facts and
selection commitments. An earlier `LatestAsKnownAt` time also limits record
and capture eligibility. Missing or nil components remain structured 270
refusals; this profile has no blank-to-zero rule.

`record_page700_cos` requires exact Artifact permission for the complete
computed archive from every inherited source. Its authenticated owner writes
a bounded canonical archive and `cos.page700.result` receipt to CELL-SCR with
all material references. Fresh writes recheck grants at the actual record
clock. `read_page700_cos` and same-key replay reconstruct the original frozen
input cut and verify the entire archive after restart; later amendments cannot
rewrite a retained result. Guards for the full filing scope, mapping, original
captures and material handoffs precede CAS diagnostics.

The result remains internal and screen-only with production and row-oracle
qualification explicitly unevaluated. Retained legal RateBasis authority for
RevCOS is still required separately. These owner methods complement the
existing `tariff.cos` RPC; this change does not invent a deployment policy
loader or a source qualification. Ten synthetic integration regressions cover
signed totals, revisions, atomic extraction, missing values, mapping-role and
column mismatches, old cuts, uncertainty, exact archive grants, restart,
authentication and revocation. Rust execution is pending the required runner.

## Finite governed HTTPS execution

Under `m0`, `run_harvest_attempt` connects an authenticated Shadow or Live
harvester service owner to the existing source admissions and durable request
governor. It accepts only admitted public keyless GET requests within an
owner-approved HTTPS origin and client profile. A trusted policy resolver holds
its update lock across the current policy check, durable budget reservation and
actual dispatch. The service observes and supplies the record clocks.

The Linux transport pins a supported canonical curl executable by SHA-256,
BLAKE3, exact version and invocation profile. It retains the opened executable
inode through probing and execution so path replacement cannot substitute a
different executable. The probe exercises the actual options without a URL and
occurs before a fresh reservation. Commands clear ambient environment and
configuration, disable redirects and retries, request identity encoding, and
use explicit connection, overall, body and header bounds. The owner retains
every spawned process until its actual exit and bounded pipes are observed;
timeout alone never proves termination or refunds a spent request.

After a confirmed exit, a bounded `harvest.transport.execution` CELL-SRC record
binds the reservation, request and profile digests, real process identity and
termination, record clocks, output counts and hashes, transfer status, and known
cooldown. It retains no response body or raw headers. Response admission then
uses the existing capture store, including conditional 304 handling. Current
policy is resolved again at completion. Revocation still allows the owner to
account for its real attempt while hiding the resulting receipt and data.

Repeated or restarted attempts never launch another client, including a
version probe. A retained terminal execution can reconcile a spent pending
reservation only after a completely parsed response establishes its cooldown.
Malformed, truncated or overflowing headers leave termination accounting
conservative and the reservation pending. A clock outage after a known exit
keeps the same owned result for a later completion attempt. Original capture
labels and source grants across the complete recovered history are checked
from bounded ledger metadata before any source, event or execution CAS read.

The regression suite uses real curl subprocesses and bounded local HTTP
servers in test builds to exercise framing, limits, conditional requests,
restart, crash recovery, revocation, clocks and process ownership. It is not a
live-source or TLS qualification, and it has not been run in this environment.
This owner API supplies no deployment policy loader, automatic scheduler,
credentialed transport, native dependency attestation or publication evidence.

### Durable Page 700 mappings through tariff.cos

A service host that installs current filing policy can install `Page700MappingSelector` entries with `FilingReadConfig::with_page700_mappings`. Each entry names an actual mapping admission in `CELL-FIL`, its original decision scope, company, year and sender taint. It carries no monetary operand or replacement filing identity. Configuration rejects duplicate routing keys and overlap with the existing cut-specific `Page700InputSet` profile.

`tariff.cos` keeps its existing company/year/rules/anchor/vintage arguments. For a durable selector it calls the same verified source-bound preparation as `compute_page700_cos`, using the retained anchor's actual head and recorded decision time. The captured ConceptMap and admitted extraction provenance establish respondent and year; routing coordinates cannot relabel another company's result or expose its incomplete-component diagnostic. Later issuer amendments are selected at the new cut without installing new fact IDs. Old cuts remain reproducible.

The current reader, disclosure policy and owner clock are resolved once for the entire request. Mapping/source grants and sender taint protect values and missing-component diagnostics. Revocation applies to old cuts and after restart; the owner must reinstall current configuration when reopening. Advancing disclosure time cannot backdate a mapping whose supported record-time interval extends beyond the selected cut.

Successful replies retain exact component/source views and add `mapping_admission` (context, sequence and batch digest), `calculation_id`, `calculation_archive_digest`, and `result_recorded: false`. The archive digest matches the canonical body commitment returned by the durable owner API. This read performs no result append or CAS write; a digest is not a persisted receipt or an Artifact grant. Output stays internal and screen-only, with no production or row-oracle qualification. Wire arguments cannot supply mappings, source rights, amounts, sender taint or fact-ID overrides. The stock binary still requires an owner integration to install current filing policy and selectors; this path does not load them automatically from disk or trust request JSON.

`tests/filing_cos.rs` exercises the real decoder, governed material captures, mapping admission and RPC boundary on synthetic sources: exact signed arithmetic/provenance and archive agreement, partial amendments, old-cut/restart behavior, current denial before damaged evidence, routing mismatches with real nil components, authentication/configuration restrictions, supported-clock cuts and missing parser interpretations. Rust execution remains subject to the prescribed runner.

### Bounded, authorized anchor.diff pages

`anchor.diff` requires `PublicRead` or `OperatorRead`, a canonical retained `from`, and accepts an optional `to` (default `latest`), exact `subject`/`kind` filters, `limit` from 1 through 100 (default 100), and an opaque `cursor`. An omitted or latest target resolves once; a continuation keeps that exact target. Both cuts must still resolve to retained ledger heads in forward publication and context-head order. Stale or reversed cuts return refusal 561/exit 6 with an eligible refresh action.

The response echoes `from_anchor`/`to_anchor` and lane-scoped `from_cut`/`to_cut`. All twelve known context heads are keyed opaque commitments, including genesis commitments for absent contexts. Delta rows expose context, subject, kind and a keyed `record_ref` over the complete retained batch and delta ordinal. Raw sequence numbers and batch IDs are not returned. Epoch rows expose `registry_epoch`, `schema_epoch` or `policy_epoch` as their subject, `epoch` as their kind, and the recorded old/new epochs.

Entries follow anchor publication order. Each publication contributes its new batches in context, sequence and delta order, then its epoch changes. With the same permissions and filters, concatenate adjacent intervals directly to recover the full sequence. `delta_count` counts the current page. `seen_delta_count` and `counts` are cumulative visible-only values and become complete totals only at `complete: true`. Hidden records cannot consume a visible page limit or produce an empty incomplete page. Screen and packet subjects require current access to the original artifact.

Use `fpline anchor diff --from "$START" --to "$END" --kind filing.admitted` to
follow issuer revisions. Each entry gives the extracted fact ID in `subject`
and the issuer's `issuer_vintage`. Use the ID with Q-DATA-02 at the same end
anchor to inspect the source. The feed uses the filing reader's current
disclosure policy and verified archive scope. A missing or inaccessible
scope yields no filing rows. Empty results describe what the caller can see.
Companion archives and batch manifests never contribute entries or counts.
Generic `log.show` omits the guarded filing batches. A change to the
authorized filing set invalidates a pending continuation with refusal 305.

The selector `--kind CELL-SRC,CELL-FIL --subject "$KEY_OR_CID"` joins
each visible admission to its verified original capture. Selection by CID
uses the filing respondent. Selection by source uses the capture's source
key. The interval applies to the admission, so an earlier capture can
support a new fact. Standalone fetches, availability witnesses, retries
and source health events do not count as changes to a filing. This read
does not certify source freshness or schema compatibility.

A measured class K failure of GATE-DIFF-01 withholds diffs, including
historical and question reads, with refusal 614 until a measured pass
matches its stage, subject, scope and build profile.

Each page is bounded to 100 rows, 512 KiB of encoded entries, a 64 KiB cumulative count dictionary, and a 900 KiB complete envelope. Oversized rows or summaries refuse with code 201 instead of truncating. Continuations bind the exact cuts and digests, world, principal, role set, policy epoch, filters and ordering. Page size may change. The daemon retains at most 256 non-consuming continuation positions; restart, eviction or a changed scope returns refusal 305 and requires a fresh query. Typed continuation actions carry the actual ops route and exact cursor binding.

The implementation reads the authoritative suffix without rebuilding projections. Without a lane index, scanning hidden records can exceed a fixed-work budget; response-size limits do not establish a latency SLO or GATE-DIFF qualification. No bead closure or runtime test result is implied by this implementation.

## Owner filing deployment startup (BD-046 / BD-017 / BD-074)

The standalone `m0` daemon accepts `--filing-config <owner-json>`. It loads a
bounded, explicitly versioned owner bundle before opening service state, then
installs it under the ledger's process lock before issuing credentials or serving
the Unix socket. The bundle chooses the deployment world, canonical physical
bases and explicit unit assignments, complete current disclosure policy,
authenticated reader bindings, and references to admitted Page 700 mappings.
Version 2 additionally requires `return_mappings` for durable complete annual
return-population selectors; version 1 retains its existing fields and exact
authorization fingerprint. Both versions use the same owner-file startup path.
The full schema and a deny-all starting fixture are documented in
[`docs/filing-deployment-config.md`](../../docs/filing-deployment-config.md).

Configuration is owner input, not a wire authority claim. Unknown fields,
duplicate identities, foreign worlds, zero evidence digests, invalid intervals,
ambiguous unit bindings and incompatible selectors refuse. There are no defaults
for grants or readers and no caller-supplied clock. Grant expiry and revocation
remain current even when a filing read or calculation uses a retained old cut.
Loading a bundle admits no source, filing, mapping, calculated amount or
qualification evidence. The harvester role does not accept this read-only
deployment flag.

The owner file must be a bounded regular file owned by the service user without
group/other write access. Final symlinks refuse. Resolved directory ancestry must
be owner/root-controlled; root-owned sticky temporary directories are allowed.
The loader verifies the opened inode and a stable metadata snapshot across the
bounded read, and errors never echo configuration content.

A private durable owner fence binds the world, policy epoch and typed policy
digest, complete reader/selector authorization fingerprint, bases epoch and
canonical bases digest, and explicit-unit registry fingerprint. Policy and
registry floors advance independently. At the same policy epoch, changes to
readers or selectors refuse even when the typed disclosure policy is unchanged;
at the same bases epoch, changes to unit assignments refuse even when the bases
artifact is unchanged. The configured policy epoch is installed into session
issuance in constant time before any credential exists. Prior credentials cannot
reappear after a policy advance when the same deployment secret is reused.

Every configured restart requires its explicit bundle. A corrupt or unreadable
fence, a missing fence in an existing configuration directory, a rollback or
same-epoch change refuses before any credential or socket is created. Identical
retries re-establish file and directory flushes. A failed initial installation
that leaves an incomplete fence requires reviewed owner recovery; it is never
interpreted as permission to forget policy history.

Regression coverage is defined in `tests/filing_config.rs` and
`tests/filing_config_io.rs`: complete policy and basis decoding, real retained
filing reads under expiry/revocation, authorization fingerprints, secure file
loading, independent restart floors, incomplete fence recovery refusal, fixed-
secret credential invalidation, and actual binary startup/restart boundaries.
These fixtures are synthetic and carry no source or persistence qualification.

## Source-derived gas cross-schedule screens (BD-084 / BD-092)

`ratebase.screen` and `ratebase.screen.register` route
`cross-schedule-fuel` / `cross_schedule_fuel` to the shared typed fuel engine.
The request names a CID, year, retained anchor and explicit `latest-at-cut`
vintage. The owner installs `CrossScheduleInput` through
`FilingReadConfig::with_cross_schedule_inputs`; mapping and tolerance documents
and any additional explanatory evidence must be genuine retained captures.
Every declared operand is an unresolved filing selector. Actual operational
selections are reconstructed from the retained filing authority at each read.

The route supports station fuel against Page 520, annual values against direct
or compatible YTD-derived quarters, and the Page 518 reported peak diagnostic.
It preserves raw and adjusted sums, cited subtotals, exact rationals, selected
fact IDs, extraction provenance and comparison-level dispositions. An annual
remainder used as Q4 remains unsupported as independent evidence. The peak
diagnostic retains its fixed 365-day divisor and unsupported physical-capacity
inference. A case with governed CER gas captures can compare its three-year
reported daily energy panel with the filing receipts. A case without a matched
series returns `no_matched_series`.

### Gas boundary coverage (BD-059)

Run `fpline survey coverage show <system>` with operator access to a filing
deployment. Use the exact case system ID. For the synthetic test panel,
set `CUT` to the retained anchor and select `main` as follows.

```sh
fpline survey coverage show main --company-id C001060 --year 2025 --as-of "$CUT"
```

Omit the CID or filing case year only when the remaining selectors identify
one installed CER comparison. The declaration determines the last complete
year, which can differ from the filing case year. The service checks source
and filing rights at read time, including for an older anchor.

The response includes the same `coverage`, `source_slots` and `provenance`
as the selected cross-schedule CER comparison. Inspect `coverage.windows`
for the three annual and twelve quarterly receipt and energy ratios, date
faults and individual refusals. The coverage record identifies the heat
basis, independent adverse bound when available, meter independence,
conversion and exact margin. A failed panel returns 254 with its evidence.
A provisional panel remains readable with `qualified=false`. Missing,
ambiguous and inaccessible panels return 270 without panel data. The
numerical result never designates a SYS slot or establishes gate acceptance.

To check freshness for a decision, install the SourceCard registry TOML with
`FuelCerInput::with_decision_catalog` or the CER declaration's
`decision_catalog` string. At the requested anchor the service verifies the
registry against the last applicable CELL-SRC capture or policy fence. The
selected vintage must contain one reported energy value per day across all three
calendar years. The publisher time for the last material complete vintage drives
the SourceCard latency check. Stale data refuses 241 and a different registry
refuses 247. Successful screens and packets expose the historical catalog pin,
publication interval, latency and complete day count in
`cer_comparison.provenance.decision_slice`. Earlier declarations retain their
historical evidence format and carry no decision freshness result. No physical-cause or gate
qualification follows from reported arithmetic.

All captured material and complete filing-scope authorization precede source
reads. Missing required inputs refuse 270 with the available comparison
diagnostics. Hidden input scopes disclose no source details. Screen registration
and packet preparation reproject the original declaration and cut under current
rights and separately require whole-body Artifact permission. A changed owner
declaration cannot rewrite a recorded screen. Packet evidence retains every
declared system and comparison, with exact source-derived facts and dispositions.
New gas fuel and Keystone registrations retain their canonical owner declaration
in the same CELL-SCR batch. Packet and screen reads recover that declaration
at the original cut and recheck current reader and artifact permissions. Older
registrations require the matching declaration in the installed configuration. Standalone deployment
file schemas `/1` and `/2` do not yet carry these declarations.

## Source-derived return intervals and evidence packets (BD-085)

`ratebase.screen` with `recipe = ror_interval` resolves a trusted
`ReturnPopulationInput` from `FilingReadConfig::with_return_populations` for the
authenticated reader, CID, reporting year and exact retained anchor. It recovers
actual source-extracted FilingSelections at that cut and delegates to
`fpline_regscreen::ror_interval`; it no longer accepts caller-supplied monetary
operands or comparison medians. The caller must explicitly select
`vintage = latest-at-cut`. No mapping, construction card, concept-check receipt,
fact identity, current time or source permission is accepted as RPC authority.

The shared typed engine enforces the strict C1 rate-base floor above USD 50
million, required C1/C2/C3 construction rules, the minimum construction count,
documented optional constructions, exact signed rational arithmetic, and the
complete declared cohort. Missing members remain visible as unavailable
population coverage under authorized diagnostics. A rank request uses population
medians and tie ranges; an unavailable or inclusive median-spanning rank refuses
271 while retaining its authorized interval and construction evidence. The
response carries source facts and extraction provenance, concept receipts,
construction coefficients and effective periods, mapping/calculation/recipe
digests, eligibility, population counts and per-construction medians. Output
remains `screen-only`, with no concept or staff-comparability qualification
claimed by the service.

Current mapping, card, independent-check and filing source restrictions are
checked before filing CAS recovery and before incomplete-input diagnostics.
A recorded ROR screen or ratebase packet additionally requires explicit
`Artifact` permission for the exact complete body. The immutable body excludes
volatile current-policy metadata. A stored result, packet replay or packet
existence lookup reprojects the original retained calculation under current
rights before accessing its archived bytes. Source-backed packets retain the
actual whole-population filing evidence, including other respondents that
determine medians; legacy scalar filing rows cannot fill the evidence chain.

The existing independent write witness is checked before CAS publication. Key
scope and request/cut conflicts preserve 560/561 behavior; successful replay
does not append again. The new tests cover a newly assembled packet from an old
registered screen after a later issuer amendment and service restart, including
the exact old fact set and complete original typed values.

`tests/filing_ror.rs` exercises real synthetic captures, XBRL extraction and
filing admissions, strict floor and construction eligibility, declared-cohort
rank behavior, hidden damaged CAS, exact-body archive permissions, revocation,
replay, amendment, restart and key/head conflicts. General service persistence
tests use the existing PCT recipe rather than unsupported caller-amount ROR
fixtures. CLI/MCP discovery exposes the required selectors and no longer
advertises a caller comparison median.

### Durable return population admissions

`ror_store::encode_return_population` serializes the exact owner declaration as
a bounded canonical archive with its mapping fingerprint and payload checksum.
Every original scope, cut, card, coefficient, source pin, admission and concept
receipt survives decoding; typed constructors validate the restored declaration.
Missing or mismatched concept receipts remain unqualified inputs.

`ServiceNode::admit_return_population` accepts the actual governed capture of
that archive and captured evidence for every declared filing, card and
independent-review source. It verifies seed cells against retained filing
authority, guards the complete source set before opening any protected CAS
object, and appends one durable CELL-FIL event with its exact causal references.
The archive capture can follow its original seed filing cut. Duplicate keys
reconcile the original admission across restart; changed inputs refuse 560.

`FilingReadConfig::with_return_mappings` selects one complete admitted population
per original-decider scope and year. Each screen recovers that admission at its
retained cut; all dependencies and the actual admission must be available there.
The bound mapping uses actual committed admission evidence and conservative
availability while preserving original declarations as separate provenance.
Rebinding never changes card formulas, concept receipts or filing-source pins.
Later amendments outside the admitted pins require another declaration.

Durable results cite `mapping_admission`, the original declaration, archive and
card digests, original declaration cut, and effective mapping/calculation digests.
Their source references become dependencies of recorded screens and packets.
Archive replay resolves the originally committed population and its sender taint
under current rights even when the owner's current selector has changed.

The standalone `fpline.filing-deployment/2` JSON bundle requires a bounded
`return_mappings` array. Each selector binds a configured reader, reporting year,
exact admission `ContextRef` and sender taint. The daemon restores source-backed
return screens after restart with that bundle and retained authority; it needs
no in-memory population handoff. Schema migration and selector changes require
a policy epoch advance under the existing durable configuration fence.

`tests/filing_ror/deployment.rs` covers actual Daemon-role reopen and installation
before credentials, the complete three-filer cohort and exact original evidence,
repeat restart without domain writes, same-epoch selector substitution, policy
advance, old-credential invalidation and current source revocation. Configuration
tests cover strict selector shapes and preserved version-1 fingerprints.

Missing authority refuses 270. This implementation does not manufacture official
source mappings or claim completion of independent source, oracle or
comparability gates.

## Captured RM26-6 workpaper comparisons (BD-076 / BD-092)

`ratebase.known_answer` with `ka_id = KA-RB-01` and `oracle = nopr` or `final`
resolves five governed source captures installed for the authenticated reader's
original decision scope: workbook, coordinate map, extracted report, tolerance
and independently authored expectations. The request accepts only the review
and retained-anchor selectors. It cannot supply calculation operands, new pins,
source rights or a replacement original cut.

The resolver guards the entire source set under current typed-value and
free-text permissions before opening protected archives. It verifies source
hashes and actual capture/material references against both the original and
served anchors. The original cut's sequence identifies its CELL-SRC head;
the configured reader remains in CELL-FIL. Workpaper and oracle identity pins
are frozen outside the captured oracle bytes to avoid an anchor hash cycle,
and are never recomputed from the requested serving cut.

The existing ratebase engine checks exact CID populations, retained membership,
base-year weights and endpoint operands before numerical comparison. Complete
responses preserve located raw cells, exact rational ratios, type-7 percentiles,
the full-cohort median, annualization, unrounded residuals, display rounding,
captured-answer replay and percentile-population evidence. A failed authorized
comparison returns 270 with its diagnostics; missing or hidden evidence returns
no source diagnostics. Responses are bounded to 768 KiB before envelope metadata.

Embedded owners use `WorkpaperKnownAnswer` and
`FilingReadConfig::with_workpaper_inputs`. Standalone deployments serialize
`capture_handles()` in the `/9` configuration's `workpaper_inputs` rows.
The durable authorization fence includes all handles, both pins and the
original cut. Restart and later-anchor reads preserve the fixed identity while
rechecking current permissions. Successful replay writes no ledger or CAS data.

`conforms` describes the selected extracted-report comparison. Both
`known_answer_qualified` and `physical_workbook_verified` remain false. Physical
XLSX extraction verification, independent filing lineage, a BLS-vintage
cross-check and gate receipts require separate evidence. The complete owner
workflow and response fields are in
[`docs/source-workpaper-replay.md`](../../docs/source-workpaper-replay.md).

`tests/filing_workpaper.rs` defines real governed-capture integration regressions
with independently authored synthetic 196/156 and 195/155 panels. It covers
exact arithmetic and structural failures, rounded-display false positives,
percentile populations, historical replay, restart and current source denial.
These fixtures are not official workbook captures or qualification evidence.

## Captured annual notice multiplier comparisons (BD-078 / BD-092)

`ratebase.known_answer` with `ka_id = KA-RB-02` and omitted `stage` or
`stage = multipliers` requires `index_year` in
2017–2026. It compares owner-installed `NoticeInput` declarations for the
authenticated reader's original scope; optional `oracle` selects an exact
declaration ID. The request accepts retained-anchor selectors and no numeric,
legal-status, source-permission or precision overrides.

The service preflights the entire selected notice roster before any member
opens CAS. A hidden or unavailable required grant suppresses every case,
including counts and other cases' comparisons. Authorized reconstruction
failures remain typed rows; published-multiplier mismatches report computed
and published millionths without weakening the existing matched-factor
admission used by ceiling calculations.

Successful cases preserve all twelve months for each of the prior and recent
calendar years, exact monthly means, applied annual precision, source-owned
signed adjustment and derived offset, unrounded ratios and six-decimal
comparison. They retain selected legal facts, status witnesses, publisher
vintages, source hashes and distinct served CELL-FIL/CELL-REG/CELL-SRC cuts.
The original interpretation cut is explicitly owner-declared. Raw notice
clauses are returned through the envelope's top-level `untrusted` channel.

The July 2026 benchmark additionally checks WPUFD49207, adjustment `-11/2000`,
published one-decimal annual values `257.7` and `262.8`, and multiplier
`1.014290`. The B5 value `1.014222` remains a failed historical comparator.
Other supported years compare their selected captured notice basis.

The response's `comparison_scope` is `selected_notice_multipliers`. Selected
agreement does not establish the complete fourteen-version historical panel
or independently compared movement/PCT stage; roster completeness and all
stage/known-answer qualification flags remain false. Successful reads do not
append records or publish CAS objects. Responses are bounded to 768 KiB before
envelope metadata; a caller may select one declaration to reduce the case set.

Owners use `FilingReadConfig::with_notice_inputs` or embed canonical
`encode_notice_input` objects in standalone deployment schema `/10`. The full
authorization fingerprint binds these declarations across restart and requires
a policy epoch advance for changed selections. Earlier schema fingerprints
remain unchanged. The owner workflow and response fields are documented in
[`docs/source-notice-comparison.md`](../../docs/source-notice-comparison.md).

## Captured annual index comparisons (BD-078 / BD-079 / BD-092)

`ratebase.known_answer` with `ka_id = KA-RB-02`, `stage = movements` and an explicit `index_year`
compares the complete configured ceiling/PCT cohort for the authenticated
reader's scope and year with an independently retained oracle. Requests may
select its expected SHA-256 and a retained anchor; they cannot replace expected
values, source declarations or current source rights.

`IndexKnownAnswer::from_captured` binds the source handle, scope and year.
`FilingReadConfig::with_index_known_answers` requires one comparison per scope
and year. Standalone deployments use `/11`, retaining `/10` notice declarations, with `index_known_answers` rows
containing `reader`, `index_year` and `captures`. The durable authorization
fingerprint includes the complete handles and routing coordinates.

Current permissions for the oracle and all configured constituents are checked
before protected source data is opened. Exact declaration IDs and fingerprints
must match the captured roster before numeric comparison. The existing source
resolvers recover the actual selected notice and six-place factor, distinct
price roles, ceiling rounding bounds and signed exact PCT gap. Missing sources
or operands cannot shrink the cohort. A hidden input suppresses the whole
source-dependent response; an authorized numeric mismatch remains inspectable.

The response's `comparison_scope` is `declared_annual_cohort`. A correctly
reproduced breach or fully sourced tie can match independently expected results
without becoming a compliance decision. `known_answer_qualified` and
`full_historical_suite_verified` remain false. Reads do not write ledger or CAS
data. The owner workflow and oracle fields are documented in
[`docs/source-index-comparison.md`](../../docs/source-index-comparison.md).

## Inspecting a legal fact (`legal show`)

`fpline legal show` reads one admitted legal fact from CELL-REG at a retained
anchor. `--as-known` moves the knowledge time back; a time later than the anchor
refuses with 208. `--as-effective` also returns the version that applies at that
instant, with its status witness. The instant must lie inside the requested
fact's own effective interval.

`--history` adds the instrument's effective segments and pages through its
admitted versions, 32 at a time by default and at most 128. Pages after the first
need an explicit `--as-of`, so every page reads the same cut. A clause returns the
SHA-256 of its text and never the text itself.

## Searching tariff text (`tariff search`)

`tariff search` reads one retained cut, the latest by default or the one named by
`--as-of`. An unknown anchor refuses with 201. Each match is served only while the
stored source behind it still verifies; otherwise the search refuses with 542. The
service also refuses to start over a damaged tariff source, as it does for a filing.

## Uncertain ledger writes

When the final disk flush of a ledger write fails, the command answers 505
`Indeterminate` (exit 9), because the batch may already be on disk. The writer then
refuses further writes with 542 (exit 4), and those are known not to be saved.
After recovery, repeat a keyed request with the same key.

## Dated compressor recovery (BD-1018, M1)

`FuelArm::compare_recovery` is an operator-only Sim read. It takes two
retained, signed station closes, a disclosed legal selection and the terms
reviewed for that selection. Each allocation must cite that exact clause.
The comparison checks the quote and price against both invoices and the
interpretation against the approved mapping. Absent authority, price,
coverage or settlement permission cannot create an owner benefit.

The physical digest covers the ordered meter frames, station and gas
dimensions, signed loss and inventories. Prices and contracts are separate
so one operating pair can answer several commercial questions. Both month
and window digests, revisions, the clause version and its half-open interval
remain available for replay. Keep the joined restrictions and lower claim
ceiling on every derived result.

| Clause | Who benefits from this gas day | When the terms change |
| --- | --- | --- |
| Fixed charge on unchanged delivery | The operator saves its purchase expense | The fixed term ends no later than the earliest agreement expiry |
| Receipt retention | The operator keeps retained Dth less burn and signed loss. The shipper saves the drop in billed Dth | Next rate case |
| Tracker | The shipper receives the principal. Only explicitly authorized timing and interest affect owner earnings | Return the credit or collect the deficit once at settlement |
| Embedded cost of service | The operator keeps the expense reduction | Rate reset |
| Pass-through | The entire change goes to the shipper | Immediate pass-through with no holding right |

The principal split retains its admitted unit. The reviewed quote explicitly
values same-quality, in-kind purchase offsets. Cash is a simulated cash
equivalent including payments to date. Positive outstanding principal is
owed to shippers. Owner net excludes that balance and includes the separate
financing value and signed operating cost change. For each tracker arm the
opening credit plus recovery less eligible fuel and paid credits gives the
remaining position. Books prices each close independently and rounds once
at that account boundary. No hypothetical journal entry is written.

At expiry the result still shows the completed gas day. The continuation
columns price a further occurrence only under a cited successor. An unknown
successor leaves principal unattributed and the choice unresolved. An
uncertainty or financing interval containing break-even also leaves the
choice unresolved. The synthetic replay in `tests/e2e/bd_1018.sh` supplies
no evidence about a live asset.

## Posted index custody (BD-326, m0 and m1)

`ServiceNode::run_harvest_attempt` uses the existing harvester session,
policy lock and durable governor for an admitted quarterly posting.
`GovernedCaptureStore::read_customer_index` reopens the committed raw
object with its provenance, checks its receipt and material rights, and
binds a `HarvestRun` to that exact request. The dated association must
agree with both an admitted eTariff filer and an independently admitted
eCollection or PUDL CID. The caller supplies the filing act and availability
cut. No name-based inference or online lookup occurs during replay.

A manual import requires a separate authorization reference supplied by
the trusted operator, current registration permission, and matching bytes.
Recovery checks the committed receipt and raw-object reference together.
Replaying an import is a historical read. A historical snapshot cannot
supply current coverage. A reported row alone establishes no capacity right.

`e2e_bd_326` uses two synthetic [DESIGN] mirrors, including the fixture
whose name carries the Northern pilot quarter. Neither fixture is a real
download. The test offers a loopback transport, durable replay and
validation of a content-addressed log. Its log is ineligible for live
coverage and for a gate decision.
