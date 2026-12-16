"""BD-196 isolated FA CLI transport, used exclusively by the satellite."""
from contextlib import contextmanager
import fcntl
import hashlib
import hmac
import json
import os
import re
import shutil
import selectors
import subprocess
import sys


class Refusal(ValueError):
    pass


class ChartRefused(Refusal):
    """An actual FA chart law refusal, distinct from invocation or pin failures."""


class Indeterminate(Refusal):
    """No positive proof of the complete outcome. A new dispatch is forbidden."""


class ScopeConflict(Refusal):
    """The fallback would use a different posting identity."""


def require(ok, message):
    if not ok:
        raise Refusal(message)


def unique(fields):
    result = {}
    for key, value in fields:
        require(key not in result, f"duplicate response field {key}")
        result[key] = value
    return result


def persist(path, content):
    """No overwrites. An interrupted dispatch consumes its slot permanently."""
    with path.open("xb") as stream:
        stream.write(content)
        stream.flush()
        os.fsync(stream.fileno())
    sync_parent(path)
    return path


def sync_parent(path):
    parent = os.open(path.parent, os.O_RDONLY)
    try:
        os.fsync(parent)
    finally:
        os.close(parent)


def encode(value):
    return json.dumps(value, ensure_ascii=False, allow_nan=False, separators=(",", ":"),
                      sort_keys=True).encode()


def save(path, value):
    return persist(path, encode(value))


def verify_signed_input(directory, expected):
    """Compare against the bytes authenticated at dispatch, without a signing key."""
    source = expected["signed_input"]
    index = source["index"]
    require(type(index) is int and 0 <= index < 4, "invalid simulation outbox index")
    path = directory / f"{index}.outbox"
    require(not path.is_symlink() and path.is_file(), "missing original outbox")
    raw = path.read_bytes()
    require(hashlib.sha256(raw).hexdigest() == source["sha256"], "changed signed outbox")
    doc = json.loads(raw, object_pairs_hook=unique)
    require(doc["body_digest"] == expected["source"] and doc["body"]["idempotency_key"] == expected["key"],
            "outbox does not match the authorized dispatch")


FA_EXITS = {0: "success", 2: "usage", 3: "refusal", 4: "environment",
            5: "foundation", 6: "conflict", 7: "safety", 8: "verification"}
ENVELOPE = {"v", "event", "book", "coordinate", "data", "certificate", "authority",
            "warnings", "next_actions"}


def check_envelope(record, status, principal, *, recovery_read=False):
    """Check the FA v1 wire contract before interpreting any result or refusal."""
    require(type(status) is int and status in FA_EXITS, "unregistered FA process exit")
    require(isinstance(record, dict) and record.keys() == ENVELOPE
            and type(record["v"]) is int and record["v"] == 1
            and isinstance(record["event"], str) and record["event"]
            and isinstance(record["data"], dict) and isinstance(record["authority"], dict)
            and "principal" in record["authority"]
            and (record["book"] is None or isinstance(record["book"], str))
            and (record["coordinate"] is None or isinstance(record["coordinate"], dict))
            and (record["certificate"] is None or isinstance(record["certificate"], str))
            and isinstance(record["warnings"], list) and isinstance(record["next_actions"], list),
            "unexpected FA envelope or principal")
    require((record["event"] == "error") == (status != 0), "inconsistent FA exit and event")
    if status:
        error = record["data"]
        require(type(error.get("exit")) is int and error["exit"] == status
                and error.get("class") == FA_EXITS[status], "inconsistent FA exit or error class")
        # A direct read can lose the writer lease before FA opens the book or
        # binds a principal. This is never evidence of absence or a receipt.
        if (recovery_read and status == 6 and error.get("refusal_id") == "FA-REF-018"
                and record["authority"]["principal"] is None and record["book"] is None
                and record["coordinate"] is None and record["certificate"] is None):
            raise Indeterminate("FA-REF-018 writer lease held")
    require(record["authority"]["principal"] == principal, "unexpected FA principal")


