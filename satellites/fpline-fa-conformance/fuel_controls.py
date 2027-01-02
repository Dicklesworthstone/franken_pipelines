"""Independent controls for simulated fuel settlements. No posting or book access."""
from collections import Counter, defaultdict
import csv
from datetime import date
import hashlib
import hmac
import io
import json
import re
import subprocess
import sys
import time

from monthly import encode, require, unique
from fa_process import persist

# Review the entire Python import closure together, with the imports inside
# functions. A manifest-supplied revision alone cannot detect a locally
# modified reader or currency scale.
REVISION = "9c201c9174ed1ac5fe646d751e4fc713a3ec3473"
PINS = {
    "scripts/forensic_intake.py": "e5c893146275d7530a2cc1ba12874e9fb1efcb66ae1aee817f08afa4978bfb64",
    "scripts/plaintext_oracle.py": "0e8d8ea4c5a5ba2dd762fe9e4178205b4b61ce7837523cccbb9fff8eee1b8c8e",
    "scripts/public_ledger.py": "e44269ab333cd36e61e8cc40d0d54f8bec75c6d7d11d4581d18b0435e8870af7",
    "scripts/public_ledger_source.py": "b9cc4046f14d55715edb527a53bdc7e290a48bc9a31b78ceec61ace4e0bfed67",
    "tools/public-data/oklahoma_gl.py": "beb48299d25f98d8c1d84176ad651a5d1fe78a6382dbb7696ca9b2a65bb62110",
    "scripts/blmis_analytics.py": "35232886f261d956194a5972fa39533e97590f05cc49b8613477f4af3c203412",
    "scripts/blmis_magnify.py": "3e7472824db49d9548c8ca96cc7298ad80a3f287c508ecaacdf7617e1573b85c",
    "scripts/blmis_magnify_replay.py": "738270375ea0e9dd7e458431d99b5c1cb9b92f7b6a1501246fdd50d4a7730b03",
    "scripts/blmis_replay.py": "b07943f767a51efe1b8aea81b1e125f5b46263409a3595a44a738fb4774624d0",
    "scripts/blmis_source.py": "3a02f497dd30fc7cc3cf98da5b6d2a212a8aa6e4ee6c707622f98a74a3f04372",
    "scripts/blmis_square_one.py": "666c6eb66428a729142c823f7681a289e9374f066e97748893f57ce87cbbcfe1",
    "scripts/blmis_square_one_replay.py": "73fa426591a6bf294c95150340a2136bae65c8b23d432304b6995a899d5e4d27",
    "scripts/forensic_case_run.py": "c460c69db723a81fb9ca474e8e8797d64b9944464811db4e6f833eb3ac2488b3",
    "scripts/house_disbursements_replay.py": "8e79da7bb28ebb951cc7f0c020abc907dc9df94211c2f0d83369e32650bd9d7a",
    "scripts/native_document_readback.py": "22157b96fc3713c62b3b5bee544207892036c4273d405e3bd66ea9678b78c1d6",
    "scripts/public_ledger_portable_proof.py": "e9a8d9001e1fc8cf277913828fac4f56523400d3a0f2f2093504162c63ff1fb3",
    "tools/public-data/house_disbursements.py": "63122c72f90eb2c1a1759d9e032452271ab817f76274c33fc7f5f64abf92fbc0",
    "tools/public-data/public_spend.py": "b8142a53f45d395e5fed2ce588b4aeda91708c0e85caf8e08c8845f0fbb46c1a",
    "tools/public-data/run_live.py": "5570c4996796b8792c865eaecb92570bc20884fb61dd6356ddd190acb27aa969",
    "registries/units.toml": "281dd87b83c6601bed1c99362e2bf5eb12b2d7a02339b53e2457e23d28762488",
}
HEADER = "path table start end account legal_entity legal_entity_vid unit postings debit_minor credit_minor".split()
GL = ["Entry ID", "Date", "Account", "Entity", "Debit", "Credit", "Currency", "Memo"]


def sha(raw):
    return hashlib.sha256(raw).hexdigest()


def csv_bytes(rows):
    stream = io.StringIO(newline="")
    csv.writer(stream, lineterminator="\n").writerows(rows)
    return stream.getvalue().encode()


def checked_reader(script, revision):
    require(revision == REVISION, "unreviewed FA source revision")
    require(script.is_absolute() and script.is_file(), "supply FPLINE_FA_INTAKE")
    script = script.resolve()
    root = script.parents[1]
    require(script == root / "scripts/forensic_intake.py", "wrong FA tool")
    for name, digest in PINS.items():
        path = root / name
        require(path.is_file() and sha(path.read_bytes()) == digest, "FA source pin mismatch " + name)
    return script


