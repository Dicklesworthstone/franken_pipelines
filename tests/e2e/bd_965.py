"""BD-965 shadow CLI truth table. No external timestamp service or live submission."""
import json
import os
from pathlib import Path
import subprocess
import tempfile

import keys_m0_matrix as matrix
import testlog_v1 as tl


ROOT = Path(__file__).resolve().parents[2]
CLI = str(Path(os.environ["FPLINE_BIN"]).resolve(strict=True))
DAEMON = str(Path(os.environ["FPLINED_BIN"]).resolve(strict=True))
START = 1798761600
FIRST = START + 86400
# BD-444 and BD-965. Claimed receipt time, synthetic flag, protocol, timing candidate, refusal.
SCHEDULES = [
    (START - 1, False, "CountedCandidate", True, None),
    (START - 1, True, "ExcludedSynthetic", False, None),
    (START - 3600, False, "MissedDeadline", False, 208),
    (START, False, "NowcastUnscored", False, None),
    (FIRST, False, "MissedDeadline", False, 608),
    (None, False, "MissedDeadline", False, 608),
]
FAULTS = {
    "claimed_time": "schedule_diagnostic",
    "publication_tie": "forecast.resolve",
    "ascii_slice": "forecast.show",
    "unconfigured_gate": "gate.run",
    "duplicate_delivery": "forecast.real_lane.evaluate",
}
LIBRARY = tl.blake3_bytes(tl.canonical_json(FAULTS).encode())
MANIFEST = {"library_digest": LIBRARY, "classes": {
    name: {"trials": 1, "controls": [control]} for name, control in FAULTS.items()
}}
UNVERIFIED = {"receipt_authentication": "not_verified", "counted_eligible": False}
IDENTITY = ("registration_id", "input_anchor", "commitment_digest", "cas_blake3",
            "cell_fcst_seq", "is_nowcast_at_issue")


def counts(counted, pending, nowcast, excluded, authenticated, admissible):
    return dict(counted=counted, pending=pending, nowcast=nowcast, excluded=excluded,
                authenticated=authenticated, admissible=admissible)


# Oracle projections contain only public state labels, flags and counts.
# The per-step checks also compare exact IDs without copying an opening into the log.
TRUTH = {
    "population.pending": counts(0, 1, 0, 0, 0, 0),
    "population.historical": counts(0, 1, 0, 0, 0, 0),
    "population.final": counts(0, 0, 1, 1, 0, 0),
    "population.restored": counts(0, 0, 1, 1, 0, 0),
    "show.protocol": dict(UNVERIFIED, disposition="counted"),
    "signed.timing": dict(receipt_authentication="timing_verified", counted_eligible=False),
    "signed.pending": counts(0, 1, 0, 0, 1, 0),
    "signed.resolve": dict(receipt_authentication="independently_verified", counted_eligible=False),
    "signed.verify": dict(receipt_authentication="independently_verified", counted_eligible=True),
    "signed.population": counts(1, 0, 0, 0, 1, 1),
    "signed.historical": counts(0, 1, 0, 0, 1, 0),
}