def validate_reply(raw, expected):
    """The native plan receipt, not a reconstructed success from the amounts."""
    record = json.loads(raw, object_pairs_hook=unique)
    check_envelope(record, 0, expected["principal"])
    receipt = record["data"]
    require(record["event"] == "plan_committed"
            and record["book"] == expected["book"]
            and receipt["vid"] == expected["entry"] and receipt["already_recorded"] is False
            and receipt["period"] == expected["period"]
            and record["coordinate"] is not None and record["coordinate"]["branch"] == "trunk"
            and type(record["coordinate"]["known_at"]) is int and type(receipt["recorded_at"]) is int
            and record["coordinate"]["known_at"] == receipt["recorded_at"]
            and receipt["recorded_at"] == expected["snapshot_seq"] + 1
            and all(receipt[k] == expected[k] for k in ("plan_digest", "certificate_digest")),
            "conflicting book, principal, entry or plan certificate")
    return receipt


class BookReader:
    """Scope fresh queries on a retained simulation book without opening a writer."""
    def __init__(self, binary, directory, book_id, *, via="direct"):
        require(re.fullmatch(r"[0-9a-f]{32}", book_id), "bad retained book identifier")
        self.id = book_id
        self.binary = binary
        self.directory = directory
        self.path = directory / "book"
        self.via = via

    def read(self, *args):
        result = self.binary.run([*args, "--via", self.via, "--book", self.path, "--json"], self.directory)
        event = json.loads(result.stdout, object_pairs_hook=unique)
        check_envelope(event, result.returncode, "operator", recovery_read=True)
        if (result.returncode == 6 and event["book"] in (None, self.id)
                and event["data"]["refusal_id"] == "FA-REF-018"):
            raise Indeterminate("FA-REF-018 writer lease held")
        if result.returncode:
            verb = " ".join(args[:2] if args[0] in ("entry", "document", "certificate", "recon", "subledger",
                                                      "checkpoint", "explain", "verify") else args[:1])
            data = event["data"]
            reason = data.get("refusal_id") or data.get("class") or "unknown"
            raise Refusal(f"{self.directory.name} book {self.id} {verb} read failed "
                          f"(exit {result.returncode}, {reason})")
        if (event["event"] == "entry_lookup_unknown" and event["data"]["status"] == "Unknown"
                and event["book"] in (None, self.id)):
            raise Indeterminate("entry lookup unknown, original writer may still publish")
        require(event["book"] == self.id, "recovery returned another book")
        return event["event"], event["data"]


