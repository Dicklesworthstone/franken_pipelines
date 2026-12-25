"""BD-964. Default to isolated Shadow fixtures. --replay only reads
retained Live evidence and writes an exclusive private result.

Pass a private JSON request containing socket, credential_file, cut,
private_result (a fresh path), enrollment, enrollment_digest, attempts
and attempts_digest. Supply the reviewed blake3:<hex> pins of canonical
JSON separately from the exports. The fixture below shows the card and
attempt shapes. Audit agreement never certifies an export's provenance.
"""
import argparse
from copy import deepcopy
from datetime import datetime
from itertools import permutations, product
import json
import os
from pathlib import Path
import subprocess
import tempfile
import time

import forecast_calendar as fc
import keys_m0_matrix as matrix
import testlog_v1 as tl


ROOT = Path(__file__).resolve().parents[2]
CLI = str(Path(os.environ["FPLINE_BIN"]).resolve(strict=True))
DAEMON = str(Path(os.environ["FPLINED_BIN"]).resolve(strict=True))
FAULTS = {"wrong_nonce": "opening", "altered_bytes": "opening", "restatement": "vintage",
          "quarterly": "duration", "replacement": "enrollment", "verify.pending": "forecast.show"}
LIBRARY = fc.digest(FAULTS)
MANIFEST = {"library_digest": LIBRARY, "classes": {
    name: {"trials": 1, "controls": [control]} for name, control in FAULTS.items()
}}


def utc(text):
    return int(datetime.fromisoformat(text).timestamp())


# Independent civil dates and expected truth table, regardless of host zone.
START = utc("2027-01-01T00:00:00+00:00")
END = utc("2028-01-01T00:00:00+00:00")
BASE = utc("2026-11-30T00:00:00+00:00")
ISSUE = BASE - 80_000_000
CORPUS = dict(start=START, end=END, q1=utc("2027-04-01T00:00:00+00:00"), minimum=[40, 50],
              timing=[[True, True], [True, False], [True, False],
                      [False, True], [False, False], [False, False],
                      [False, True], [False, False], [False, False]])


def refused(operation):
    try:
        operation()
    except ValueError:
        return True
    return False


def boundaries():
    return [[list(fc.compare(boundary + i, (boundary + r, boundary + r), boundary))
             for i, r in product((-1, 0, 1), repeat=2)] for boundary in (START, END)]


def uncertainty():
    def decision(lo, hi):
        return fc.clocks(END, ISSUE, (START + lo, START + hi))
    return [
        decision(-4, -1)["state"], decision(-1, 0)["reason"], decision(-1, 1)["reason"],
        decision(0, 1)["reason"], decision(1, 2)["reason"], fc.clocks(START)["state"],
        fc.clocks(START - 1)["state"], fc.clocks(END, ISSUE, (ISSUE, ISSUE + 1))["reason"],
        fc.clocks(END, ISSUE, (ISSUE + 1, ISSUE + 2), ISSUE + 2)["state"],
        fc.clocks(END, ISSUE, (ISSUE + 1, ISSUE + 2), ISSUE + 3)["state"],
        fc.clocks(END, ISSUE, (ISSUE + 1, ISSUE + 2), nowcast=True)["state"],
        refused(lambda: decision(2, -1)),
    ]


def disclosures():
    # Date-only observation on a 25-hour local day. Use the earliest
    # supported midnight, even when a later mirror arrived first.
    lo = utc("2027-11-07T00:00:00-04:00")
    hi = utc("2027-11-08T00:00:00-05:00") - 1
    target = ("6", "FiledTotal", "annual", "first_published")
    n = 0
    for context in ("quarter", "other"):
        other = ("6", "FiledTotal", context, "first_published")
        for parts in ([(target, lo, hi)], [(target, lo, lo + 30), (target, lo + 31, hi)]):
            for order in permutations(parts + [(target, hi + 1, hi + 2), (other, ISSUE, ISSUE)]):
                first = fc.earliest(target, order)
                if (first != utc("2027-11-07T04:00:00+00:00") or hi - lo != 89999
                        or fc.compare(ISSUE, (lo - 1, lo), first) != (True, False)
                        or fc.compare(ISSUE, (lo - 2, lo - 1), first) != (True, True)):
                    return -1
                n += 1
    return n


