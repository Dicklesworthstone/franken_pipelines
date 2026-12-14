"""BD-196 isolated FA CLI transport, used exclusively by the satellite."""
from contextlib import contextmanager
import hmac
import json
import os
import re
import shutil
import selectors
import subprocess


class Refusal(ValueError):
    pass


class ChartRefused(Refusal):
    """An actual FA chart law refusal, distinct from invocation or pin failures."""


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
    parent = os.open(path.parent, os.O_RDONLY)
    try:
        os.fsync(parent)
    finally:
        os.close(parent)
    return path


def encode(value):
    return json.dumps(value, ensure_ascii=False, allow_nan=False, separators=(",", ":"),
                      sort_keys=True).encode()


def save(path, value):
    return persist(path, encode(value))


class Executable:
    """Bind one executable snapshot per run, independent of concurrent FA builds."""
    def __init__(self, directory, source, name, pin, digest):
        require(re.fullmatch(r"[a-z0-9-]+", name), "invalid executable name")
        require(re.fullmatch(r"[0-9a-f]{64}", pin or ""), f"{name} pin required")
        self.path = directory / name
        self.pin = pin
        self.home = directory
        require(source.is_file() and os.access(source, os.X_OK), f"{name} unreachable")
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
        if result.returncode != expected_exit:
            err = records[-1]["data"]
            if (args[:2] == ("chart", "import") and result.returncode == 3
                    and records[-1]["event"] == "error" and records[-1]["book"] == self.id
                    and err.get("exit") == 3 and err.get("refusal_id")):
                raise ChartRefused(err["refusal_id"])
            raise Refusal(f"{args[:2]} exit {result.returncode} {err.get('refusal_id')} "
                          f"{err.get('message')} {err.get('fix')}")
        for record in records:
            require(record["v"] == 1 and record["authority"]["principal"] == principal,
                    f"{args[:2]} unexpected envelope or principal")
            require((record["event"] == "error") == bool(expected_exit),
                    f"{args[:2]} inconsistent exit and event")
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

    def commit_once(self, path, expectation, *, external_feed=True):
        slot = expectation["entry"]
        require(re.fullmatch(r"[0-9a-f]{32}", slot), "bad destination vertex")
        require(expectation["book"] == self.id and expectation["pin"] == self.binary.pin
                and expectation["principal"] == "operator", "dispatch scope mismatch")
        # Persist before sending. No retry, alternate principal or replan on ambiguity.
        # A feed reads retained source detail. An ordinary post only needs
        # posting authority. FA binds the effective capability into the plan.
        grants = ("--grant", "read") if external_feed else ()
        save(self.directory / (slot + ".pending"), dict(expectation, external_feed=external_feed))
        try:
            result = self.one("commit", "--plan", path, *grants, event="plan_committed")
            require(result["vid"] == slot and result["already_recorded"] is False
                    and result["period"] == expectation["period"]
                    and all(result[k] == expectation[k] for k in ("plan_digest", "certificate_digest")),
                    "receipt differs from authorized plan")
            save(self.directory / (slot + ".receipt"), result)
            return result
        except (OSError, ValueError, KeyError, TypeError, subprocess.SubprocessError) as exc:
            raise Refusal(f"Indeterminate {slot}, retain pending record and do not retry") from exc
