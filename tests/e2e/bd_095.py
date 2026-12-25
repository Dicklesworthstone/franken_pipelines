"""Check the signed Shadow T-1 opening and independent reviewer path after restart."""
import json
import os
from pathlib import Path
import subprocess
import tempfile

from bd_094 import BASE, CLI, DAEMON, ROOT, digest, opens, options
import keys_m0_matrix as matrix
import testlog_v1 as tl


STAGE = "GATE-CORE-12/M0/internal"
KEY = "fpline1:shp.fixture:fc:C001060:p700.line9:FY2026:g0"
ALIAS = KEY.replace("C001060", "SYS-LIQ-1")
FAILURES = {
    "t1.non_slot.identity": 201, "t1.non_slot.rebind": 201, "t1.non_slot.key_conflict": 560,
    "t1.non_slot.sys_alias": 201, "audit.seeded.wrong_scope": 608, "audit.seeded.wrong_cut": 608,
    "audit.seeded.unverifiable_receipt": 608, "audit.seeded.wrong_identity": 608,
    "audit.seeded.wrong_stage": 608, "audit.seeded.duplicate": 608, "audit.seeded.before_receipt": 608,
}
CONTROLS = {name: f"FPLINE-REF-{code}" for name, code in FAILURES.items()}
LIBRARY = digest(CONTROLS)
MANIFEST = dict(library_digest=LIBRARY, classes={
    name: dict(trials=1, controls=[control]) for name, control in CONTROLS.items()
})


