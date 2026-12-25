"""Register an independent Shadow forecast on a frozen, witnessed calendar.
No Live switches. No private opening is copied into the evidence stream.
"""
from datetime import datetime
from hmac import compare_digest
import json
import os
from pathlib import Path
import subprocess
import tempfile

import forecast_calendar as calendar
import keys_m0_matrix as matrix
import testlog_v1 as tl


ROOT = Path(__file__).resolve().parents[2]
CLI = str(Path(os.environ["FPLINE_BIN"]).resolve(strict=True))
DAEMON = str(Path(os.environ["FPLINED_BIN"]).resolve(strict=True))
START = 1798761600
ISSUE = int(datetime.fromisoformat("2026-11-30T00:00:00+00:00").timestamp()) - 80_000_000
FAILURES = {"lookahead": 208, "absent_vintage": 221, "changed_authority": 608,
            "wrong_score": 617, "missing_receipt": 608}
SCORING = dict(representation="cdf_closed_form", elicited_object="full_distribution", score_rule="crps")


def digest(obj):
    return tl.blake3_bytes(tl.canonical_json(obj).encode())


LIBRARY = digest(FAILURES)
MANIFEST = dict(library_digest=LIBRARY, classes={
    name: dict(trials=1, controls=[f"FPLINE-REF-{code}"]) for name, code in FAILURES.items()
})


def opens(data, commitment, card):
    calendar.check_opening(data, card, commitment, "shp.fixture")
    return (card.items() >= SCORING.items() and data["registration"].items() >= SCORING.items()
            and card["route"] == "6/page700_cos" and card["start"] == START and card["cutoff"] == ISSUE
            and card["concept"] == "{urn:synthetic:page700}FiledTotal" and card["support"] == "annual")


def strict_two_cutoffs(body, commitment, card):
    if not opens(body, commitment, card):
        return False
    receipt = body["receipt_earliest_unix_secs"], body["receipt_latest_unix_secs"]
    if receipt != (ISSUE + 9, ISSUE + 11):
        return False
    # These are boundary probes, never claimed as publication observations.
    def state(when):
        return calendar.clocks(START + 1, ISSUE, receipt, when)["state"]

    return (calendar.compare(ISSUE, receipt, START) == (True, True)
            and state(None) == "pending" and state(receipt[1]) == "missed"
            and state(receipt[1] + 1) == "candidate" and state(ISSUE - 1) == "missed")


