"""Replay BD-138 through the real CLI. Every source is a design fixture."""
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import time

import cargo_parent
import testlog_v1 as tl

ROOT = Path(__file__).resolve().parents[2]
BEAD = "BD-138"
GATE = "GATE-CAP-01"
STAGE = GATE + "/M4/posted-index"
PROBE = "e2e_bd_138"
CLEAN = dict(LANG="C", TZ="UTC")
CID = {"s01": "C000516", "s02": "C000060"}
DATES = {"s01": ["2028-03-31", "2029-10-31", "2029-10-31"],
         "s02": ["2028-06-01", "2028-09-30", "2029-09-30"]}
FILES = {
    "stack_lock": "franken-stack.lock", "registry": "registries/refusals.toml",
    "gates": "registries/gates.toml", "format": "tests/e2e/testlog_v1.py",
    "script": "tests/e2e/bd138_cr_pilot.sh", "driver": "tests/e2e/bd138_cr_pilot.py",
    "s01": "fixtures/wp15/gtn_ioc_design.raw", "s02": "fixtures/wp15/nng_c000060_20261001.raw",
    "s03": "fixtures/wp15/keystone_committed_design.csv", "p313": "fixtures/wp15/firm_313_design.csv",
    "tariff": "crates/fpline-filing/fuzz/corpus/etariff_xml/synthetic_export.xml",
    "right_schema": "crates/fpline-cli/catalog/firm-right-show.schema.json",
    "events_schema": "crates/fpline-cli/catalog/firm-event-list.schema.json",
}
SHA = {
    "s01": "765a00557822abf2d85f20a8d085154daf53efa76c6a8edd38737ffcd6948a2e",
    "s02": "b0299d6de7582b3567f5cbfe3197d86eb8c9f1b647b96d0332525d621eef0002",
    "s03": "a37e4a329b3036d139cc2d198930efa9efa685bf2ea946dd25a129eb70cf5afa",
    "p313": "8d886d8415dbf8da98df2885123e7359ad0cce66c211cd095e16219f9a373407",
}
CANARIES = frozenset((*CID.values(), "west.invalid", "north.invalid", "Basin, One", "Example One",
                      "Synthetic tariff", "Fixture Operator", "Keystone", "C900001", "C900002"))
FAULTS = {
    "key": (342, "keyless"), "archive": (340, "route"), "filer": (242, "filer_scope"),
    "expiry": (151, "expiry"),
    "substitution": (614, "receipt"), "field": (344, "series"), "unknown": (340, "terms"),
    "missing": (201, "coverage"), "future": (208, "anchor"), "narrow": (344, "value_only"),
    "revoked": (344, "disclosure"),
    "revoked_future": (344, "cut_disclosure"), "revoked_right": (344, "right_disclosure"),
}
INGEST = {
    "s01": [("capture", 3), ("key", 342), ("archive", 340), ("filer", 242), ("index", 4), ("expiry", 151),
            ("join", 4), ("substitution", 614), ("load", 3), ("replay", 3), ("restart", 1)],
    "s02": [("capture", 3), ("key", 342), ("archive", 340), ("filer", 242), ("index", 11),
            ("join", 4), ("substitution", 614), ("load", 3), ("replay", 3), ("restart", 1)],
    "s03": [("capture", 2), ("join", 4), ("field", 344), ("replay", 2)],
}
UNKNOWN = {"state": "unknown"}


def require(condition, rule="V-13"):
    if not condition:
        raise AssertionError(rule)


def unique(pairs):
    result = dict(pairs)
    require(len(result) == len(pairs), "V-02")
    return result


def decode(data):
    return json.loads(data, object_pairs_hook=unique, parse_constant=lambda _: require(False, "V-02"))


def read_env(key):
    return decode(os.environ["FPLINE_BD138_" + key])


def digest(obj):
    return tl.blake3_bytes(json.dumps(obj, sort_keys=True, separators=(",", ":"), ensure_ascii=False).encode())