def main():
    cli, daemon = tl.blake3_file(CLI), tl.blake3_file(DAEMON)
    script, lock = tl.blake3_file(__file__), tl.blake3_file(str(ROOT / "franken-stack.lock"))
    gates = ROOT / "registries/gates.toml"
    registry = tl.blake3_file(str(gates))
    git, commit = tl.commit_digest(str(ROOT), [cli, daemon, script, lock, registry])
    fixture = digest([BASE, KEY, STAGE, CONTROLS, tl.blake3_file(str(Path(__file__).with_name("bd_094.py")))])
    log = tl.TestlogWriter(bead="BD-095", repo_root=str(ROOT), script_path=__file__, build_profile="m0",
        git_label=git, start_inputs={
            "bin:fpline": cli, "bin:fplined": daemon, "commit": commit, "stack_lock": lock,
            "registry": registry, "script": script, "fixtures": fixture, "mutation_library": LIBRARY,
        }, replay_argv=["bash", "tests/e2e/bd095_t1_register"])
    root = Path(tempfile.mkdtemp(prefix="fpl095-", dir="/tmp"))
    proc = head = cut = None

    def invoke(step, words, verb, check=None, key=None, reviewer_path=None):
        rc, reply, _, execution, ms = client.invoke(reviewer_path or reader, words, verb, {}, key, anchor_before=head)
        body, refusal = reply.get("data") or {}, reply.get("refusal") or {}
        code = FAILURES.get(step)
        expected = dict(exit={201: 3, 560: 6, 608: 7, None: 0}[code],
                        event="refusal" if code else "result", code=f"FPLINE-REF-{code}" if code else "none", valid=True)
        try:
            valid = reply.get("verb") == verb and (body == {"untrusted": []} if code else bool(check(body)))
            if not code and head:
                # A replay names the anchor the reopened service published, and a read names the cut it was asked for.
                valid = valid and reply.get("anchor") == (head if verb == "forecast.register" else cut)
        except (ValueError, KeyError, TypeError, IndexError):
            valid = False
        actual = dict(exit=rc, event=reply.get("event", "missing"), code=refusal.get("code", "none"), valid=valid)
        passed = actual == expected
        want, got = tl.capture_typed_value(expected), tl.capture_typed_value(actual)
        execution["certs"] = [reply["certificate"]] if reply.get("certificate") else []
        for flag in ("--credential-file", "--socket", "--resolution-policy", "--items-json",
                     "--question-id", "--respondent-id", "--key", "--cards-json", "--baseline-json"):
            if flag in execution["argv"]:
                execution["argv"][execution["argv"].index(flag) + 1] = "<redacted>"
        fault = None if not code else {"class": step, "trial": 0, "library": LIBRARY,
                                      "control": CONTROLS[step] if passed else "missed"}
        inputs = {"fixture": fixture, "candidate": commit, "command": digest(words), "registry": registry}
        if key:
            inputs["registration_key"] = digest(key)
        if "--items-json" in words:
            item = json.loads(words[words.index("--items-json") + 1])[0]
            for name in ("registration_key", "cut_anchor_id", "receipt_proof_digest", "input_anchor"):
                inputs[name] = digest(item[name])
            inputs["stage"] = digest(words[2])
            inputs["scope"] = digest(item["registration_key"].split(":")[3])
        decision = "refused" if code else ("already_prepared" if verb == "forecast.register" else "accepted")
        log.emit(step=step, gate="GATE-CORE-12", stage="internal", seed={"kind": "fixture", "value": fixture},
                 inputs=inputs, expected=dict(want, src="spec:BD-095"), observed=got,
                 cmp_op="eq", verdict="PASS" if passed else "FAIL", decision=decision,
                 refusal=dict(code=refusal["code"], title=refusal["title"]) if refusal else None,
                 reason=None if passed else "Registration disagreement at " + step,
                 fault=fault, exec_rec=execution, elapsed_ms=ms)
        if not passed:
            raise ValueError("unexpected registration response")
        return body

    try:
        if not any(line.startswith("stages = ") and f'"{STAGE}"' in line for line in gates.read_text().splitlines()):
            raise ValueError("unregistered commitment stage")
        data, sock, reader = root / "data", root / "sock", root / "reader"
        data.mkdir()
        proc = matrix._start_daemon(DAEMON, data, sock, reader, root / "owner", root / "ci")
        client = matrix.Client(sock, CLI, cli)
        invoke("orient", ["world", "show"], "world.show", lambda b: b["mode"] == "S")
        if os.environ["BD95_SIGNED_WORLD"] != "shp.fixture":
            raise ValueError("signed socket must be the Shadow fixture")
        client = matrix.Client(Path(os.environ["BD95_SIGNED_SOCKET"]), CLI, cli)
        reader = Path(os.environ["BD95_SIGNED_READER"])
        head, cut = os.environ["BD95_SIGNED_HEAD"], os.environ["BD95_SIGNED_CUT"]
        if head == cut:
            raise ValueError("the reopened service must have published its own anchor")
        rid = os.environ["BD95_SIGNED_ID"]
        signed = os.environ["BD95_SIGNED_COMMITMENT"]
        reviewer = Path(os.environ["BD95_SIGNED_REVIEWER"])
        before = os.environ["BD95_SIGNED_BEFORE"]
        # The Rust launcher commits and attaches the signed proof before it
        # reopens the daemon. Check both records using the actual CLI.
        prior = invoke("t1.non_slot.register", ["forecast", "show", rid, "--verify-receipt", "--as-of", cut],
                       "forecast.show", lambda b: opens(b, signed) and b["registration_id"] == rid
                       and b["receipt_authentication"] == "timing_verified" and b["receipt_in_period"]
                       and b["receipt_earliest_unix_secs"] == BASE + 34 and b["receipt_latest_unix_secs"] == BASE + 36
                       and b["receipt_policy_digest"] == os.environ["BD95_SIGNED_POLICY"]
                       and len(b["request_digest"]) == 64
                       and b["commit_seq"] + 1 == b["recorded_receipt"]["cell_fcst_seq"] == b["cell_fcst_seq"])
        inputs = prior["comparator_bundle"]["inputs"]
        card, = inputs["cards"]
        args = ["forecast", "register", "--question-id", card["card_key"],
                "--target-start-unix-secs", "1767225600", "--as-of", card["anchor_id"],
                "--quantity", "page700_cos", "--unit", "USD", "--estimand", "observable",
                "--resolution-policy", tl.canonical_json(prior["registration"]["resolution_policy"]),
                "--law-kind", "gaussian", "--mean", "6", "--std-dev", "1", "--nowcast"] + options(card, inputs["baseline"])
        full = args + ["--respondent-id", card["internal_cid"]]
        verb = "forecast.register"

        def replay(b):
            return (b["already_prepared"] and b["receipt_authentication"] == "timing_verified"
                    and not b["counted_eligible"] and b["cell_fcst_seq"] == prior["commit_seq"]
                    and b["receipt_cell_fcst_seq"] == prior["cell_fcst_seq"]
                    and b["receipt_cas_blake3"] == prior["recorded_receipt"]["cas_blake3"]
                    and all(prior[k] == b[k] for k in ("registration_id", "commitment_digest", "request_digest",
                            "receipt_policy_digest", "receipt_proof_digest", "receipt_latest_unix_secs")))

        invoke("t1.non_slot.replay", full, verb, replay, KEY)
        invoke("t1.non_slot.identity", args, verb, key=KEY)
        invoke("t1.non_slot.rebind", args + ["--respondent-id", "C001061"], verb, key=KEY)
        changed = list(full)
        changed[changed.index("--mean") + 1] = "7"
        invoke("t1.non_slot.key_conflict", changed, verb, key=KEY)
        invoke("t1.non_slot.sys_alias", full, verb, key=ALIAS)
        packet = {k: prior[k] for k in ("registration_id", "request_digest", "commitment_digest",
                                       "receipt_policy_digest", "receipt_proof_digest")}
        packet.update(registration_key=KEY, input_anchor=card["anchor_id"], cut_anchor_id=cut,
                      receipt_cas_blake3=prior["recorded_receipt"]["cas_blake3"])

        def audit(step, rows, at=cut, stage=STAGE):
            return invoke(step, ["gate", "run", stage, "--cut-anchor-id", at, "--items-json", tl.canonical_json(rows)],
                          "gate.run", lambda b: b["gate_id"] == STAGE and b["scope"] == "retained_t1_receipts"
                          and b["verified_external_receipts"] == 1 and b["counted"] == 0
                          and b["qualification"] == "withheld" and len(b["manifest_digest"]) == 64,
                          reviewer_path=reviewer)

        opened = audit("audit.open", [packet])
        audit("audit.seeded.wrong_scope", [dict(packet, registration_key=ALIAS)])
        audit("audit.seeded.wrong_cut", [dict(packet, cut_anchor_id=before)])
        audit("audit.seeded.before_receipt", [dict(packet, cut_anchor_id=before)], at=before)
        audit("audit.seeded.wrong_identity", [dict(packet, registration_key=KEY.replace("060", "061"))])
        audit("audit.seeded.unverifiable_receipt", [dict(packet, receipt_proof_digest="11"*32)])
        audit("audit.seeded.wrong_stage", [dict(packet, stage="KA-RB-02/M0/ceiling-nowcast")])
        audit("audit.seeded.duplicate", [packet, packet])
        invoke("replay.key", full, verb, replay, KEY)
        if opened != audit("audit.replay", [packet]):
            raise ValueError("unstable opening")
    except (OSError, RuntimeError, ValueError, KeyError, TypeError, IndexError, subprocess.SubprocessError) as exc:
        if not log.step_fail:
            log.emit(step="invoke" if proc else "launch", gate="GATE-CORE-12", inputs={"candidate": commit},
                     expected={"t": "bool", "v": True, "src": "spec:BD-095"},
                     observed={"t": "bool", "v": False}, cmp_op="eq", verdict="FAIL", decision="refused",
                     reason=type(exc).__name__, refusal=None, fault=None, exec_rec=None, elapsed_ms=0.0)
    finally:
        matrix._stop_daemon(proc)
    path = os.environ["FPLINE_TESTLOG_OUT"]
    result = log.finish_and_write(path)
    evidence = Path(path).read_bytes()
    if any(private in evidence for private in (b"C001060", b"C001061", b"SYS-LIQ-1", b"Q-FILING-P700", b"nonce_hex", b"ff_prior_", b"Synthetic Comparator", b"canonical_record_hex")):
        raise ValueError("private comparator or opening in evidence")
    tl.validate_log_bytes(evidence, expected_bead="BD-095", expected_bin_digests=log.required_bins,
                          log_path=path, fault_library=MANIFEST)
    print(json.dumps(result, sort_keys=True))
    return 0 if result["verdict"] == "PASS" else 8


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except (AssertionError, OSError, ValueError, KeyError, TypeError) as exc:
        print("BD-095 evidence invalid", type(exc).__name__)
        raise SystemExit(8)
