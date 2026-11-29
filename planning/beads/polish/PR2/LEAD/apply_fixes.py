"""Apply the plan-grounded PR2 Part B tracker fixes from the project root."""
import json
from pathlib import Path
import re
import subprocess

LEAD = Path(__file__).parent
EXPORT = Path('.beads/issues.jsonl')
issues = {x['external_ref']: x for l in EXPORT.read_text().splitlines() if (x := json.loads(l))}
updates = {}
adds = {'097': ('010',), '147': ('110',), '204': ('457',)}
removes = {'111': ('152',)}


def issue(n):
    return issues[f'BD-{n}']


def ref(n):
    return f"BD-{n} ({issue(n)['id']})"


def change(n, **fields):
    updates.setdefault(n, {}).update(fields)


def value(n, field):
    return updates.get(n, {}).get(field, issue(n)[field])


def replace(n, old, new, field='description'):
    before = value(n, field)
    assert before.count(old) == 1, (n, field, old)
    change(n, **{field: before.replace(old, new)})


def insert(n, text, section='Dependencies'):
    before = value(n, 'description')
    pattern = rf'^## (?:\d+\. )?{section}\b.*$'
    match = re.search(pattern, before, re.M | re.I)
    assert match, (n, section)
    change(n, description=before[:match.end()] + '\n\n' + text + before[match.end():])


def retitle(n, title):
    change(n, title=f'BD-{n} · {title}')


retitle('036', 'Refusal registry: typed fixes, next_actions, live code families and validation')
retitle('053', 'fpline-xbrl: Form 2 XBRL with per-vintage entry points, legacy VFP DBF and parser fuzzing')
retitle('056', 'Owner-gated ferc.data_api, including optional Form 552 with dataset-specific terms')
retitle('063', 'Eight eTariff hosts incl. Epping, registry-derived eCFR editions and scoped M0 notices')
retitle('089', 'Tariff M0 ceiling logic over the shared RateBasis contract')
retitle('095', 'M0 T-1 and 1 July 2027 ceiling nowcast registrations; hold undefined GTN XPress targets')
retitle('138', 'Keyless M1 CapacityRight pilot: posted §284.13(c) customer index, eTariff, Form 2 p.313 and CER')
retitle('195', 'Public CompanyBriefs: GATE-CBR-01 public smoke and GATE-CBR-03 reader review')
retitle('206', 'M3 GATE-EOS-NIST qualification; fs-gerg contribution subject to OPEN-SUB-6')
retitle('207', 'M3 Assay card tranches, pack lift and GATE-FLU-CARDS-01; owner-gated donation')
retitle('363', 'Owner-gated post-M4 fs-gasnet submission and immutable KILL-DONATE clock')