def fixture(anchor):
    card = dict(respondent_id="C001060", route="6/page700_cos", form="6", quantity="page700_cos",
                concept="{urn:synthetic:page700}FiledTotal", context="annual-2027", unit="USD",
                support="annual", start=START, end=END, vintage="first_published", input_anchor=anchor,
                source_locator="ferc:ecollection:C001060:form6:page700:line9:2027",
                question_id="Q-FILING-P700", cutoff=ISSUE, law="gaussian",
                source_policy=os.environ["BD964_SIGNED_SOURCE"], time_policy=os.environ["BD964_SIGNED_POLICY"])
    # A frozen, unattempted Q1 target. Its synthetic source selector cannot
    # supply a signature or a filing, even when its card digest is intact.
    missed = dict(card, route="6-Q/operating_revenue", form="6-Q", quantity="operating_revenue",
                  concept="{urn:synthetic:6q}OperatingRevenue", context="2027-q1-direct",
                  support="direct_quarter", end=CORPUS["q1"], question_id="Q-SHADOW-MISSED",
                  source_locator="synthetic:6q:operating_revenue:2027:q1",
                  source_policy=tl.blake3_hex(b"synthetic Q1 Form 6-Q policy"))
    roster = dict(world="shp.fixture", targets=[card, missed],
                  gas=[f"C{n:06d}" for n in range(1, 41)], oil=[f"C{n:06d}" for n in range(1060, 1110)])
    attempts = [dict(respondent_id=card["respondent_id"], route=card["route"], card_digest=fc.digest(card),
                     commitment=os.environ["BD964_SIGNED_COMMITMENT"]),
                dict(respondent_id=missed["respondent_id"], route=missed["route"], card_digest=fc.digest(missed),
                     commitment=None, miss_reason_digest=tl.blake3_hex(b"Shadow Q1 attempt never issued"))]
    return roster, attempts


def roster_checks():
    data = dict(gas=[f"C{n:06d}" for n in range(40)], oil=[f"C{n:06d}" for n in range(50)], targets=[])

    def inspect(enrollment):
        return fc.roster(enrollment, fc.digest(enrollment))
    routes, _, unsupported = inspect(data)
    return dict(routes=len(routes), unsupported=len(unsupported), sections=sorted({key[1] for key in routes}),
                no_gas=refused(lambda: inspect(dict(data, gas=data["gas"][:-1]))),
                repeated=refused(lambda: inspect(dict(data, oil=data["oil"] + data["oil"][:1]))),
                stable=inspect(dict(data, gas=data["gas"][::-1])) == inspect(data),
                quarter=fc.Q1_END, year=fc.YEAR_END)


