"""BD-1006. Exercise the v1 limits on isolated books without changing a signed key."""
import json
import os
from pathlib import Path
import secrets
import subprocess
import sys
import tempfile
import time

SAT = Path(__file__).resolve().parents[1]
ROOT = SAT.parents[1]
sys.path.insert(0, str(SAT))
import monthly as m
import testlog_v1 as tl
from fa_conformance_harness import probe
from fa_process import Executable, check_envelope, encode, require, save, unique

# Source reviewed for this negative compatibility test. A different revision
# requires a review of both the PostEntry codec and external detail grammar.
REVISION = "9c201c9174ed1ac5fe646d751e4fc713a3ec3473"
SHORT = "fpline1:sim.w7kq2ma.00000000:fa.rev:RC:ENT-RC1.A:PM2026-03:g0"
LONG = SHORT.replace(".rev:", ".close-afudc:")


class TracedExecutable(Executable):
    """Retain the actual invocation checked by each step, never the signing input."""
    last = None

    def run(self, args, directory, stdin=b""):
        proc = super().run(args, directory, stdin)
        code = proc.returncode
        self.last = dict(bin=self.path.name, bin_digest="blake3:" + self.pin,
                         argv=[str(self.path), *map(str, args)], env={"LANG": "C", "TZ": "UTC"},
                         exit=code if code >= 0 else None, signal=-code if code < 0 else None,
                         outcome="exit_no_envelope" if code >= 0 else "signal",
                         envelope_event=None, envelope_digest=None,
                         anchor_before=None, anchor_after=None, certs=[])
        return proc


def reference_checks(work):
    # Check the entire input before the FA-only route persists any detail.
    for width in range(59, 131):
        slot = "x" * min(width - 58, 64)
        key = SHORT.replace(".rev:", f".{slot}:").replace(".A:", "." + "A" * max(1, width - 121) + ":")
        require(len(key.encode()) == width, "boundary generator")
        if width <= 64:
            m.check_dispatch_keys([key])
            continue
        try:
            m.preflight(work, "01" * 16, None, {SHORT: [], key: []}, None, None, m.DATE)
        except ValueError as exc:
            text = str(exc)
            require(f"bytes={width} member=2 PostEntry.idempotency_key limit=64" in text
                    and ("feed.batch_key limit=128" in text) == (width > 128)
                    and text.endswith(tl.blake3_bytes(key.encode()))
                    and not (work / "reference-inputs.json").exists(), "wrong preflight refusal")
        else:
            raise ValueError("reference dispatch accepted an oversized key")