def startup():
    smoke = os.getenv("FPLINED_BIN") == "/usr/bin/false" and not os.getenv("FPLINE_BD138_PROBE")
    programs = {"fplined": os.environ["FPLINED_BIN"]}
    files = FILES.copy()
    library = None
    if smoke:
        bins = {"fplined": tl.blake3_file(programs["fplined"])}
    else:
        parent = cargo_parent.executable()
        require(parent == Path(os.environ["FPLINE_BD138_PROBE"]).absolute() and cargo_parent.profile_dir(parent)
                and parent.name.startswith(PROBE + "-"), "V-12")
        programs["fpline"] = os.environ["FPLINE_BIN"]
        for name, filename in programs.items():
            path = Path(filename).resolve(strict=True)
            require(path == parent.parent.parent / name and path.is_file() and os.access(path, os.X_OK), "V-12")
        # The Cargo parent pins both binaries with streaming BLAKE3 and
        # verifies the executed target again before issuing a CAS receipt.
        bins = read_env("BINS")
        require(set(bins) == {*programs, PROBE} and all(tl.BLAKE3_RE.fullmatch(x) for x in bins.values()), "V-12")
        files = read_env("FILES")
        require(all(files[k] == value for k, value in FILES.items()), "V-06")
        library = read_env("TRIALS")
        require(library["schema"] == "fpline.fault_library_v10/1"
                and library["library_name"] == "bd138-firm-v1", "V-10")
    pins = {}
    for name, filename in files.items():
        path = (ROOT / filename).resolve(strict=True)
        require(path.is_relative_to(ROOT) and path.is_file(), "V-06")
        if name in SHA:
            require(sha256(path.read_bytes()).hexdigest() == SHA[name], "V-06")
        pins[name] = tl.blake3_file(str(path))
    pins["fixtures"] = tl.blake3_bytes("\n".join(pins[k] for k in ("s01", "s02", "s03", "tariff", "p313")).encode())
    pins.update({"bin:" + k: v for k, v in bins.items()})
    if library:
        pins.update(mutation_library=library["library_digest"],
                    mutation_cas="blake3:" + os.environ["FPLINE_BD138_CAS"])
    revision, _ = tl.commit_digest(str(ROOT), list(pins.values()))
    if revision != "snapshot":
        for args in (["ls-files", "--error-unmatch", "--"], ["diff", "--quiet", revision, "--"]):
            if subprocess.run(["git", *args, *files.values()], cwd=ROOT, capture_output=True,
                              timeout=30, check=False).returncode:
                revision = "snapshot"
                break
    if revision == "snapshot":
        revision += "-" + digest(pins).split(":")[1]
    pins["commit"] = tl.blake3_bytes(revision.encode())
    return programs, pins, revision, library