class FeedSlot(BookReader):
    """Single-use feed dispatch and read-only reconciliation of its durable outcome."""
    def __init__(self, binary, directory, expected, *, daemon=None):
        require(re.fullmatch(r"[0-9a-f]{32}", expected["entry"])
                and re.fullmatch(r"[0-9a-f]{32}", expected["book"])
                and expected["pin"] == binary.pin and expected["principal"] == "operator"
                and expected["external_feed"] is True and expected["directory"] == str(directory.resolve()),
                "feed destination or principal conflict")
        super().__init__(binary, directory, expected["book"], via="fad" if daemon else "direct")
        self.daemon = daemon
        if daemon:
            require(daemon.pin == expected["fad_pin"] and daemon.fingerprint() == daemon.version,
                    "wrong FA daemon")
        self.expected = expected
        self.base = directory / expected["entry"]
        self.pending = self.base.with_suffix(".pending")
        self.ack = self.base.with_suffix(".ack.ndjson")
        self.receipt = self.base.with_suffix(".receipt")

    def publish(self):
        with self.dispatch() as (_, release):
            release()
        receipt, _ = self.recover(self.expected["principal"])
        return receipt

    def transport_source(self):
        digest = self.expected["transport"]["source_sha256"]
        require(re.fullmatch("[a-f0-9]{64}", digest), "bad transportation source identity")
        path = self.directory / ("transport-" + digest + ".json")
        require(not path.is_symlink() and path.is_file(), "missing transportation source")
        with path.open("rb") as stream:
            raw = stream.read(1_048_577)
        require(len(raw) <= 1_048_576 and hashlib.sha256(raw).hexdigest() == digest,
                "transportation source changed")
        return raw

    def check_scope(self, principal):
        require(principal == self.expected["principal"] and self.binary.pin == self.expected["pin"]
                and not self.path.is_symlink() and self.path.is_dir()
                and self.pending.read_bytes() == encode(self.expected),
                "conflicting pending slot or fallback principal")
        plan = self.base.with_suffix(".plan").read_bytes()
        require(hashlib.sha256(plan).hexdigest() == self.expected["plan_sha256"], "changed plan")
        if "signed_input" in self.expected:
            verify_signed_input(self.directory, self.expected)
        if "detail_sha256" in self.expected:
            detail = self.base.with_suffix(".json").read_bytes()
            require(hashlib.sha256(detail).hexdigest() == self.expected["detail_sha256"],
                    "original feed detail changed")
        if "transport" in self.expected:
            self.transport_source()
            require(hashlib.sha256(self.base.with_suffix(".bin").read_bytes()).hexdigest()
                    == self.expected["native_sha256"], "native transportation detail changed")
        return plan

    @contextmanager
    def dispatch(self, principal="operator"):
        # Claim before spawning the writer. Never open an old slot for a second send.
        if (principal != self.expected["principal"]
                or self.expected.get("fad_pin") != (self.daemon.pin if self.daemon else None)):
            raise ScopeConflict("fallback principal or transport differs from authorized writer")
        save(self.pending, self.expected)
        plan = self.check_scope(principal)
        binary = self.binary
        require(binary.fingerprint() == binary.version, "changed FA binary")
        args = [binary.path, "commit", "--plan", "-", "--grant", "read",
                "--via", self.via, "--book", self.path, "--json"]
        # FA writes the acknowledgement directly to the spool. A caller can
        # disconnect without erasing a completed writer's only receipt.
        with self.ack.open("xb") as spool, subprocess.Popen(
                args, cwd=self.directory, env=binary.environment(), stdin=subprocess.PIPE,
                stdout=spool, stderr=subprocess.PIPE) as writer:
            sent = False

            def release():
                nonlocal sent
                require(not sent, "dispatch already consumed")
                sent = True
                writer.communicate(plan, timeout=60)
                os.fsync(spool.fileno())
                sync_parent(self.ack)
                require(binary.fingerprint() == binary.version, "FA changed during commit")
                require(writer.returncode == 0, f"commit exit {writer.returncode}, retain writer response")

            try:
                yield writer, release
            finally:
                if writer.poll() is None:
                    writer.kill()
                    writer.wait()

    def recover(self, principal):
        with self.observe(principal) as outcome:
            return outcome

    @contextmanager
    def observe(self, principal):
        """Hold the dispatch lock through any subsequent reads of the same books."""
        # The lock only serializes observers. Failure to find an entry never
        # establishes that the original FA writer has been fenced.
        with self.pending.open("rb") as lock:
            fcntl.flock(lock, fcntl.LOCK_EX)
            self.check_scope(principal)
            x = self.expected
            kind, entry = self.read("entry", "lookup", principal, x["key"])
            require(kind == "entry" and entry["found"] is True and entry["vid"] == x["entry"]
                    and entry["proposal_digest"] == x["proposal_digest"]
                    and entry["effective_date"] == x["date"] and entry["class"] == "Original",
                    "conflicting durable posting")
            require(self.read("entry", "show", x["entry"]) == (kind, entry),
                    "key and entry identity disagree")
            if not self.ack.is_file():
                raise Indeterminate("missing plan acknowledgement")
            raw = self.ack.read_bytes()
            if not raw.endswith(b"\n"):
                raise Indeterminate("incomplete plan acknowledgement")
            receipt = validate_reply(raw, x)
            require(all(entry[k] == receipt[k] for k in ("entry_digest", "recorded_at")),
                    "retained acknowledgement differs from published entry")
            kind, feed = self.read("subledger", "verify-feed", x["entry"])
            evidence, = x["evidence"]
            require(kind == "external_subledger_reconciled" and feed["reconciled"] is True
                    and feed["entry"] == x["entry"] and feed["recorded_at"] == receipt["recorded_at"]
                    and feed["batch_key"] == x["key"] and feed["effective_date"] == x["date"]
                    and feed["feed"] == "fpline" and feed["review"] == x["review"]
                    and feed["reviewer"] == x["reviewer"]
                    and feed["detail_rows"] == x.get("detail_rows", len(x["legs"]))
                    and all(feed[k] == evidence[k] for k in ("document_oid", "doc_commit"))
                    and sorted(map(encode, feed["summary_legs"])) == sorted(map(encode, x["legs"])),
                    "durable source, reviewer or register mismatch")
            if "transport" in x:
                event, workpaper = self.read("document", "read", feed["document_oid"])
                require(event == "document_read" and workpaper["view"] == "full"
                        and workpaper["oid"] == feed["document_oid"]
                        and workpaper["doc_commit"] == feed["doc_commit"]
                        and workpaper["kind"] == "Workpaper" and workpaper["grade"] == "AgentUpload"
                        and hashlib.sha256(bytes.fromhex(workpaper["bytes_hex"])).hexdigest()
                        == x["native_sha256"], "FA retained a different transportation workpaper")
            # Keep the native ledger and subledger observations alongside the
            # writer's raw acknowledgement. On restart, compare fresh reads.
            proof = self.base.with_suffix(".reconciled.json")
            verified = dict(entry=entry, feed=feed)
            if proof.exists():
                require(proof.read_bytes() == encode(verified), "changed reconciliation evidence")
            else:
                save(proof, verified)
            if self.receipt.exists():
                require(self.receipt.read_bytes() == encode(receipt), "different final receipt")
                yield receipt, False
                return
            # A monitor must never mistake a partial file for a final receipt.
            # Retain the staged bytes across a crash and link exactly once.
            ready = self.base.with_suffix(".verified")
            if ready.exists():
                require(ready.read_bytes() == encode(receipt), "different staged receipt")
            else:
                save(ready, receipt)
            os.link(ready, self.receipt)
            sync_parent(self.receipt)
            yield receipt, True