insert('044', '**Registered CELL-DEC effect (BDF-053, §§44.3–44.4).** Generate and exercise lead-only `fpline gate decision register`; enforce its registered effect key and authority. Cover an adverse witness while the delivery epic is open, exact replay, stale witness and wrong-principal refusal. Continue requires the applicable accepted delivery and gate receipts. The durable writer and dispatcher remain with the owning work orders.', 'Tests')
insert('046', f'**Candidate durability manifest (BDF-004, §39.3).** Bind the doctor output and its replay fixture to the identical host, device, filesystem and flush manifest produced by {ref("023")} and replayed by {ref("031")}. Carry its digest into {ref("107")}; refuse a substituted tuple. Support needs the matching independent {ref("109")} GATE-TRENCH-LAB-01 evidence and the support ADR.')
insert('082', f'**Qualified C2/C3 attribution (BDF-061).** Join the exact applicable {ref("055")} concept to {ref("285")} independent locator, vintage and value proof before attributing revenue/COS/capacity to it. Plant missing and wrong-vintage C2/C3 inputs; withhold dependent attribution and preserve a typed disposition. Keep the full planted-mutation denominator.', 'Tests')
insert('089', f'- **BDF-071.** {ref("409")} supplies the registered neutral five-tag `RateBasis` handoff through {ref("079")}. Preserve the ordered absorption byte-diff and unavailable state. {ref("128")} owns M1 classification.')
insert('097', f'- **Scope evidence (BDF-014/083, §51.10).** {ref("010")} stages the immutable `GATE-SCOPE-01/M0/profiles` pack before CELL-GATE exists. Register the computed stage only when the pack matches the exact candidate, scope rules and active profiles, with immutable inputs and cited digests. Seed missing pack, candidate/rule mismatch and substituted profile. {ref("107")} binds that eligible stage.\n- **Shared evaluator and profile evidence (BDF-073/008).** Use {ref("397")}’s pure `fpline-registry` evaluator via {ref("045")} for the identical CLI and CI catalogue, stage subjects and eligible evidence. Keep the CI writer, role checks and candidate binding here. Resolve the {ref("004")} declared profile digest through {ref("238")}’s witnesses and bind both normal and KILL-FSQL cuts through the separate exact and performance records.')
replace('098', 'for the seven pipelines,', 'across the eight §47.9 hosts, including Epping,')
insert('100', f'- **Profile contract (BDF-008).** On each {ref("238")} resolved build, bind separate `k` and `f` rebuild receipts to the matching declared profile from {ref("004")}, including the KILL-FSQL profile. Seed a substituted declared or resolved profile digest.')
insert('102', f'- **Catalogue evidence (BDF-033/073).** Cite `GATE-DATA-01/M0/catalogue` from {ref("049")} and `GATE-DATA-01/M0/linkcheck.weekly` from {ref("050")} as separate receipts at the same catalogue/plan digest. Exercise matching and mismatched cuts and maintain `unattempted` for off-by-default routes. Compare the shipped CLI and CI decisions using the same pinned catalogue, eligible subjects and Coupon-free production evaluator.\n- **Shipped replay (BDF-077).** Check the exact {ref("308")} replay-class registry, shipped handlers and applicable profiles. Exercise real eligible and denied `cert show` through {ref("045")} and {ref("046")}. Run the applicable Stage-B BD-032 through BD-037 examples after each registered handler exists; preserve the earlier runner records.')
insert('107', f'- **Same-cut M0 evidence (BDF-004/010/014/029/030/033/073/078).** Cite {ref("008")}’s both-lane CI witness, the manifest from {ref("023")} and {ref("031")} rendered by {ref("046")}, and {ref("097")}’s computed `GATE-SCOPE-01/M0/profiles` stage on the same candidate/rules/active profiles as {ref("010")}’s immutable pack. Use the pinned catalogue, stage subjects and eligible evidence shared with the CLI. Bind the independent `GATE-DATA-01/M0/catalogue` and `GATE-DATA-01/M0/linkcheck.weekly` witnesses. Require the keyed static, golden and export-fuzz receipt conjunction as a single-cut check. Cite both eligible {ref("282")} timing receipts separately and the {ref("281")} keyed replay witness through {ref("102")}. Keep {ref("109")} outside M0.\n- **Capture replay (B03, §55.3).** Cite {ref("410")}’s witnessed KA-DATA-01 and KA-SUB-09 and {ref("411")}’s witnessed KA-DATA-02 under the existing acceptance entries. Preserve the same-cut BD-059/BD-087 slot/coverage and BD-074/BD-091 reported cohort/guard joins.')
replace('111', ' (lead removal of the legacy `BD-111 → BD-152` edge is proposed in PR2 B05 notes)', '')
replace('111', '  BD-110 (fpl-bd-110-wzs): the M1 contexts. Legacy edge `BD-111 → BD-152` (fpl-bd-152-bee) is queued for lead\n  removal under Round 6 Group 5 (`L6-06`) because BD-432 now owns the `GATE-DIFF-02` wall witness consuming BD-152.', f'  BD-110 (fpl-bd-110-wzs): the M1 contexts. {ref("432")} consumes {ref("152")} for the independent wall witness. The core uses BD-312 for authorization-bound durable access auditing.')
replace('111', 'propose lead remove legacy edge BD-111 -> BD-152 and add BD-184 -> BD-432.', 'BD-184 consumes BD-432, which consumes BD-152. BD-111 retains BD-312 for the required access audit.', 'notes')
replace('135', '- Watch-rule machinery and GATE-DIFF-02 leakage: BD-111 (fpl-bd-111-0lz).', f'- WatchRule/OB-WATCH core: {ref("111")}. {ref("432")} separately qualifies the wall witness for M1.')
replace('135', '- The M1 acceptance row "BD-111, BD-135 | GATE-DIFF-02, SLO-RB-01" (§55.4).', '- M1 acceptance separately consumes the BD-432 GATE-DIFF-02 witness and this bead’s SLO-RB-01 filing result (§55.4).')
replace('135', '- **Schedule coupling.** BD-111 depends on BD-152, as the plan intends (GATE-DIFF-02 consumes BD-152\'s crossing\n  fixture). So this bead waits on the whole gym wall and scorer stack before the 2027-04-19 filings. See\n  P-B06-WP19X-01.', '- **April filing clock (L6-06).** The prerequisite is BD-111’s separately shipped watch core, including required access-audit behavior. BD-432’s independent campaign takes the BD-152 crossing fixture and is required at BD-184 M1 acceptance.')
insert('142', f'**Production refund qualification (BDF-106, §§8.4, 25.4.6).** {ref("033")} supplies synthetic math fixtures. Independently plant (1) a missing or inapplicable governing order and (2) an applicable order without an independently qualified day count, payment due trigger or applicable calendar. In both cases withhold affected production amount or timing and retain exposure Claims with uncertainty until a qualified cut; keep the synthetic replay intact.', 'Tests')
insert('147', f'- {ref("110")} supplies the M1 `CELL-EP` publication writer contract for the authorized observation receipt and root (§39.2, §35.10). Preserve the separate sealed scorer receipt at {ref("148")}.')
insert('189', f'**Scoped RegCo legal fixtures (BDF-087/106/169, §§8.4, 19.9, 32.5, 44.3).** Exercise entitled and denied `fpline tariff hazard run` at a pinned anchor (compute, no effect key) and the authorized `fpline prover ppa prepare` handoff keyed to the original production month with its independent billing effect. Use {ref("033")} only for the synthetic refund control. In independent production negatives withhold amount/due timing on an absent governing order or on a missing independently qualified day count, trigger or calendar; retain an exposure Claim. Pair a cited, independently deciding LegalProposition producing FPLINE-REF-711 before valuation with a contextual post-episode verdict. Keep the `GATE-TRF-06/M2/regco` receipt distinct from any carried-forward `GATE-TRF-06/M1/synthetic` version.', 'Tests')
replace('192', 'BD-063 names only seven systems, so "all oil filers" needs a wider eTariff capture.', 'BD-063 covers the eight §47.9 hosts, including Epping. The all-oil-filer denominator still requires a separately complete applicable capture.')