def main():
    cli, daemon = tl.blake3_file(CLI), tl.blake3_file(DAEMON)
    script, lock = tl.blake3_file(__file__), tl.blake3_file(str(ROOT / "franken-stack.lock"))
    audit = tl.blake3_file(calendar.__file__)
    git, commit = tl.commit_digest(str(ROOT), [cli, daemon, script, lock, audit])
    fixture = digest([START, ISSUE, SCORING, FAILURES])
    log = tl.TestlogWriter(bead="BD-444", repo_root=str(ROOT), script_path=__file__, build_profile="m0",
        git_label=git, start_inputs={
            "bin:fpline": cli, "bin:fplined": daemon, "commit": commit, "stack_lock": lock,
            "registry": tl.blake3_file(str(ROOT / "registries/gates.toml")),
            "script": script, "fixtures": fixture, "mutation_library": LIBRARY, "audit": audit,
        }, replay_argv=["bash", "tests/e2e/bd-444.sh"])
    root = Path(tempfile.mkdtemp(prefix="fpl444-", dir="/tmp"))
    proc = head = None

    def invoke(step, words, verb, check=None, key=None):
        nonlocal head
        rc, reply, _, execution, ms = client.invoke(reader, words, verb, {}, key, anchor_before=head)
        body, refusal = reply.get("data") or {}, reply.get("refusal") or {}
        code = FAILURES.get(step)
        expected = dict(exit=(3 if code < 300 else 7) if code else 0,
                        event="refusal" if code else "result", code=f"FPLINE-REF-{code}" if code else "none", valid=True)
        try:
            valid = (reply.get("verb") == verb and
                     (body == {"untrusted": []} if code else bool(reply.get("anchor")) and bool(check(body))))
            if "--as-of" in words and verb != "forecast.register":
                valid = valid and reply.get("anchor") == words[words.index("--as-of") + 1]
        except (ValueError, KeyError, TypeError, IndexError):
            valid = False
        actual = dict(exit=rc, event=reply.get("event", "missing"), code=refusal.get("code", "none"), valid=valid)
        passed = actual == expected
        execution["certs"] = [reply["certificate"]] if reply.get("certificate") else []
        for flag in ("--credential-file", "--socket", "--resolution-policy", "--registration-ids-json",
                     "--question-id", "--respondent-id", "--key"):
            if flag in execution["argv"]:
                execution["argv"][execution["argv"].index(flag) + 1] = "<redacted>"
        fault = None if not code else {"class": step, "trial": 0, "library": LIBRARY,
                                      "control": expected["code"] if passed else "missed"}
        log.emit(step=step, gate="GATE-CORE-12",
                 inputs={"fixture": fixture, "candidate": commit, "command": digest(words), "audit": audit},
                 expected=dict(tl.capture_typed_value(expected), src="spec:BD-444"),
                 observed=tl.capture_typed_value(actual), cmp_op="eq", verdict="PASS" if passed else "FAIL",
                 decision=("caught" if passed else "missed") if code else "accepted",
                 refusal=dict(code=refusal["code"], title=refusal["title"]) if refusal else None,
                 reason=None if passed else "Calendar enrollment disagreement at " + step,
                 fault=fault, exec_rec=execution, elapsed_ms=ms)
        if not passed:
            raise ValueError("unexpected calendar response")
        if step in ("orient", "register"):
            head = reply["anchor"]
        return body

    try:
        data, sock, reader = root / "data", root / "sock", root / "reader"
        data.mkdir()
        proc = matrix._start_daemon(DAEMON, data, sock, reader, root / "owner", root / "ci")
        client = matrix.Client(sock, CLI, cli)
        invoke("orient", ["world", "show"], "world.show", lambda b: b["mode"] == "S")
        if os.environ["BD444_SIGNED_WORLD"] != "shp.fixture":
            raise ValueError("signed socket must be the Shadow fixture")
        client = matrix.Client(Path(os.environ["BD444_SIGNED_SOCKET"]), CLI, cli)
        reader = Path(os.environ["BD444_SIGNED_READER"])
        head = cut = os.environ["BD444_SIGNED_CUT"]
        rid = os.environ["BD444_SIGNED_ID"]
        signed = os.environ["BD444_SIGNED_COMMITMENT"]
        card = json.loads(Path(os.environ["BD444_SIGNED_CARD"]).read_bytes())
        witness = ["forecast", "show", rid, "--verify-receipt", "--as-of", cut]
        prior = invoke("witness", witness, "forecast.show", lambda b:
                       strict_two_cutoffs(b, signed, card) and b["receipt_authentication"] == "timing_verified"
                       and b["receipt_latest_unix_secs"] < START and not b["counted_eligible"]
                       and compare_digest(b["receipt_policy_digest"], os.environ["BD444_SIGNED_POLICY"])
                       and compare_digest(b["registration"]["resolution_policy"]["source_policy"],
                                          os.environ["BD444_SIGNED_SOURCE"]))
        reg = prior["registration"]
        policy = reg["resolution_policy"]
        if not (policy["vintage"] == "first_published" and policy["target_end_unix_secs"] == 1830297600
                and policy["information_cutoff_unix_secs"] < prior["receipt_earliest_unix_secs"]):
            raise ValueError("bad time or vintage")
        prefix = ["forecast", "register", "--question-id", card["question_id"], "--respondent-id", card["respondent_id"],
                  "--target-start-unix-secs", str(card["start"]), "--as-of", card["input_anchor"],
                  "--quantity", card["quantity"], "--unit", card["unit"], "--estimand", "observable", "--resolution-policy"]
        gaussian = ["--law-kind", "gaussian", "--mean", "62", "--std-dev", "6"]
        interval = ["--law-kind", "interval", "--lower", "40", "--upper", "80", "--alpha", "0.1"]
        for step, edits in [("lookahead", dict(information_cutoff_unix_secs=START)),
                            ("absent_vintage", dict(vintage=None)), ("changed_authority", dict(time_policy="af"*32)),
                            ("wrong_score", {})]:
            words = prefix + [tl.canonical_json(dict(policy, **edits))] + (interval if step == "wrong_score" else gaussian)
            invoke(step, words, "forecast.register", key=f"fpline1:shp.fixture:fc:C001060:bd444:{step}:g0")
        words = prefix + [tl.canonical_json(policy)] + gaussian
        key = "fpline1:shp.fixture:fc:C001060:bd444:annual:g0"
        added = invoke("register", words, "forecast.register", lambda b:
                       b.items() >= SCORING.items() and b["input_anchor"] == reg["anchor_id"]
                       and b["registration_id"] != rid and not b["already_prepared"] and not b["counted_eligible"]
                       and b["receipt_authentication"] == "not_verified", key)
        new = added["registration_id"]
        invoke("retry", words, "forecast.register", lambda b:
               b.items() >= SCORING.items() and b["already_prepared"] is True and b["registration_id"] == new
               and compare_digest(b["commitment_digest"], added["commitment_digest"]), key)
        show = ["forecast", "show", new, "--as-of", head]
        invoke("opening", show, "forecast.show", lambda b:
               opens(b, added["commitment_digest"], card)
               and b["registration"]["resolution_policy"] == policy and "recorded_receipt" not in b
               and not compare_digest(b["opening"]["nonce_hex"], prior["opening"]["nonce_hex"]))
        invoke("missing_receipt", show + ["--verify-receipt"], "forecast.show")
        invoke("population", ["forecast", "real-lane", "evaluate", "--registration-ids-json",
               json.dumps([rid, new]), "--as-of", head], "forecast.real_lane.evaluate", lambda b:
               b["world_scope"] == "shadow" and b["pending"] == 2 and b["counted"] == 0
               and b["authenticated"] == 1 and not b["eligible_registration_ids"]
               and all(r.items() >= SCORING.items() for r in b["registrations"])
               and {r["registration_id"]: r["exclusion_reason"] for r in b["registrations"]}
               == {rid: "awaiting_outcome", new: "missing_receipt"})
        invoke("historical", witness, "forecast.show", lambda b: b == prior)
    except (OSError, RuntimeError, ValueError, KeyError, TypeError, IndexError, subprocess.SubprocessError) as exc:
        if not log.step_fail:
            log.emit(step="invoke" if proc else "launch", gate="GATE-CORE-12", inputs={"candidate": commit},
                     expected={"t": "bool", "v": True, "src": "spec:BD-444"},
                     observed={"t": "bool", "v": False}, cmp_op="eq", verdict="FAIL", decision="refused",
                     reason=type(exc).__name__, refusal=None, fault=None, exec_rec=None, elapsed_ms=0.0)
    finally:
        matrix._stop_daemon(proc)
    path = os.environ["FPLINE_TESTLOG_OUT"]
    result = log.finish_and_write(path)
    evidence = Path(path).read_bytes()
    if any(private in evidence for private in (b"C001060", b"Q-FILING-P700", b"nonce_hex", b"canonical_record_hex")):
        raise ValueError("private calendar or opening in evidence")
    tl.validate_log_bytes(evidence, expected_bead="BD-444", expected_bin_digests=log.required_bins,
                          log_path=path, fault_library=MANIFEST)
    print(json.dumps(result, sort_keys=True))
    return 0 if result["verdict"] == "PASS" else 8


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except (AssertionError, OSError, ValueError, KeyError, TypeError) as exc:
        print("BD-444 evidence invalid", type(exc).__name__)
        raise SystemExit(8)