class Evidence:
    def __init__(self, programs, pins, revision, library):
        self.programs, self.pins, self.library = programs, pins, library
        self.writer = tl.TestlogWriter(BEAD, str(ROOT), __file__, "m1-gateway", pins, revision,
                                       replay_argv=["bash", FILES["script"]])
        self.registries = tl.TestlogRegistries(ROOT / "registries")
        self.schemas = {verb: decode((ROOT / FILES[key]).read_bytes())
                        for verb, key in (("firm.event.list", "events_schema"), ("firm.right.show", "right_schema"))}
        self.execs, self.faults, self.steps = set(), set(), set()
        self.inputs = {k: pins[k] for k in ("registry", "driver", "fixtures")}

    def emit(self, name, expected, observed, ms, execution=None, code=None, extra=None):
        require(name not in self.steps, "V-05")
        self.steps.add(name)
        ok = type(expected) is type(observed) and observed == expected
        inputs = dict(self.inputs, **(extra or {}))
        refusal = fault = None
        decision = "accepted" if ok else "indeterminate"
        if execution:
            self.execs.add(name)
            inputs["bin:" + execution["bin"]] = execution["bin_digest"]
        if code:
            key = f"FPLINE-REF-{code:03}"
            refusal = dict(code=key, title=self.registries.refusals[key]["name"])
        if name.startswith("fault."):
            self.faults.add(name)
            cls = name[6:]
            reason = cls.split("_", 1)[1]
            target, control = FAULTS[reason]
            require(expected == target and self.library["classes"][cls]["controls"] == [control], "V-10")
            fault = dict(library=self.library["library_digest"], trial=0,
                         control=control if ok else "missed", **{"class": cls})
            decision = "caught" if ok else "missed"
        self.writer.emit(step=name, gate=GATE, stage=STAGE, inputs=inputs,
                         seed=dict(kind="lab", value="138"), cmp_op="eq",
                         expected=dict(tl.capture_typed_value(expected), src="spec:" + BEAD),
                         observed=tl.capture_typed_value(observed),
                         verdict="PASS" if ok else "FAIL", decision=decision,
                         reason=None if ok else "Design comparison failed at " + name,
                         refusal=refusal, fault=fault, exec_rec=execution, elapsed_ms=ms)
        return ok

    def ingest(self, slot, trace):
        require(set(trace) == {"snapshot", "ff", "steps"} and len(trace["steps"]) == len(INGEST[slot]), "V-05")
        facts = trace["ff"]
        require(len(facts) == {"s01": 8, "s02": 15, "s03": 4}[slot] and facts == sorted(set(facts))
                and all(re.fullmatch("[0-9a-f]{64}", d) for d in [trace["snapshot"], *facts]), "V-06")
        self.inputs = {slot: self.pins[slot], "snapshot": "blake3:" + trace["snapshot"],
                       "driver": self.pins["driver"], "registry": self.pins["registry"],
                       **{f"ff_{i:03}": "blake3:" + d for i, d in enumerate(facts)}}
        if slot in CID:
            self.inputs.update({k: self.pins[k] for k in ("p313", "tariff")})
        for (name, expected), (got, observed, us) in zip(INGEST[slot], trace["steps"]):
            require(name == got and type(observed) is int and type(us) is int and us >= 0, "V-05")
            fault = name in FAULTS
            step = f"fault.{slot}_{name}" if fault else f"ingest.{slot}.{name}"
            self.emit(step, expected, observed, us / 1000, code=observed if fault else None)

    def run(self, program, args, slot=None, socket="service"):
        env = {k: os.environ[k] for k in ("PATH", "LD_LIBRARY_PATH", "DYLD_FALLBACK_LIBRARY_PATH", "TMPDIR")
               if k in os.environ}
        env.update(CLEAN)
        if slot:
            work = Path(os.environ["FPLINE_BD138_DIR"]) / slot
            env.update(FPLINE_SOCKET=str(work / socket),
                       FPLINE_CREDENTIAL_FILE=str(work / "auth"))
        start = time.monotonic_ns()
        p = subprocess.run([self.programs[program], *args], cwd=ROOT, env=env,
                           check=False, capture_output=True, timeout=45)
        ms = (time.monotonic_ns() - start) / 1e6
        env_obj = None
        if slot:
            require(len(p.stdout.splitlines()) == 1 and not p.stderr, "V-11")
            env_obj = decode(p.stdout)
        # The public argument list omits real issuer identifiers. Bind the
        # actual argument tokens separately. Never put a session in argv.
        redacted = ["$" + slot if arg in CID.values() else arg for arg in args]
        rc = p.returncode
        run = dict(bin=program, bin_digest=self.pins["bin:" + program], argv=[program, *redacted],
                   env=CLEAN, exit=rc if rc >= 0 else None, signal=-rc if rc < 0 else None,
                   outcome="envelope" if env_obj else ("exit_no_envelope" if rc >= 0 else "signal"),
                   envelope_digest=digest(env_obj) if env_obj else None,
                   envelope_event=env_obj["event"] if env_obj else None,
                   anchor_before=None, anchor_after=None, certs=[])
        return p, env_obj, run, ms

    def cli(self, slot, step, args, fault=None):
        argv = ["--json", "firm", *args]
        socket = {"narrow": "narrow", "revoked": "revoke"}.get(fault, "service")
        p, envelope, run, ms = self.run("fpline", argv, slot, socket)
        require(envelope["v"] == 1 and envelope["mode"] == "shadow"
                and envelope["verb"] == "firm." + ".".join(args[:2]))
        data = envelope["data"]
        require(type(data) is dict and data.get("untrusted") == [])
        if envelope["event"] == "result":
            shape = self.schemas[envelope["verb"]]
            require(shape["$id"] == "urn:fpline:" + envelope["verb"] + ":output:1")
            require(set(shape["required"]) <= set(data) <= set(shape["properties"])
                    and shape["properties"]["untrusted"]["maxItems"] == 0)
        data = {k: v for k, v in data.items() if k != "untrusted"}
        code = 0
        if envelope["event"] == "refusal":
            ref = envelope["refusal"]
            require(not data and ref["title"] == self.registries.refusals[ref["code"]]["name"], "V-09")
            code = int(ref["code"].removeprefix("FPLINE-REF-"))
            require(p.returncode == self.registries.refusals[ref["code"]]["exit"])
            require(not any(k in p.stdout for k in (b"CTR-", b"0001250", b"000900", b"1250.50",
                        b"00420", b"ff_", b"0000750", b"cr_", b"pev_", b"SYS-GAS-")), "V-14")
        else:
            require(envelope["event"] == "result" and envelope["refusal"] is None and p.returncode == 0)
        name = f"fault.{slot}_{fault}" if fault else f"exec.{slot}.{step}"
        expected = FAULTS[fault][0] if fault else 0
        require(self.emit(name, expected, code, ms, run, code, {"argv_digest": digest(["fpline", *argv])}))
        return data, envelope["anchor"]

    def finish(self, path):
        stage = Path(tempfile.mkdtemp(prefix=".bd138-", dir=path.parent)) / "pilot.ndjson"
        report = self.writer.finish_and_write(str(stage))
        disk = stage.read_bytes()
        raw, trace = tl.validate_log_bytes(disk, expected_bead=BEAD, expected_bin_digests=self.writer.required_bins,
                                         log_path=stage, fault_library=self.library, registries=self.registries,
                                         canaries=CANARIES, require_exec_steps=frozenset(self.execs),
                                         require_fault_steps=frozenset(self.faults))
        require(raw == report["log_digest"] and trace == report["trace_digest"], "V-06")
        if report["verdict"] != "PASS":
            os.link(tl.crash_pack_path(stage, self.writer.run_id), tl.crash_pack_path(path, self.writer.run_id))
        else:
            require(len(self.execs) == 31 and len(self.steps) == 56 and len(self.faults) == 24, "V-05")
            require(self.faults == {"fault." + k for k in self.library["classes"]}, "V-10")
        os.link(stage, path)
        print(tl.canonical_json(dict(report, log_path=str(path), eligible=False)))
        return 0 if report["verdict"] == "PASS" else 8