# Scope BD-195 to the public producer and keep the existing shared-renderer prerequisite.
replace('195', '| Acceptance classes | GATE-CBR-01 K (fallback: brief not published); GATE-CBR-02 K (fallback: gym brief withdrawn); GATE-CBR-03 R, class `record` ("result recorded, whatever it says") |', '| Acceptance classes | GATE-CBR-01 class `pass` (fallback: brief not published); GATE-CBR-03 class `record` (result recorded whatever it says) |')
replace('195', '| Owning gates | GATE-CBR-01, GATE-CBR-02, GATE-CBR-03 (§52.3; owner §44) |', '| Owning gates | GATE-CBR-01/M2/public-smoke and GATE-CBR-03 (§52.3; owner §44) |')
replace('195', '- GATE-CBR-02, run on the M1 gym brief (BD-173) at M2.', '- Public-smoke wording, forbidden tokens and caller-visible real-pipeline identity checks.')
replace('195', 'The gym-company brief machinery. This is BD-173 (fpl-bd-173-wr0g).', f'The gym brief and its separate GATE-CBR-02/M2/gym-transcript evidence are owned by {ref("173")}, with independent qualification by {ref("457")}.')
replace('195', 'Retain separate digests for complete B1–B9 regeneration, GATE-CBR-02 normalized-transcript noninterference on the M1 Gym brief, and GATE-CBR-03 reader trial.', 'Retain separate digests for complete B1–B9 regeneration and the GATE-CBR-03 reader trial.')
replace('195', '2. **GATE-CBR-02 (M2, run on the M1 gym brief).** 0 transcript differences under GATE-GYM-OBS-01\'s full\n   normalized-transcript comparison across worlds with the same allowed view and delivered outcomes, and truth-handle\n   requests refuse with FPLINE-REF-610. The forbidden-token test also passes, as a smoke check. Fallback: the gym brief\n   is withdrawn.', '2. **Public smoke.** Validate the wording, forbidden-token and identity cases on this public projection. The independent zero-difference Gym transcript and truth-handle refusal remain required at BD-204 through BD-173 and BD-457.')
replace('195', '- The M1 gym brief from BD-173, for GATE-CBR-02.', '- Public identity fixtures with a name/alias, CID/OPID and an identifying locator or amount outside an eligible aggregate.')
replace('195', '6. run GATE-CBR-02 on the gym brief;', '6. run the public wording, forbidden-token and identity smoke;')
replace('195', '- A truth-handle request → FPLINE-REF-610.\n', '')
replace('195', '- A seeded ordinal leak (class-major numbering) in a gym brief is caught by the transcript comparison, even when the\n  forbidden-token smoke check misses it.', '- A seeded identifying public source locator is caught by the identity guard. BD-457 tests Gym ordinal leakage and truth-handle refusal in the independent transcript stage.')
replace('195', 'Plant encodings that leak one same-view world ordinal without a forbidden literal, plus an identifying source locator in the public renderer, and verify both distinct checkers catch their own case.', 'Plant an identifying source locator in the public renderer. BD-457 exercises a same-view Gym ordinal leak without a forbidden literal.')
replace('195', 'Separately inject a hidden-world perturbation into Gym and compare the full eligible transcript with identical observations; a public smoke pass gives no Gym equivalence.', 'BD-457 injects the hidden-world perturbation and compares the full eligible Gym transcript with identical observations.')
replace('195', '- [fault] GATE-CBR-02 transcript and truth-handle test;', '- [fault] GATE-CBR-01 public wording, forbidden-token and identity checks;')
replace('195', '- **B6 timing.** B6 depends on BD-199, which is not an upstream edge. P-B08-195-02 proposes showing B6 as\n  `unknown`/`not_observable` in B9 until BD-199 ships, or adding the edge.', '- **B6 timing.** BD-199 is a direct prerequisite. Render `unknown`/`not_observable` in B9 when a scoped input from its otherwise eligible release is unavailable.')
replace('195', '2. GATE-CBR-02 (M2, on the M1 gym brief): 0 transcript differences under GATE-GYM-OBS-01\'s normalized comparison; truth-handle requests refuse (FPLINE-REF-610); forbidden-token smoke check passes (fallback: gym brief withdrawn).', '2. GATE-CBR-01/M2/public-smoke passes the public wording, forbidden-token and identity guards. BD-173/BD-457 carry the separate Gym transcript and truth-handle witness to BD-204.', 'acceptance_criteria')
replace('195', 'B6 needs BD-199 but no edge exists (P-B08-195-02);', 'BD-199 directly supplies B6 (P-B08-195-02);', 'notes')