def controls(legs, start, end, locator):
    """Bind the export locator after the expected source postings are frozen."""
    first, last = date.fromisoformat(start), date.fromisoformat(end)
    require(first <= last, "backward activity period")
    cells = defaultdict(lambda: [0, 0, 0])
    for entry, when, account, entity, unit, signed, tracker, boundary in legs:
        require(first <= date.fromisoformat(when) <= last, "uncovered leg " + entry)
        require(type(signed) is int and signed != 0, "invalid gross leg")
        cell = cells[account, entity, unit]
        cell[0] += 1
        cell[1 if signed > 0 else 2] += abs(signed)
    return [[locator, "csv", start, end, account, entity, "", unit, *row]
            for (account, entity, unit), row in sorted(cells.items())]


def journal(legs):
    rows = [GL]
    for entry, when, account, entity, unit, signed, tracker, boundary in legs:
        require(type(signed) is int and signed, "invalid signed amount")
        major, minor = divmod(abs(signed), 100)
        amount = f"{major}.{minor:02d}"
        rows.append([entry, when, account, entity, amount if signed > 0 else "",
                     amount if signed < 0 else "", unit, tracker + "/" + boundary])
    return csv_bytes(rows)


def read_legs(raw):
    """Inspect the same two-decimal synthetic export that FA inventories."""
    rows = csv.reader(io.StringIO(raw.decode("utf8"), newline=""), strict=True)
    require(next(rows, None) == GL, "wrong journal header")
    legs = []
    for entry, when, account, entity, dr, cr, unit, memo in rows:
        require(bool(dr) != bool(cr) and re.fullmatch(r"(?:0|[1-9][0-9]*)\.[0-9]{2}", dr or cr),
                "wrong gross amount or side")
        tracker, boundary = memo.split("/")
        signed = int((dr or cr).replace(".", "")) * (1 if dr else -1)
        require(signed, "zero journal leg")
        legs.append([entry, when, account, entity, unit, signed, tracker, boundary])
    return legs


class SourceControls:
    """Authenticate the independent population, including nonposting trackers.

    The session key belongs to the synthetic test driver. Never derive a control
    from the candidate ledger or treat this signature as operator approval.
    """
    def __init__(self, directory, key, population, legs, period, locator):
        require(len(key) >= 32 and population and legs, "incomplete source controls")
        require(len({p[0] for p in population}) == len(population), "repeated source control")
        body = encode(dict(population=population, legs=legs, period=period))
        self.path = persist(directory / "sources.json", body)
        self.signature = hmac.digest(key, b"fpline.synthetic.fuel.v1\0" + body, "sha256")
        self.locator = locator
        rows = controls(legs, *period, locator)
        raw = csv_bytes([HEADER, *rows])
        self.csv = persist(directory / "controls.csv", raw)
        self.pin = sha(raw)

    def read(self, key):
        body = self.path.read_bytes()
        require(hmac.compare_digest(self.signature, hmac.digest(
            key, b"fpline.synthetic.fuel.v1\0" + body, "sha256")), "source authentication failed")
        data = json.loads(body, object_pairs_hook=unique)
        rows = controls(data["legs"], *data["period"], self.locator)
        require(self.pin == sha(csv_bytes([HEADER, *rows])) == sha(self.csv.read_bytes()),
                "activity control changed")
        return data

    def first_difference(self, key, population, legs):
        return self._difference(self.read(key), population, legs)

    @staticmethod
    def _difference(expected, population, legs):
        """Find the earliest disagreement across nonposting sources and GL legs.

        Use the source before its postings only for the same date and ID.
        Row order never breaks a tie or cancels a duplicated posting.
        """
        candidates = []
        for rank, (name, actual) in enumerate((("population", population), ("legs", legs))):
            wanted = Counter(map(tuple, expected[name]))
            found = Counter(map(tuple, actual))
            delta = (wanted - found) + (found - wanted)
            if delta:
                first = min(delta, key=lambda r: (r[1], r[0], r[2:]))
                candidates.append((first[1], first[0], rank, name, first[2]))
        if not candidates:
            return None
        _, entry, _, name, field = min(candidates)
        return name, entry, field

    @staticmethod
    def _drill(expected, population, legs, locations, first):
        """Keep both sides of the first difference, even when one side is absent."""
        if first is None:
            return None
        kind, entry, field = first
        # The compiler reserves the -R suffix for a correction's reversal.
        # A population fault can affect both the reversal and the new amount.
        source = entry.removesuffix("-R") if kind == "legs" else entry
        entries = {entry} if kind == "legs" else {source, source + "-R"}
        return dict(kind=kind, field=field, source=source, entry=entry,
                    expected_sources=[p for p in expected["population"] if p[0] == source],
                    observed_sources=[p for p in population if p[0] == source],
                    expected_legs=[r for r in expected["legs"] if r[0] in entries],
                    observed_legs=[dict(row=n, leg=r) for n, r in zip(locations, legs, strict=True)
                                   if r[0] in entries])

    def reconcile(self, reader, directory, key, population):
        """A clean aggregate report alone cannot settle source coverage."""
        expected = self.read(key)
        population = [list(row) for row in population]
        path = directory / self.locator
        require(path.parent == directory and not path.is_symlink() and path.is_file()
                and path.stat().st_size <= 16 * 1024 * 1024, "invalid fuel export")
        raw = path.read_bytes()
        legs = read_legs(raw)
        diff = self._difference(expected, population, legs)
        report, base = reader.compare(directory, self.csv, self.pin, (0, 8))
        comparison_exec = reader.last
        digest = sha(raw)
        locations = reader.source_rows(directory, base, self.locator, digest, legs)
        drill = self._drill(expected, population, legs, locations, diff)
        require(report["event"] == "forensic_controls" and path.read_bytes() == raw,
                "source or comparison unavailable")
        self.read(key)
        matched = (diff is None and report["status"] == "matched" and report["exit"] == 0
                   and report["coverage"] == {"included_tables": 1, "included_legs": len(legs)})
        return dict(matched=matched, first=diff, drill=drill, export_sha256=digest,
                    report=report, base=base, comparison_exec=comparison_exec)