class Executable:
    """Bind one executable snapshot per run, independent of concurrent FA builds."""
    def __init__(self, directory, source, name, pin, digest):
        require(re.fullmatch(r"[a-z0-9-]+", name), "invalid executable name")
        require(re.fullmatch(r"[0-9a-f]{64}", pin or ""), f"{name} pin required")
        self.path = directory / name
        self.pin = pin
        self.home = directory
        require(source.is_file() and os.access(source, os.X_OK), f"{name} unreachable")
        # Each restart needs a private executable, even for a single lookup.
        # On APFS clone the bytes within the same volume to avoid copying
        # hundreds of MB per observer. Always verify the resulting snapshot.
        if sys.platform == "darwin" and source.stat().st_dev == directory.stat().st_dev:
            require(not os.path.lexists(self.path), "executable snapshot already present")
            subprocess.run(["/bin/cp", "-cn", source.resolve(), self.path], check=True, timeout=60)
            require(not self.path.is_symlink() and self.path.is_file()
                    and not source.samefile(self.path), "unisolated snapshot")
        else:
            with source.open("rb") as original, self.path.open("xb") as copy:
                shutil.copyfileobj(original, copy, 1024 * 1024)
        require(hmac.compare_digest(digest(str(self.path)), "blake3:" + pin), f"{name} pin_mismatch")
        self.path.chmod(0o500)
        self.version = self.fingerprint()

    def fingerprint(self):
        st = self.path.stat()
        return st.st_dev, st.st_ino, st.st_size, st.st_mtime_ns, st.st_ctime_ns

    def environment(self):
        return {"HOME": str(self.home), "LANG": "C", "TZ": "UTC",
                "TMPDIR": str(self.home), "PATH": os.defpath}

    def run(self, args, directory, stdin=b""):
        require(self.fingerprint() == self.version, "executable changed")
        result = subprocess.run(
            [self.path, *args], cwd=directory, input=stdin, capture_output=True,
            env=self.environment(),
            timeout=60, check=False,
        )
        require(self.fingerprint() == self.version, "executable changed during request")
        require(len(result.stdout) <= 16 * 1024 * 1024, "oversize response")
        return result

    @contextmanager
    def writer(self, book):
        """Own the daemon and lease only for this newly created scratch book."""
        require(self.fingerprint() == self.version, "changed daemon binary")
        require(book.path.is_relative_to(self.home) and not (book.path / "fad.sock").exists(),
                "book already served or outside run")
        with (book.directory / "daemon.stderr").open("xb") as err, subprocess.Popen(
            [self.path, "serve", "--book", book.path, "--files-root", book.directory, "--json"],
            stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=err,
            cwd=book.directory, env=self.environment(),
        ) as child:
            try:
                with selectors.DefaultSelector() as ready:
                    ready.register(child.stdout, selectors.EVENT_READ)
                    require(ready.select(30), "daemon startup timeout")
                line = os.read(child.stdout.fileno(), 65536)
                persist(book.directory / "daemon.ndjson", line)
                event = json.loads(line, object_pairs_hook=unique)
                require(event["event"] == "fad_serving" and event["data"]["dir"] == str(book.path),
                        "wrong daemon destination")
                status = self.run(["status", "--book", book.path, "--json"], book.directory)
                require(status.returncode == 0 and json.loads(status.stdout)["data"]["serving"] is True,
                        "daemon not serving")
                yield
                stop = self.run(["stop", "--book", book.path, "--json"], book.directory)
                require(stop.returncode == 0 and child.wait(timeout=30) == 0, "daemon stop failed")
                require(self.fingerprint() == self.version, "FA daemon changed during run")
            finally:
                if child.poll() is None:
                    child.terminate()
                    try:
                        child.wait(timeout=5)
                    except subprocess.TimeoutExpired:
                        child.kill()
                        child.wait()