def verify_right(slot, event, events, result, trace):
    right = result["right"]
    relevant = [e for e in events if e["right_id"] == event["right_id"]]
    require(sorted(result["events"], key=lambda e: e["event_date"]) == relevant)
    expiry, = [e for e in relevant if e["kind"] == "contract_expiry"]
    require(result["right_id"] == event["right_id"]
            and result["snapshot"] == trace["snapshot"] and result["legal_fact_id"] == expiry["legal_fact_id"]
            and result["right_id"] == "cr_" + digest(right).split(":")[1])
    require(right["jurisdictional_basis"] == "Part284" and right["legal_status"] == "filed"
            and right["parent"] is None and right["deliverability_envelope"] is None)
    terms, findings = right["terms"], right["findings"]
    require(terms["term"]["last_service_date"] == expiry["event_date"])
    require(all(terms[k] == UNKNOWN for k in ("recall", "disposition", "operating_status", "continuation_exercised")))
    rows = right["details"]
    require(len(rows) == 1 and rows[0]["grain"] == "contract_path_detail" and rows[0]["evidence"] == "Reported")
    citations = {e["ff"]: e for e in right["evidence"]}
    require(all(x.startswith("ff_") and x[3:] in trace["ff"] for x in citations))
    require(set([rows[0]["ff"], *rows[0]["related"]]) <= set(citations))
    index = citations[rows[0]["ff"]]
    require(index["sha256"] == SHA[slot] and index["source"] == "ebb.ioc" and index["vintage"] == "original")
    require(len([x for x in citations.values() if x["source"] == "ferc.form2.313" and x["sha256"] == SHA["p313"]]) == 3)
    page = findings["page313"]
    require(page["grain"] == "respondent_period" and page["currency"] == "USD")
    for metric, d in zip(("negotiated", "discounted"), (4, 8) if slot == "s01" else (8, 4)):
        require(page[metric]["share"] == {"numerator": "1", "denominator": str(d)})
    if slot == "s01" and terms["kind"] == "firm_storage":
        require(terms["msq"]["token"] == "00420" and terms["msq"]["unit"] == "Mcf" and terms["mdq"] == UNKNOWN)
    else:
        require(terms["kind"] == "firm_transport" and terms["mdq"] == rows[0]["mdq"])
        require(terms["mdq"]["basis"] == "ContractDay" and terms["mdq"]["amount"]["unit"] == "Dth"
                and terms["mdq"]["amount"]["token"] == ("0001250.50" if slot == "s01" else "000900"))
        require(terms["contract"] == ("CTR-000427" if slot == "s01" else "CTR-000007"))
    schedule = terms["schedule"]
    if schedule in ("FT", "TF"):
        require(findings["schedule"]["schedule"] == schedule
                and citations[findings["schedule"]["ff"]]["source"] == "ferc.etariff")
    else:
        require(findings["schedule"] == UNKNOWN)
    rate = findings["rate_basis"]
    if schedule == "TF":
        require(len(terms["path"]["receipts"]) == 1 and len(terms["path"]["deliveries"]) == 2)
        require(rate == {"kind": "max_recourse", "component": "CLAUSE-rate"})
        require(len(relevant) == 2 and relevant[0]["kind"] == "rofr_window" and relevant[1] == expiry)
        notice = relevant[0]
        require(notice["legal_fact_id"] == findings["agreement"]["lf"] != expiry["legal_fact_id"])
        window = {"opens": "2028-06-01", "closes_exclusive": "2028-09-01"}
        require(findings["rofr"] == {"eligible": True, "clause": "CLAUSE-notice", "notice_window": window})
        require(notice["event_date"] == window["opens"] and notice["closes_exclusive"] == window["closes_exclusive"]
                and notice["clause"] == "CLAUSE-notice")
    else:
        require(relevant == [expiry] and findings["rofr"] == findings["agreement"] == UNKNOWN)
        if schedule in ("FT", "TF-B"):
            require(rate["kind"] == "negotiated" and rate["value_evidence"] == "Assumed" and rate["value"] == UNKNOWN)
        else:
            require(rate == UNKNOWN)
    if schedule == "TF-B":
        require(len(terms["holder"]["agent"]) == 1 and len(terms["path"]["other"]) == 1)
    return terms