class Intake:
    """Run only the reviewed reader, with manifest and unit pins on all followups."""
    def __init__(self, script, revision):
        self.script = checked_reader(script, revision)
        self.last = None

    def run(self, directory, args=(), expected=0):
        checked_reader(self.script, REVISION)
        cmd = [sys.executable, "-B", "-E", "-s", "-S", str(self.script), str(directory), *args]
        start = time.monotonic_ns()
        result = subprocess.run(cmd, capture_output=True, timeout=30, cwd=directory, check=False)
        self.last = (cmd, result.returncode, (time.monotonic_ns() - start) / 1e6)
        allowed = (expected,) if isinstance(expected, int) else expected
        last = result.stderr.decode("utf8", "replace").strip().splitlines()[-1:]
        require(result.returncode in allowed,
                f"intake exited {result.returncode}, expected {expected}: {' '.join(last)}")
        data = json.loads(result.stdout, object_pairs_hook=unique)
        require(data.get("exit", result.returncode) == result.returncode, "inconsistent intake exit")
        return data

    def compare(self, directory, control, pin, expected=0):
        inventory = self.run(directory)
        require(inventory["units_sha256"] == PINS["registries/units.toml"], "unreviewed units")
        base = ["--expect-manifest", inventory["manifest_sha256"], "--expect-units", inventory["units_sha256"]]
        report = self.run(directory, [*base, "--controls", str(control), "--expect-controls", pin], expected)
        if report["event"] == "forensic_controls":
            require(report["controls_sha256"] == pin and report["manifest_sha256"] == base[1]
                    and report["units_sha256"] == base[3] and report["next_argv"] is None,
                    "incomplete or unbound activity comparison")
        return report, base

    def source_rows(self, directory, base, locator, digest, legs):
        """Bind every local memo to the corresponding physical FA source row.

        A repeated ID or one missing side can exclude a whole table from
        gross controls. The file selector still includes the original rows.
        """
        detail = self.run(directory, [*base, "--file=" + locator])
        require(detail["event"] == "forensic_source" and detail["manifest_sha256"] == base[1]
                and detail["units_sha256"] == base[3], "unbound source inventory")
        file, = detail["files"]
        table, = file["tables"]
        require(file["path"] == locator and file["sha256"] == digest
                and file["selector_argv"]["file"] == ["--file=" + locator]
                and table["name"] == "csv" and table["row_count"] == len(legs)
                and table["role"] == ("ledger" if legs else "unresolved"), "wrong fuel source")
        locations = []
        for number, (row, leg) in enumerate(zip(table["rows"], legs, strict=True), 2):
            entry, when, account, entity, unit, signed, _, _ = leg
            require((row["row"], row["entry_id"], row["date"], row["account"], row["legal_entity"],
                     row["unit"], row["signed_minor"]) == (number, entry, when, account, entity, unit, str(signed)),
                    "fuel source row mismatch")
            locations.append(row["row"])
        return locations

    def trace(self, directory, base, cell, entry_id):
        selector = cell["selector_argv"]
        require(len(selector) == 2 and selector[0].startswith("--cell=")
                and selector[1] == "--dates=" + cell["start"] + ".." + cell["end"], "wrong cell selector")
        detail = self.run(directory, [*base, *selector])
        leg = next((r for r in detail["legs"] if r["entry_id"] == entry_id), None)
        require(leg and leg["selector_argv"] == ["--entry=" + entry_id], "missing source selector")
        return self.entry(directory, base, entry_id)

    def entry(self, directory, base, entry_id):
        """Drill into a source even if the aggregate has no changed cell."""
        entry = self.run(directory, [*base, "--entry=" + entry_id])
        group, = entry["groups"]
        require(len(group["legs"]) == 2 and all(r["entry_id"] == entry_id for r in group["legs"]),
                "incomplete source entry")
        return group["legs"]