insert('201', '**Registered Mode and publication regression (BDF-087/166/171, §44.3).** On applicable shipped surfaces, use the authorized `prover ppa prepare` handoff and anchored, no-effect `tariff hazard run` with permitted and denied callers. Preserve the later parity fixtures for the narrow `gym response show` lookup, both registered sufficiency actions and the WorldChallenge recipient/name guards (602/346). Exercise those later surfaces at their registered milestones without expanding the M2 workbench stage.', 'Tests')
insert('204', f'- {ref("457")} supplies the independent `GATE-CBR-02/M2/gym-transcript` pass witness on {ref("173")}’s eligible Gym brief. Bind its normalized transcript comparison and 610 truth-handle refusal to the M2 cut separately from {ref("195")}’s `GATE-CBR-01/M2/public-smoke` and reader record.')
insert('206', '**Suite EOS boundary (BDF-108, §§12.15, 42.3, 43.4).** The M3 `fpline-eos` integrates `fpline-units` and `fpline-core::det`, uses the fixed arithmetic contract and runs independent pinned NIST parity for the exact domain. BD-169 supplies an isolated, std-only, unqualified M1 attempt and distinct evidence objects; reuse eligible provenance without promoting the earlier exploratory result. Keep owner-gated contribution separate from suite admission.', 'Tests')
insert('211', f'**Fallback authority replay (BDF-091, §§47, 54.5).** Verify {ref("123")}’s frozen `FallbackRoster` digest and D-26 blinded receipt independently of designation. Replay the authorized `fpline open resolve OPEN-024` `odr_` on `CELL-DEC`, pinning the chosen `sys_`, original roster digest and receipt. Seed a substituted roster version, unauthorized designation and missing receipt; keep the default and scoped trigger/withholding rules.', 'Tests')
insert('229', f'**Cross-stage release-stop parity (BDF-109, §23).** At `KILL-LIVE-CR/M6/api-routes`, use the same seeded controller-facing and unidentified-recipient negatives as {ref("337")}’s first-build guard and {ref("168")}’s independent M1 Console/Tailboard witness. Bind this separately scoped API-route release stop to the actual build and preserve the authorized private read control.', 'Tests')
insert('237', f'**Applicable scenario schema (BDF-082).** Reuse the versioned `registries/gate_scenarios.toml` applicable case manifest schema used by {ref("105")} and {ref("183")}; freeze the M2 registry, candidate, expected dispositions and scope-specific success/refusal/fallback counts. Earlier suite results do not satisfy the M2 cases. Bind actual candidate producers at decomposition.', 'Tests')
insert('240', f'- **Split source receipts (BDF-033, §§47.3, 52.3, 55.3).** Bind {ref("049")}’s `GATE-DATA-01/M0/catalogue` and {ref("050")}’s `GATE-DATA-01/M0/linkcheck.weekly` to one catalogue/plan digest when evaluating the applicable release evidence. Record key/archival defaults explicitly as `unattempted` and reject swapped or stale receipt digests.')
for n in ('243', '245'):
    insert(n, f'- **Registry lineage (BDF-013).** Cite {ref("009")}’s fixture-qualified generation receipt (independent replay by {ref("385")}) and {ref("018")}’s authored-registry input digest at this stage. Preserve the pre-freeze versus later compiler/generator boundary and existing acceptance membership.')