def exercise(work, fa, compiler, emit):
    reference_checks(work)
    chart = m.chart("201", compiler)
    book = m.prepare(fa, work / "march", chart)
    other = m.prepare(fa, work / "other", chart)
    require(book.id != other.id, "books must be physically distinct")
    secret = secrets.token_hex(32).encode()
    docs = m.compiler_call(compiler, "close-outbox", "0", secret=secret)
    keys = [doc["body"]["idempotency_key"] for doc in docs]
    require(keys == [SHORT.replace(".rev:", f".{s}:") for s in ("rev", "om", "dep", "close-afudc")],
            "wrong signed month")
    files = [save(work / f"input-{n}.json", d) for n, d in enumerate(docs)]
    before = book.one("tb", "--period", m.PERIOD, event="trial_balance")
    require(not m.trial_cents(before), "book must start empty")
    args = ["compile", book.id, "RC", "operator"]
    mixed = compiler.run([*args, *files], work, secret)
    digest = tl.blake3_bytes(LONG.encode())
    diagnostic = f"FA preflight bytes=69 member=4 PostEntry.idempotency_key limit=64 key_digest={digest}"
    after = book.one("tb", "--period", m.PERIOD, event="trial_balance")
    if not emit("compile.mixed", compiler, dict(exit=1, diagnostic=diagnostic, output_bytes=0, unchanged=True),
                dict(exit=mixed.returncode, diagnostic=diagnostic if diagnostic.encode() in mixed.stderr else "missing",
                     output_bytes=len(mixed.stdout), unchanged=before == after), refused=True):
        return

    # Use the same signed source bytes. The control compiles a genuine retry
    # of the first entry alone. It is never a fallback for the rejected set.
    packet = m.compiler_call(compiler, *args, files[0], files[0], secret=secret)
    request, = packet["requests"]
    intent = request["intent"]
    vid = m.entry(book.id, SHORT)
    require(request["entry"] == vid and request["detail"]["batch_key"] == intent["idempotency_key"] == SHORT
            and intent["legs"] == m.assumptions(0)["rev"], "wrong native entry or legs")
    for width in (128, 129):
        key = SHORT.replace(".rev:", "." + "x" * 64 + ":").replace(".A:", "." + "A" * (width-121) + ":")
        path = save(work / f"feed-{width}.json", dict(request["detail"], batch_key=key))
        out = path.with_suffix(".bin")
        cmd = ["subledger", "detail", "--input", path, "--out", out]
        if width == 128:
            detail = book.one(*cmd, event="external_subledger_detail")
            require(detail["batch_key"] == key and bytes.fromhex(detail["bytes"]) == out.read_bytes(),
                    "feed changed a supported batch key")
        else:
            error = book.one(*cmd, expected_exit=3, event="error")
            require("batch_key" in error["message"] and not out.exists(), "wrong feed refusal")
            emit("feed.bound", fa, dict(bytes=129, refusal="FA-REF-192"),
                 dict(bytes=len(key.encode()), refusal=error["refusal_id"]), refused=True)

    evidence, _ = m.upload(book, files[0], "application/json")
    def post_args(file):
        return ["post", "--intent", file, "--evidence", evidence["oid"]]

    # Probe FA itself using independent boundary controls, never altered signed outboxes.
    for width in (63, 64, 65):
        key = SHORT.replace(".rev:", "." + "x" * (width - 58) + ":")
        path = save(work / f"width-{width}.json", dict(intent, idempotency_key=key))
        cmd = [*post_args(path), "--dry-run"]
        if width <= 64:
            plan = book.one(*cmd, event="plan")
            require(plan["idempotency_key"] == key.encode().hex(), "FA changed the key")
        else:
            # CLI usage errors can precede book attribution.
            result = fa.run([*cmd, "--book", book.path, "--json"], book.directory)
            record = json.loads(result.stdout, object_pairs_hook=unique)
            check_envelope(record, result.returncode, "operator")
            error = record["data"]
            require(record["book"] in (None, book.id) and "idempotency_key" in error["message"],
                    "unrelated FA refusal")
            emit("post.bound", fa, dict(bytes=65, exit=2, refusal="usage"),
                 dict(bytes=len(key.encode()), exit=result.returncode, refusal=error["class"]), refused=True)
    require(not m.trial_cents(book.one("tb", "--period", m.PERIOD, event="trial_balance")),
            "dry run wrote entries")

    original = save(work / "original.json", intent)
    first = book.one(*post_args(original), event="posted")
    retry = book.one(*post_args(original), event="recorded")
    fields = ("vid", "entry_digest", "recorded_at")
    require(first["vid"] == vid and all(first[k] == retry[k] for k in fields), "retry changed identity")
    emit("retry", fa, dict(bytes=61, vid=vid, key_digest=tl.blake3_bytes(SHORT.encode())),
         dict(bytes=len(keys[0].encode()), vid=retry["vid"], key_digest=tl.blake3_bytes(keys[0].encode())))
    changed = save(work / "changed.json", dict(intent, legs=m.receipt_rows([125_000_001])))
    error = book.one(*post_args(changed), expected_exit=6, event="error")
    emit("conflict", fa, "FA-REF-032", error["refusal_id"], refused=True)

    # Recover the outcome using only the original book, principal and key.
    found = book.one("entry", "lookup", "operator", SHORT, event="entry")
    require(found == book.one("entry", "show", vid, event="entry") and found["found"] is True
            and all(found[k] == first[k] for k in fields), "lookup differs from posted entry")
    miss = fa.run(["entry", "lookup", "operator", SHORT, "--book", other.path, "--json"], other.directory)
    record = json.loads(miss.stdout, object_pairs_hook=unique)
    check_envelope(record, miss.returncode, "operator")
    require(record["book"] in (None, other.id) and miss.returncode == 0, "wrong lookup destination")
    emit("lookup.other", fa, dict(event="entry_lookup_unknown", status="Unknown"),
         dict(event=record["event"], status=record["data"]["status"]))
    balances = {"131": [125_000_000, 0], "489.2": [0, 125_000_000]}
    report = m.certified(book, balances)
    emit("replay", fa, balances, report["trial"])