def exercise(log, slot, row):
    cid = CID[slot]
    trace = row["trace"]
    listing = ["event", "list", "--cid", cid, "--horizon", "36m"]
    result, anchor = log.cli(slot, "list", listing)
    n = len(DATES[slot])
    require(result["snapshot"] == trace["snapshot"] and result["source_anchor"] == row["anchor"]
            and result["quarter"] == "2026-10-01" and result["at_admission"] == "historical"
            and result["total"] == n and result["cid"] == cid and result["offset"] == 0
            and result["from"] == "2026-11-30" and result["until_exclusive"] == "2029-11-30"
            and result["next_offset"] is None and result["refusals"] == ({"151": 1} if slot == "s01" else {}))
    events = result["events"]
    count = 3 if slot == "s01" else 2
    require([e["event_date"] for e in events] == DATES[slot] and len({e["right_id"] for e in events}) == count)
    require(sum(e["kind"] == "contract_expiry" for e in events) == count)
    require(len({e["event_id"] for e in events}) == n and all(e["event_id"] == "pev_" + e["digest"][:16]
            and (e["kind"], e["legal_status"]) in (("contract_expiry", "filed"), ("rofr_window", "final"))
            for e in events))
    terms = []
    for i, event in enumerate(events):
        page, page_anchor = log.cli(slot, f"page{i}", [*listing, "--as-of", anchor, "--limit", "1",
                                                      "--row-offset", str(i), "--vintage-policy", "2026-10-01"])
        require(page_anchor == anchor and page["events"] == [event] and page["offset"] == i
                and page["next_offset"] == (i + 1 if i + 1 < n else None))
        right, at = log.cli(slot, f"right{i}", ["right", "show", event["right_id"], "--as-of", anchor])
        require(at == anchor)
        terms.append(verify_right(slot, event, events, right, trace))
    if slot == "s01":
        require(terms[1]["path"]["receipts"] == terms[2]["path"]["receipts"]
                and terms[1]["path"]["deliveries"] != terms[2]["path"]["deliveries"])
    repeat, at = log.cli(slot, "repeat", [*listing, "--as-of", anchor, "--vintage-policy", "latest-at-cut"])
    require(repeat == result and at == anchor)
    for fault, other in (("unknown", "C900998"), ("missing", "C900999")):
        log.cli(slot, None, ["event", "list", "--cid", other, "--horizon", "36m"], fault)
    log.cli(slot, None, [*listing, "--as-of", row["before"]], "future")
    log.cli(slot, None, [*listing, "--as-of", anchor], "narrow")
    log.cli(slot, None, [*listing, "--as-of", anchor], "revoked")
    # The same query which previously revealed a later cut now requires
    # permission. The exact content address also conveys no authority.
    log.cli(slot, None, [*listing, "--as-of", row["before"]], "revoked_future")
    log.cli(slot, None, ["right", "show", events[0]["right_id"], "--as-of", anchor], "revoked_right")


def main():
    path = Path(os.environ["FPLINE_TESTLOG_OUT"]).absolute()
    require(not os.path.lexists(path), "V-02")
    path.parent.mkdir(parents=True, exist_ok=True)
    log = Evidence(*startup())
    p, _, run, ms = log.run("fplined", ["--help"])
    if not log.emit("exec.help", True, p.returncode == 0 and b"--firm-replay" in p.stderr and bool(log.library), ms, run):
        return log.finish(path)
    reads = read_env("READS")
    require(set(reads) == set(INGEST), "V-05")
    for slot in INGEST:
        log.ingest(slot, reads[slot]["trace"])
        if slot in CID:
            exercise(log, slot, reads[slot])
    return log.finish(path)


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (ArithmeticError, AssertionError, IndexError, KeyError, OSError, ValueError, TypeError,
            subprocess.SubprocessError) as e:
        match = re.search(r"\bV-\d\d\b", str(e))
        print("log_invalid:" + (match[0] if match else "V-02"), file=sys.stderr)
        sys.exit(8)