def main(replay):
    cli, daemon = tl.blake3_file(CLI), tl.blake3_file(DAEMON)
    lock = tl.blake3_file(str(ROOT / "franken-stack.lock"))
    script = tl.blake3_file(__file__)
    audit_code = tl.blake3_file(fc.__file__)
    git, commit = tl.commit_digest(str(ROOT), [cli, daemon, lock, script, audit_code])
    inputs = {"bin:fpline": cli, "bin:fplined": daemon, "commit": commit, "stack_lock": lock,
              "fixtures": fc.digest(CORPUS), "mutation_library": LIBRARY, "script": script,
              "audit": audit_code, "registry": tl.blake3_file(str(ROOT / "registries/gates.toml"))}
    argv = ["bash", "tests/e2e/bd-964.sh"]
    if replay:
        argv += ["--replay", "<private-request>"]
        inputs["request"] = tl.blake3_file(replay)
    log = tl.TestlogWriter(bead="BD-964", repo_root=str(ROOT), script_path=__file__,
                           build_profile="m0", git_label=git, start_inputs=inputs, replay_argv=argv)
    proc = report = current = None
    calls = 0

    def emit(step, expected, actual, elapsed, execution=None, refusal=None):
        passed = expected == actual
        fault = None
        if step in FAULTS:
            fault = dict(library=LIBRARY, trial=0, control=FAULTS[step] if passed else "missed",
                         **{"class": step})
        decision = ("caught" if passed else "missed") if fault else ("refused" if refusal else "accepted")
        bindings = {"candidate": commit, "truth": inputs["fixtures"], "audit": audit_code}
        if execution:
            bindings["command"] = fc.digest(execution["argv"])
        if replay:
            bindings["request"] = inputs["request"]
        log.emit(step=step, gate="GATE-CORE-12", inputs=bindings,
                 expected=dict(tl.capture_typed_value(expected), src="spec:BD-964"),
                 observed=tl.capture_typed_value(actual), cmp_op="eq", verdict="PASS" if passed else "FAIL",
                 decision=decision, reason=None if passed else "Calendar check failed at " + step,
                 fault=fault, refusal=refusal, exec_rec=execution, elapsed_ms=elapsed)
        if not passed:
            raise ValueError("calendar disagreement")

    def check(step, expected, operation):
        start = time.monotonic_ns()
        observed = operation()
        emit(step, expected, observed, (time.monotonic_ns() - start) / 1e6)

    def invoke(step, words, verb, allow_unavailable=False, *, key=None, expect_refusal=False, validate=None):
        nonlocal calls, current
        calls += 1
        rc, reply, _, execution, ms = client.invoke(reader, words, verb, {}, key, anchor_before=current)
        body = reply.get("data") or {}
        refusal = reply.get("refusal") or {}
        denied = refusal.get("code") == "FPLINE-REF-608"
        # The accepted outcomes come from the operation, independent of
        # the observed reply. An unavailable Live proof is reported as such.
        allowed = {7} if expect_refusal else ({0, 7} if replay and allow_unavailable else {0})
        anchor = reply.get("anchor")
        ok = reply.get("verb") == verb and bool(anchor)
        if "--as-of" in words:
            ok = ok and anchor == words[words.index("--as-of") + 1]
        if validate:
            ok = ok and validate(body)
        execution["certs"] = [reply["certificate"]] if reply.get("certificate") else []
        # Keep openings, credentials and private selection lists out of test logs.
        for flag in ("--credential-file", "--socket", "--registration-ids-json"):
            if flag in execution["argv"]:
                execution["argv"][execution["argv"].index(flag) + 1] = "<redacted>"
        if replay and verb == "forecast.show":
            execution["argv"][3] = "<blinded-id>"
        expected = dict(allowed_exit=True, envelope=True, checks=True)
        success = rc == 0 and reply.get("event") == "result" and not refusal and bool(body)
        unavailable = rc == 7 and reply.get("event") == "refusal" and denied and body == {"untrusted": []}
        actual = dict(allowed_exit=rc in allowed, envelope=bool(success or unavailable), checks=bool(ok))
        emit(f"{step}.{calls}" if replay else step, expected, actual, ms, execution,
             dict(code=refusal["code"], title=refusal["title"]) if refusal else None)
        if verb in ("world.show", "forecast.register"):
            current = anchor
        return None if denied else body

    try:
        if replay:
            # A request references two independently reviewed BLAKE3 pins.
            # This path cannot start a server, register, resolve, or record proof.
            req = json.loads(Path(replay).read_bytes())
            client = matrix.Client(Path(req["socket"]), CLI, cli)
            reader = Path(req["credential_file"])
            enrollment = req["enrollment"]
            invoke("orient", ["world", "show"], "world.show",
                   validate=lambda b: b["mode"] == "L" and b["world"] == enrollment["world"]
                   and b["world"].startswith("live."))
            report = fc.audit(enrollment, req["enrollment_digest"], req["attempts"],
                              req["attempts_digest"], req["cut"], invoke)
            check("reconcile", 4 * (len(enrollment["gas"]) + len(enrollment["oil"])),
                  lambda: sum(report["counts"].values()))
        else:
            root = Path(tempfile.mkdtemp(prefix="fpl964-", dir="/tmp"))
            data = root / "data"
            data.mkdir()
            sock, reader = root / "sock", root / "op"
            proc = matrix._start_daemon(DAEMON, data, sock, reader, root / "owner", root / "ci")
            client = matrix.Client(sock, CLI, cli)
            invoke("orient", ["world", "show"], "world.show", validate=lambda b: b["mode"] == "S")
            registered = invoke("register", ["forecast", "register", "--question-id", "Q-BD964",
                                "--respondent-id", "C001060", "--estimand", "observable",
                                "--target-start-unix-secs", str(START), "--law-kind", "gaussian",
                                "--mean", "60", "--std-dev", "5"], "forecast.register",
                                key=f"fpline1:{matrix.WORLD}:fcst:C001060:Q-BD964:FY2027:g0",
                                validate=lambda b: b["receipt_authentication"] == "not_verified"
                                and b["counted_eligible"] is False and b["already_prepared"] is False)
            invoke("unverified", ["forecast", "show", registered["registration_id"], "--as-of", current],
                   "forecast.show", validate=lambda b: b["counted_eligible"] is False and not b["resolved"]
                   and b["commitment_digest"] == registered["commitment_digest"]
                   and "earliest_public_disclosure_unix_secs" not in b)
            check("boundary", [CORPUS["timing"]] * 2, boundaries)
            check("uncertainty", ["pending", "receipt_overlaps_start", "receipt_overlaps_start",
                                  "receipt_in_period", "receipt_in_period", "missed", "pending",
                                  "unproved_order", "missed", "candidate", "nowcast", True], uncertainty)
            check("disclosures", 60, disclosures)
            check("roster", dict(routes=360, unsupported=100, no_gas=True, repeated=True, stable=True,
                                 quarter=CORPUS["q1"], year=END, sections=sorted([
                                     "3-Q/page520_fuel", "3-Q/page520_filed_lauf", "6-Q/operating_revenue",
                                     "2/page520_fuel", "2/page520_filed_lauf", "6/page700_cos",
                                     "6/page700_revenue", "6/page700_barrel_miles"])), roster_checks)

            # Distinct signed Shadow ledger with a real pinned log and witness.
            fc.require(os.environ["BD964_SIGNED_WORLD"] == "shp.fixture", "wrong fixture world")
            client = matrix.Client(Path(os.environ["BD964_SIGNED_SOCKET"]), CLI, cli)
            reader = Path(os.environ["BD964_SIGNED_READER"])
            current = os.environ["BD964_SIGNED_CUT"]
            rid = os.environ["BD964_SIGNED_ID"]
            old = ["forecast", "show", rid, "--as-of", os.environ["BD964_SIGNED_BEFORE"]]
            before = invoke("missing", old, "forecast.show",
                            validate=lambda b: "recorded_receipt" not in b and b["counted_eligible"] is False)
            enrollment, attempts = fixture(before["registration"]["anchor_id"])
            pin = fc.digest(enrollment)
            card = enrollment["targets"][0]
            commitment = attempts[0]["commitment"]
            report = fc.audit(enrollment, pin, attempts, fc.digest(attempts), current, invoke)
            rows = report["rows"]
            signed, = [row for row in rows if row["commitment"]]
            ytd = dict(enrollment["targets"][1], support="q1_ytd")
            unsupported_ytd = dict(enrollment, targets=[ytd])
            supported_ytd = dict(enrollment, targets=[dict(ytd, q1_equivalence_proof=tl.blake3_hex(
                b"synthetic same duration and first-quarter context"))])
            check("reconcile", dict(as_of=START + 20, counts={"pending": 1, "missed": 359}, registered=1,
                                    unsupported=100, absent=358, explicit=1, window=[ISSUE + 9, ISSUE + 11],
                                    upper=True, pending=True, scope="shadow", unique=360, ytd_requires_proof=True),
                  lambda: dict(as_of=report["as_of"], counts=report["counts"], registered=report["registered"],
                               unsupported=len(report["unsupported"]),
                               absent=sum(row["reason"] == "missing_target" for row in rows),
                               explicit=sum(row["reason"] == "recorded_miss" and row["state"] == "missed"
                                            and row["miss_reason_digest"] == attempts[1]["miss_reason_digest"]
                                            and row["route"] == "6-Q/operating_revenue" for row in rows),
                               window=list(signed["receipt"]), upper=signed["receipt_before_start"],
                               pending=signed["scorer_state"] == "pending" and not signed["counted"]
                               and signed["reason"] == "awaiting_first_publication" and signed["disclosure"] is None,
                               ytd_requires_proof=refused(lambda: fc.roster(unsupported_ytd, fc.digest(unsupported_ytd)))
                               and len(fc.roster(supported_ytd, fc.digest(supported_ytd))[1]) == 1,
                               scope=report["scope"], unique=len({(r["member"], r["route"]) for r in rows})))
            for step, field in (("wrong_nonce", "nonce_hex"), ("altered_bytes", "canonical_record_hex")):
                changed = deepcopy(before)
                value = changed["opening"][field]
                changed["opening"][field] = f"{int(value[:2], 16) ^ 1:02x}" + value[2:]
                check(step, True, lambda: refused(lambda: fc.check_opening(changed, card, commitment, "shp.fixture")))
            for step, mutation in (("restatement", {"vintage": "restated"}),
                                   ("quarterly", {"end": CORPUS["q1"], "support": "direct_quarter"}),
                                   ("replacement", {"context": "other"})):
                alt = dict(enrollment, targets=[dict(card, **mutation), enrollment["targets"][1]])
                expected_pin = pin if step == "replacement" else fc.digest(alt)
                check(step, True, lambda: refused(lambda: fc.roster(alt, expected_pin)))
            check("nonmatching", True, lambda: refused(lambda: fc.check_opening(
                before, dict(card, source_policy="ab" * 32), commitment, "shp.fixture")))
            invoke("verify.pending", ["forecast", "show", rid, "--verify", "--as-of", current],
                   "forecast.show", expect_refusal=True)
            invoke("replay", old, "forecast.show", validate=lambda b: b == before)
    except (OSError, ValueError, KeyError, IndexError, TypeError, RuntimeError, subprocess.SubprocessError) as exc:
        if not log.step_fail:
            log.emit(step="invoke" if calls or replay else "launch", gate="GATE-CORE-12", inputs={"candidate": commit},
                     expected={"t": "bool", "v": True, "src": "spec:BD-964"},
                     observed={"t": "bool", "v": False}, cmp_op="eq", verdict="FAIL", decision="refused",
                     reason=type(exc).__name__, refusal=None, fault=None, exec_rec=None, elapsed_ms=0.0)
    finally:
        matrix._stop_daemon(proc)
    path = os.environ["FPLINE_TESTLOG_OUT"]
    result = log.finish_and_write(path)
    tl.validate_log_bytes(Path(path).read_bytes(), expected_bead="BD-964", expected_bin_digests=log.required_bins,
                          log_path=path, fault_library=MANIFEST)
    if replay and result["verdict"] == "PASS":
        with open(req["private_result"], "x", encoding="utf-8",
                  opener=lambda name, flags: os.open(name, flags, 0o600)) as out:
            json.dump(report, out, sort_keys=True)
    print(json.dumps(result, sort_keys=True))
    return 0 if result["verdict"] == "PASS" else 8


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--replay", metavar="PRIVATE_JSON", help="read a pinned Live cohort at a retained cut")
    try:
        raise SystemExit(main(parser.parse_args().replay))
    except (AssertionError, OSError, ValueError, KeyError, TypeError) as exc:
        print("BD-964 evidence invalid", type(exc).__name__)
        raise SystemExit(8)