def main():
    target = os.environ.get("FPLINE_TESTLOG_OUT")
    base = Path(target).resolve().parent if target else os.environ.get("BIG_SCRATCH")
    work = Path(tempfile.mkdtemp(prefix="bd1006-", dir=base))
    paths = {k: Path(os.environ.get(var) or "/nonexistent") for k, var in
             (("fa", "FPLINE_FA"), ("compiler", "FPLINE_FA_COMPILER"))}
    expected = {"fa": os.environ.get("FPLINE_FA_BLAKE3"),
                "compiler": os.environ.get("FPLINE_FA_COMPILER_BLAKE3")}
    observed = {k: tl.blake3_file(str(p))[7:] if p.is_absolute() and p.is_file() and os.access(p, os.X_OK)
                else None for k, p in paths.items()}
    pins = {"bin:" + k: "blake3:" + v for k, v in observed.items() if v}
    pins["registry"] = tl.blake3_file(str(ROOT / "registries/gates.toml"))
    pins["stack_lock"] = tl.blake3_file(str(ROOT / "franken-stack.lock"))
    pins["fixtures"] = tl.blake3_file(str(SAT / "monthly.py"))
    for source in (Path(__file__), ROOT / "crates/fpline-service/fa_process.py",
                   ROOT / "tests/e2e/fa_conformance_harness.py", ROOT / "registries/charts/ferc_part_201.toml"):
        pins[source.name] = tl.blake3_file(str(source))
    pins["key"] = tl.blake3_bytes(LONG.encode())
    pins["revision"] = tl.blake3_bytes(REVISION.encode())
    label, pins["commit"] = tl.commit_digest(str(ROOT), list(pins.values()))
    log = tl.TestlogWriter("BD-1006", str(ROOT), __file__, "satellite", pins, label,
                           replay_argv=["bash", "tests/e2e/bd_1006.sh"])
    last = time.monotonic_ns()

    def emit(step, tool, wanted, got, *, refused=False):
        nonlocal last
        end = time.monotonic_ns()
        ok = got == wanted
        log.emit(step=step, inputs=pins, seed={"kind": "lab", "value": "0"},
                 expected=dict(tl.capture_typed_value(wanted), src="spec:BD-1006"),
                 observed=tl.capture_typed_value(got), cmp_op="eq", verdict="PASS" if ok else "FAIL",
                 decision="refused" if refused else "none", reason=None if ok else "comparison_failed",
                 refusal=None, fault=None, exec_rec=tool.last if tool else None, elapsed_ms=(end-last)/1e6)
        last = end
        return ok

    reason = probe(observed, expected)
    if not reason and os.environ.get("FPLINE_FA_REV") != REVISION:
        reason = "unreviewed_revision"
    if emit("pins", None, REVISION, reason or os.environ.get("FPLINE_FA_REV")):
        try:
            tools = {k: TracedExecutable(work, path, k, expected[k], tl.blake3_file)
                     for k, path in paths.items()}
            exercise(work, tools["fa"], tools["compiler"], emit)
        except (OSError, ValueError, KeyError, TypeError, subprocess.SubprocessError) as exc:
            emit("interrupted", None, "completed", type(exc).__name__)
            print(f"BD-1006 interrupted after {log.records[-2]['step']} ({type(exc).__name__})", file=sys.stderr)
    report = log.finish_and_write(target or str(work / "test.ndjson"))
    print(json.dumps({k: str(v) for k, v in report.items()}))
    return int(report["verdict"] != "PASS")


if __name__ == "__main__":
    sys.exit(main())