insert('245', f'**Later generation fixture reuse.** At the M3 decomposition, reuse {ref("421")}’s versioned fixture schema for complete and unsupported generation. Keep the early Appendix G.1 owner-link evidence separate from generated output qualification.', 'Tests')
for n in ('246', '263'):
    insert(n, f'**Top-layer VOI (BDF-165, §§26.5, 34.9, 42.3).** Compose {ref("133")}’s VOI contract with neutral decision, candidate-observation and qualification records pinned to the observed candidate set and evidence cut. Exercise a qualified candidate and substituted qualification/digest on the synthetic fixture. Keep zero lateral `fpline-decide`/`fpline-prover` crate dependencies.', 'Tests')
replace('432', ' (§55.4; lead edge `BD-184 → BD-432` proposed in PR2 B05 notes)', ' (§55.4)')
replace('432', 'Propose lead remove BD-111 -> BD-152 and add BD-184 -> BD-432.', 'BD-184 directly consumes this witness. The wall-crossing fixture stays on BD-152 and the core access audit stays on BD-312.', 'notes')


def br(*args):
    cmd = ['br', '--lock-timeout', '60000', '--json', *args]
    return subprocess.run(cmd, check=True, capture_output=True, text=True)


def assert_expected_graph():
    mapping = {x['id']: ref for ref, x in issues.items()}
    deps = {key: {mapping[d['depends_on_id']] for d in x.get('dependencies', [])
                  if d.get('type', 'blocks') in {'blocks', 'parent-child'}} for key, x in issues.items()}
    for child, parents in adds.items():
        for parent in parents:
            assert f'BD-{parent}' not in deps[f'BD-{child}']
            deps[f'BD-{child}'].add(f'BD-{parent}')
    for child, parents in removes.items():
        for parent in parents:
            deps[f'BD-{child}'].remove(f'BD-{parent}')
    order = set()
    while len(order) < len(deps):
        ready = {node for node, upstream in deps.items() if node not in order and upstream <= order}
        assert ready, 'proposed changes introduce a cycle'
        order.update(ready)

    def closure(seed):
        seen, pending = set(), list(deps[seed])
        while pending:
            node = pending.pop()
            if node not in seen:
                seen.add(node)
                pending.extend(deps[node])
        return seen

    for i, n in enumerate(('107','184','204','215','223','226','231')):
        reached = closure(f'BD-{n}')
        forbidden_labels = {'wp-06', 'wp-28', 'wp-31'}
        forbidden_beads = {'BD-056', 'BD-067'}
        if i < 3:
            forbidden_labels |= {'wp-18', 'm3', 'm4', 'm5', 'm6'}
            forbidden_beads.add('BD-170')
        assert not reached & forbidden_beads
        assert not any(set(issues[p]['labels']) & forbidden_labels for p in reached)
    assert {'BD-111', 'BD-312'} <= closure('BD-135')
    assert not {'BD-152', 'BD-432'} & closure('BD-135')
    assert {'BD-111', 'BD-152', 'BD-312', 'BD-432', 'BD-433'} <= closure('BD-184')