class SandboxBook:
    """Fresh simulation only. No option to target an existing operator book."""
    def __init__(self, binary, directory):
        directory.mkdir(mode=0o700)
        self.directory = directory
        self.path = directory / "book"
        self.binary = binary
        self.id = None
        self.ordinal = 0
        data = self.one("book", "create", "--name", "Synthetic", "--entity",
                        "ENT-RC1:Synthetic:USD", event="book_created")
        require(data["book_id"] == self.id, "book ID differs from envelope")

    def call(self, *args, principal="operator", expected_exit=0):
        self.ordinal += 1
        result = self.binary.run([*args, "--book", self.path, "--json"], self.directory)
        persist(self.directory / f"{self.ordinal:04}.ndjson", result.stdout)
        records = [json.loads(line, object_pairs_hook=unique) for line in result.stdout.splitlines()]
        require(records, f"{args[:2]} empty reply, exit {result.returncode}")
        for record in records:
            check_envelope(record, result.returncode, principal)
        if result.returncode != expected_exit:
            err = records[-1]["data"]
            if (args[:2] == ("chart", "import") and result.returncode == 3
                    and records[-1]["event"] == "error" and records[-1]["book"] == self.id
                    and err.get("exit") == 3 and err.get("refusal_id")):
                raise ChartRefused(err["refusal_id"])
            raise Refusal(f"{args[:2]} exit {result.returncode} {err.get('refusal_id')} "
                          f"{err.get('message')} {err.get('fix')}")
        for record in records:
            if self.id is None:
                require(re.fullmatch(r"[0-9a-f]{32}", record["book"]), "bad book identifier")
                self.id = record["book"]
            require(record["book"] == self.id, f"{args[:2]} wrong book")
        return records

    def one(self, *args, event=None, **kwargs):
        record, = self.call(*args, **kwargs)
        require(event is None or record["event"] == event,
                f"wanted {event}, received {record['event']}")
        return record["data"]

    def commit_once(self, path, expectation, *, external_feed, closed_adjustment=False):
        slot = expectation["entry"]
        require(re.fullmatch(r"[0-9a-f]{32}", slot), "bad destination vertex")
        require(expectation["book"] == self.id and expectation["pin"] == self.binary.pin
                and expectation["principal"] == "operator", "dispatch scope mismatch")
        # External feeds need the stricter FeedSlot evidence checks. An
        # ordinary post uses only the posting authority bound into its plan.
        require(external_feed is False, "use FeedSlot for external feeds")
        flags = ()
        if closed_adjustment:
            require(expectation["class"] == "Adjusting" and expectation["approval"]
                    and expectation["approved_digest"] == expectation["proposal_digest"]
                    and expectation["key"].startswith("fpline1:sim.")
                    and hashlib.sha256(path.read_bytes()).hexdigest() == expectation["plan_sha256"],
                    "unapproved or altered simulation adjustment")
            flags = ("--grant", "post_closed", "--yes")
        save(self.directory / (slot + ".pending"), dict(expectation, external_feed=external_feed))
        try:
            result = self.one("commit", "--plan", path, *flags, event="plan_committed")
            require(result["vid"] == slot and result["already_recorded"] is False
                    and result["period"] == expectation["period"]
                    and all(result[k] == expectation[k] for k in ("plan_digest", "certificate_digest")),
                    "receipt differs from authorized plan")
            save(self.directory / (slot + ".receipt"), result)
            return result
        except (OSError, ValueError, KeyError, TypeError, subprocess.SubprocessError) as exc:
            raise Refusal(f"Indeterminate {slot}, retain pending record and do not retry") from exc
