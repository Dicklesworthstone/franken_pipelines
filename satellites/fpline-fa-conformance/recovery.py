"""BD-196. Recover a retained simulation feed without submitting a plan."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
from threading import Barrier

import monthly as m
from fa_process import Executable, FeedSlot, Indeterminate, Refusal, ScopeConflict, encode, require, save, unique


def schedule(compiler, seed):
    # The reference path uses the same two orderings without claiming a lab trace.
    deadlines = {"release": 5 if seed % 2 == 0 else 15, "deadline": 10, "fallback": 12, "readers": 20}
    actions = [dict(action=k, ns=str(deadlines[k])) for k in sorted(deadlines, key=deadlines.get)]
    if compiler is None:
        return dict(seed=str(seed), actions=actions, runtime="reference")
    result = m.compiler_call(compiler, "recovery", str(seed))
    require(result["seed"] == str(seed) and result["actions"] == actions
            and re.fullmatch("[0-9a-f]{64}", result["trace"]) and len(set(result["oracles"])) == 12,
            "missing or unexpected LabRuntime schedule")
    return dict(result, runtime="LabRuntime")


def competing_readers(slot):
    ready = Barrier(2, timeout=30)

    def observe():
        # Independent observers start with the same durable intent. Neither
        # gets a reference to the writer or authority to retry the command.
        reader = FeedSlot(slot.binary, slot.directory, dict(slot.expected), daemon=slot.daemon)
        ready.wait()
        return reader.recover("operator")

    with ThreadPoolExecutor(max_workers=2) as pool:
        tasks = [pool.submit(observe) for _ in range(2)]
        (left, first), (right, second) = [task.result() for task in tasks]
    require(left == right and first != second and slot.receipt.read_bytes() == encode(left),
            "competing observers did not converge on one receipt")
    return left


def exercise(slot, case):
    """The writer owns the plan pipe. Withhold the reply from the posting client."""
    released = False
    observations = []
    with slot.dispatch() as (writer, publish):
        for event in case["actions"]:
            action = event["action"]
            if action == "release":
                publish()
                released = True
                observations.append("writer_finished")
            elif action == "deadline":
                require(not slot.receipt.exists(), "client already received a reply")
                if released:
                    require(writer.returncode == 0, "writer did not complete before lost reply")
                    observations.append("client_reply_lost")
                else:
                    # A real CLI process is waiting for its original input.
                    # Time out the observer only. Do not terminate the writer.
                    try:
                        writer.wait(timeout=0.02)
                    except subprocess.TimeoutExpired:
                        pass
                    else:
                        raise Refusal("writer exited before the deadline")
                    try:
                        slot.recover("operator")
                    except Indeterminate as exc:
                        require(writer.poll() is None and not slot.receipt.exists(), "unfenced absence")
                        case["pending_observation"] = str(exc)
                        observations.append("indeterminate")
                    else:
                        raise Refusal("premature recovery before plan release")
            elif action == "fallback":
                try:
                    with slot.dispatch("different-principal"):
                        raise Refusal("accepted a fallback with a different posting identity")
                except ScopeConflict:
                    slot.check_scope("operator")
                    observations.append("scope_conflict")
                try:
                    with slot.dispatch("operator"):
                        raise Refusal("reopened a consumed posting slot")
                except FileExistsError as exc:
                    require(Path(exc.filename) == slot.pending, "duplicate send passed the slot guard")
                    observations.append("duplicate_fenced")
            elif action == "readers":
                require(released and not slot.receipt.exists(), "wrong recovery boundary")
                receipt = competing_readers(slot)
                observations.append("reconciled")
            else:
                raise Refusal("unknown recovery step")
    require(observations[-1] == "reconciled" and "scope_conflict" in observations,
            "missing reconciliation")
    case.update(observations=observations, entry=receipt["vid"], entry_digest=receipt["entry_digest"],
                plan_digest=receipt["plan_digest"], certificate_digest=receipt["certificate_digest"],
                recorded_at=receipt["recorded_at"], pending_blake3=m.tl.blake3_hex(slot.pending.read_bytes()))
    save(slot.base.with_suffix(".recovery.json"), case)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--pending", type=Path, required=True)
    parser.add_argument("--pending-blake3", required=True, help="original dispatch pin from the sender")
    parser.add_argument("--receipt-id", help="open one transportation line after native reconciliation")
    parser.add_argument("--proof-out", type=Path, help="new file for the portable receipt proof")
    parser.add_argument("--revision-proof", type=Path,
                        help="verify both documents, posted changes and retained March balances")
    parser.add_argument("--month-blake3", help="also reopen tax and GAAP books using the original month pin")
    parser.add_argument("--verifier", type=Path, help="also check both retained reports with pinned fa-verify")
    parser.add_argument("--verifier-blake3")
    parser.add_argument("--checkpoint-key", help="separately trusted FA book checkpoint public key")
    parser.add_argument("--fa", required=True, type=Path)
    parser.add_argument("--fa-blake3", required=True)
    parser.add_argument("--scratch", type=Path, default=os.environ.get("BIG_SCRATCH"))
    args = parser.parse_args()
    require(args.month_blake3 is None or (args.revision_proof and m.transport.DIGEST.fullmatch(args.month_blake3)),
            "cross-book recovery needs --revision-proof and the original March BLAKE3")
    portable = (args.verifier, args.verifier_blake3, args.checkpoint_key)
    require(all(x is None for x in portable) or
            (args.revision_proof and all(portable) and m.transport.DIGEST.fullmatch(args.checkpoint_key)),
            "supply --revision-proof, --verifier, --verifier-blake3 and --checkpoint-key together for portable checks")
    require((args.receipt_id is None) == (args.proof_out is None), "supply both --receipt-id and --proof-out")
    require(args.scratch and args.scratch.is_dir(), "provide scratch directory")
    pending = args.pending.resolve(strict=True)
    raw = pending.read_bytes()
    require(m.tl.blake3_hex(raw) == args.pending_blake3, "wrong dispatch pin")
    expected = json.loads(raw, object_pairs_hook=unique)
    require(expected["pin"] == args.fa_blake3 and expected["external_feed"] is True
            and expected["principal"] == "operator" and expected["key"].startswith("fpline1:sim.")
            and m.entry(expected["book"], expected["key"]) == expected["entry"]
            and pending.name == expected["entry"] + ".pending"
            and expected["directory"] == str(pending.parent), "not the original simulation slot")
    scratch = Path(tempfile.mkdtemp(prefix="fa-observe-", dir=args.scratch.resolve()))
    binary = Executable(scratch, args.fa, "fa", args.fa_blake3, m.tl.blake3_file)
    verifier = (Executable(scratch, args.verifier, "fa-verify", args.verifier_blake3, m.tl.blake3_file)
                if args.verifier else None)
    slot = FeedSlot(binary, pending.parent, expected)
    if args.receipt_id is not None or args.revision_proof is not None:
        require("transport" in expected, "this feed has no transport source")
    with slot.observe("operator") as (receipt, recorded):
        result = dict(receipt=receipt, receipt_created=recorded)
        if args.revision_proof is not None:
            import revision
            proof = m.transport.load(args.revision_proof, revision.LIMIT)
            result.update(simulation=True, independent_review=False,
                          revision=revision.reconcile(slot, receipt, proof, verifier=verifier,
                                                      checkpoint_key=args.checkpoint_key))
            if args.month_blake3 is not None:
                import downstream
                result["downstream"] = downstream.recover(slot, result["revision"], args.month_blake3, verifier)
        if args.receipt_id is not None:
            proof = m.transport.open_receipt(slot, args.receipt_id)
            save(args.proof_out, proof)
            result.update(proof=str(args.proof_out), receipt_id=args.receipt_id)
    print(json.dumps(result, sort_keys=True))


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, KeyError, TypeError, RecursionError, subprocess.SubprocessError) as exc:
        sys.exit(f"FA recovery unresolved, do not resubmit: {exc}")