def main() -> int:
    cli = tl.blake3_file(CLI)
    daemon = tl.blake3_file(DAEMON)
    lock = tl.blake3_file(str(ROOT / "franken-stack.lock"))
    script = tl.blake3_file(__file__)
    git, commit = tl.commit_digest(str(ROOT), [cli, daemon, lock, script])
    truth = tl.blake3_bytes(tl.canonical_json([SCHEDULES, TRUTH]).encode())
    log = tl.TestlogWriter(
        bead="BD-965", repo_root=str(ROOT), script_path=__file__, build_profile="m0",
        git_label=git, start_inputs={
            "bin:fpline": cli, "bin:fplined": daemon, "commit": commit, "stack_lock": lock,
            "fixtures": truth, "mutation_library": LIBRARY, "script": script,
            "registry": tl.blake3_file(str(ROOT / "registries/gates.toml")),
        }, replay_argv=["bash", "tests/e2e/bd-965.sh"],
    )
    scratch = Path(tempfile.mkdtemp(prefix="fpl965-", dir="/tmp"))
    data = scratch / "data"
    data.mkdir()
    proc = None
    current = None
    records = {}

    def invoke(step, argv, verb, check, *, key=None, fault=None, refuse=False, write=False):
        nonlocal current
        rc, reply, _, execution, elapsed = client.invoke(reader, argv, verb, {}, key, anchor_before=current)
        refusal = reply.get("refusal") or {}
        expected = dict(exit=7 if refuse else 0, event="refusal" if refuse else "result",
                        code="FPLINE-REF-608" if refuse else "none", checks=True)
        observed = dict(exit=rc, event=reply.get("event", "missing"), code=refusal.get("code", "none"))
        body = reply.get("data") or {}
        fields = TRUTH.get(step, UNVERIFIED if verb in ("forecast.register", "forecast.resolve") and not refuse else {})
        expected.update(fields)
        for field, value in fields.items():
            actual = body.get(field)
            # Never include arbitrary returned text in a failure case.
            observed[field] = actual if type(actual) is type(value) and (
                not isinstance(value, str) or actual in ("counted", "nowcast", "not_verified",
                                                        "timing_verified", "independently_verified")
            ) else "missing_or_invalid"
        try:
            observed["checks"] = reply.get("verb") == verb and bool(check(body, reply.get("anchor")))
        except (KeyError, TypeError, IndexError, ValueError):
            observed["checks"] = False
        passed = expected == observed
        # Keep private openings and proof bytes out of the log, including failure paths.
        execution["certs"] = [reply["certificate"]] if reply.get("certificate") else []
        for flag in ("--proof-hex", "--credential-file"):
            if flag in execution["argv"]:
                execution["argv"][execution["argv"].index(flag) + 1] = "<redacted>"
        injected = None if not fault else {
            "class": fault, "library": LIBRARY, "trial": 0,
            "control": FAULTS[fault] if passed else "missed",
        }
        decision = ("caught" if passed else "missed") if fault else ("refused" if refusal else "accepted")
        log.emit(
            step=step, gate="GATE-CORE-12", inputs={"truth": truth, "candidate": commit,
                "command": tl.blake3_bytes(tl.canonical_json(argv).encode())},
            expected=dict(tl.capture_typed_value(expected), src="spec:BD-965"),
            observed=tl.capture_typed_value(observed),
            cmp_op="eq", verdict="PASS" if passed else "FAIL", decision=decision,
            reason=None if passed else "Unexpected envelope or population at " + step,
            refusal={"code": refusal["code"], "title": refusal["title"]} if refusal else None,
            fault=injected, exec_rec=execution, elapsed_ms=elapsed,
        )
        if not passed:
            raise RuntimeError("unexpected forecast result")
        if write or verb == "world.show":
            current = reply["anchor"]
        return body

    def register(name, replay):
        nowcast = name == "nowcast"
        q = "Q-BD965-" + name.upper()
        argv = ["forecast", "register", "--question-id", q, "--respondent-id", "C001060",
                "--estimand", "observable", "--target-start-unix-secs", str(START),
                "--law-kind", "gaussian", "--mean", "141.05", "--std-dev", "2.50"]
        if nowcast:
            argv.append("--nowcast")

        def prepared(body, anchor):
            return (body.items() >= UNVERIFIED.items() and body["already_prepared"] is replay
                    and body["registration_id"].startswith("fc_") and len(body["commitment_digest"]) == 64
                    and body["is_nowcast_at_issue"] is nowcast and anchor and "opening" not in body
                    and (not replay or (all(body[k] == records[name][k] for k in IDENTITY)
                         and body["status_ref"] == records[name]["registration_id"]
                         and anchor == current)))

        result = invoke(("retry." if replay else "register.") + name, argv, "forecast.register", prepared,
                        key=f"fpline1:{matrix.WORLD}:fcst:C001060:{q}:FY2027:g0", write=not replay)
        if not replay:
            records[name] = result

    def resolve(name, late=False, replay=False):
        row = records[name]
        proof = ("RFC3161-SLICE:" + row["commitment_digest"]).encode("ascii")
        argv = ["forecast", "resolve", "--registration-id", row["registration_id"],
                "--receipt-unix-secs", str(FIRST if late else START - 1),
                "--disclosure-unix-secs", str(FIRST), "--trust-anchor-digest", "5" * 64,
                "--proof-hex", proof.hex(), "--receipt-token-digest", tl.blake3_hex(proof),
                "--observation-source-digest", "6" * 64, "--outcome-value", "142.10"]
        step = "tie" if late else ("replay" if replay else "resolve")
        return invoke(step + "." + name, argv, "forecast.resolve",
                      lambda d, a: d == {"untrusted": []} if late else (
                          d.items() >= UNVERIFIED.items() and d["disposition"] == name
                          and (not replay or d["already_prepared"] is True)),
                      key=f"fpline1:{matrix.WORLD}:fcst:C001060:Q-BD965-{name.upper()}-{int(late)}:RES:g0",
                      refuse=late, fault="publication_tie" if late else None, write=not (late or replay))

    def summary(step, names, cut, expected, previous=None):
        ids = [records[n]["registration_id"] for n in names]
        argv = ["forecast", "real-lane", "evaluate", "--registration-ids-json", json.dumps(ids), "--as-of", cut]

        def matches(body, anchor):
            rows = body["registrations"]
            if (anchor != cut or body["world_scope"] != "shadow" or body["eligible_registration_ids"] != []
                    or body["counted"] != 0 or body["authenticated"] != 0 or body["admissible"] != 0
                    or body["unique_registrations"] != len(set(ids)) or body["submitted"] != len(ids)
                    or [r["registration_id"] for r in rows] != sorted(set(ids))
                    or any(body[b] != list(expected.values()).count(b) for b in ("nowcast", "excluded", "pending"))):
                return False
            for name, state in expected.items():
                row = next(r for r in rows if r["registration_id"] == records[name]["registration_id"])
                route = body["routes"][row["route"]]
                if (row["state"] != state or row["counted_eligible"] is not False or route[state] != 1
                        or not row["exclusion_reason"] or row["exclusion_reason"] != route["first_exclusion"]):
                    return False
            return previous is None or body == previous

        return invoke(step, argv, "forecast.real_lane.evaluate", matches,
                      fault="duplicate_delivery" if step == "population.final" else None)

    try:
        for epoch in range(2):
            sock, reader, owner, runner = [scratch / (name + str(epoch)) for name in ("sock", "op", "owner", "ci")]
            proc = matrix._start_daemon(DAEMON, data, sock, reader, owner, runner)
            client = matrix.Client(sock, CLI, cli)
            invoke(f"orient.{epoch}", ["world", "show"], "world.show", lambda d, a: d["mode"] == "S" and a
                   and (not epoch or d["context_heads"] == heads))
            if epoch:
                register("counted", True)
                resolve("counted", replay=True)
                summary("population.restored", ["nowcast", "counted", "counted"], final, states, snapshot)
                summary("population.historical", ["counted"], before, {"counted": "pending"}, pending)
                invoke("unchanged", ["world", "show"], "world.show", lambda d, a: d["context_heads"] == heads)
                break
            register("counted", False)
            before = current
            row = records["counted"]
            rid = row["registration_id"]
            schedules = [dict(schedule_key=f"isolated{i}", family="calendar_2027", card_id="rlq_demo",
                              target_start_unix_secs=START, earliest_public_disclosure_unix_secs=FIRST,
                              information_cutoff_unix_secs=START - 3600, scoring_claim="full_law_crps",
                              receipt_unix_secs=t, is_synthetic_receipt=s, commitment_digest=row["commitment_digest"])
                         for i, (t, s, *_) in enumerate(SCHEDULES)]
            invoke("schedule.matrix", ["forecast", "real-lane", "evaluate", "--cards-json", "[]",
                   "--schedules-json", json.dumps(schedules)], "forecast.real_lane.evaluate",
                   lambda d, a: a == before and d["evaluation_scope"] == "schedule_diagnostic"
                   and [(v["disposition"], v["timing_candidate"], v["refusal_code"],
                         v["receipt_authentication"], v["counted_eligible"]) for v in d["schedule_verdicts"]]
                   == [(p, c, r, "not_verified", False) for _, _, p, c, r in SCHEDULES], fault="claimed_time")
            resolve("counted", late=True)
            invoke("tie.unchanged", ["world", "show"], "world.show", lambda d, a: a == before)
            pending = summary("population.pending", ["counted"], before, {"counted": "pending"})
            resolve("counted")
            invoke("show.protocol", ["forecast", "show", rid, "--as-of", current], "forecast.show",
                   lambda d, a: a == current and d["disposition"] == "counted" and d.items() >= UNVERIFIED.items())
            invoke("show.verify", ["forecast", "show", rid, "--verify", "--as-of", current], "forecast.show",
                   lambda d, a: a == current and d == {"untrusted": []}, refuse=True, fault="ascii_slice")
            invoke("gate.unverified", ["gate", "run", "GATE-CORE-12"], "gate.run",
                   lambda d, a: d == {"untrusted": []}, refuse=True, fault="unconfigured_gate")
            register("nowcast", False)
            resolve("nowcast")
            final = current
            states = {"counted": "excluded", "nowcast": "nowcast"}
            snapshot = summary("population.final", ["counted", "counted", "nowcast"], final, states)
            heads = invoke("head", ["world", "show"], "world.show", lambda d, a: a == final)["context_heads"]
            matrix._stop_daemon(proc)
            proc = None
        matrix._stop_daemon(proc)
        proc = None

        # The Rust integration test supplies a second isolated service with
        # admitted XBRL and an enrolled Ed25519 log plus independent witness.
        # Require its exact Shadow world. The write key also binds that world.
        if os.environ["BD965_SIGNED_WORLD"] != "shp.fixture":
            raise RuntimeError("expected isolated filing fixture")
        client = matrix.Client(Path(os.environ["BD965_SIGNED_SOCKET"]), CLI, cli)
        reader = Path(os.environ["BD965_SIGNED_READER"])
        signed = os.environ["BD965_SIGNED_ID"]
        current = attached = os.environ["BD965_SIGNED_CUT"]
        invoke("signed.timing", ["forecast", "show", signed, "--verify-receipt", "--as-of", attached],
               "forecast.show", lambda d, a: a == attached and d["receipt_authentication"] == "timing_verified"
               and d["receipt_before_target_start"] is True and d["counted_eligible"] is False)

        def signed_population(step, cut, resolved):
            def agrees(d, a):
                row, = d["registrations"]
                return (a == cut and d["world_scope"] == "shadow" and d["unique_registrations"] == 1
                        and d["authenticated"] == 1 and d["admissible"] == d["counted"] == int(resolved)
                        and d["pending"] == int(not resolved) and d["excluded"] == d["nowcast"] == 0
                        and d["eligible_registration_ids"] == ([signed] if resolved else [])
                        and row["registration_id"] == signed and row["counted_eligible"] is resolved
                        and row["state"] == ("counted" if resolved else "pending")
                        and row["receipt_authentication"] == ("independently_verified" if resolved else "timing_verified")
                        and "opening" not in row and "registration" not in row)

            return invoke(step, ["forecast", "real-lane", "evaluate", "--registration-ids-json",
                          json.dumps([signed, signed]), "--as-of", cut], "forecast.real_lane.evaluate", agrees)

        signed_before = signed_population("signed.pending", attached, False)
        invoke("signed.resolve", ["forecast", "resolve", signed, "--from-source", "--as-of", attached,
               "--expect-anchor", attached], "forecast.resolve",
               lambda d, a: a != attached and d["source_resolved"] is True and d["source_anchor"] == attached
               and d["receipt_authentication"] == "independently_verified" and d["counted_eligible"] is False,
               key=f"fpline1:shp.fixture:fc:C001060:{signed}:resolve:g0", write=True)
        invoke("signed.verify", ["forecast", "show", signed, "--verify", "--as-of", current], "forecast.show",
               lambda d, a: a == current and d["registration_id"] == signed and d["counted_eligible"] is True
               and d["receipt_authentication"] == "independently_verified" and d["effective_disposition"] == "counted")
        signed_population("signed.population", current, True)
        if signed_population("signed.historical", attached, False) != signed_before:
            raise RuntimeError("resolution changed a previously pinned population")
    except (OSError, RuntimeError, ValueError, KeyError, IndexError, TypeError, subprocess.SubprocessError) as exc:
        if not log.step_fail:
            log.emit(step="launch" if proc is None else "invoke", gate="GATE-CORE-12", inputs={"candidate": commit},
                     expected={"t": "bool", "v": True, "src": "spec:BD-965"},
                     observed={"t": "bool", "v": False}, cmp_op="eq", verdict="FAIL", decision="refused",
                     reason=type(exc).__name__, refusal=None, fault=None, exec_rec=None, elapsed_ms=0.0)
    finally:
        matrix._stop_daemon(proc)
    path = os.environ["FPLINE_TESTLOG_OUT"]
    result = log.finish_and_write(path)
    tl.validate_log_bytes(Path(path).read_bytes(), expected_bead="BD-965", expected_bin_digests=log.required_bins,
                          log_path=path, fault_library=MANIFEST)
    print(json.dumps(result, sort_keys=True))
    return 0 if result["verdict"] == "PASS" else 8


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except (AssertionError, OSError, ValueError, KeyError, TypeError) as exc:
        print("BD-965 evidence invalid", type(exc).__name__)
        raise SystemExit(8)