def main():
    assert_expected_graph()
    for n, fields in sorted(updates.items()):
        if 'description' in fields:
            path = LEAD / f'BD-{n}.md'
            path.write_text(fields['description'])
    with (LEAD / 'applied.jsonl').open('x') as receipt:
        def run(n, args, entry):
            try:
                br(*args)
            except subprocess.CalledProcessError as error:
                raise SystemExit(f'BD-{n} / {entry}: {error.stderr}\n{error.stdout}') from error
            receipt.write(json.dumps({'bead': f'BD-{n}', **entry}) + '\n')
            receipt.flush()
            print(f'BD-{n}: {entry}', flush=True)

        for n, fields in sorted(updates.items()):
            args = ['update', issue(n)['id'], '--if-unchanged', issue(n)['updated_at']]
            for key, val in fields.items():
                if key == 'description':
                    args.extend(['--description-file', str(LEAD / f'BD-{n}.md')])
                else:
                    args.extend(['--' + key.replace('_', '-'), val])
            run(n, args, {'updated_fields': sorted(fields)})
        for verb, edges in [('add', adds), ('remove', removes)]:
            for n, parents in edges.items():
                for p in parents:
                    run(n, ['dep', verb, issue(n)['id'], issue(p)['id']], {f'edge_{verb}': f'BD-{p}'})


if __name__ == '__main__':
    main()
