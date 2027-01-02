"""Exercise installed schemas offline and across a fresh authenticated M0 socket.

AC1 catalog and schema.* check every installed ID. AC2 compares all three
discovery paths. AC3 uses stack, doctor, gate, card, answer, page, units,
sources, effect and denial.
The service's filing_ceiling tests also pipe real Q-RATES-02 answers into
--rates, using their retained synthetic evidence, without recording a live run.
Tests whose gate replies need admitted evidence pipe them into --gate-reply.
"""
from copy import deepcopy
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import tomllib

import keys_m0_matrix as km
import testlog_v1 as tl

CATALOG = Path("crates/fpline-cli/catalog")
FLAGS = set("""execution_authorized integrity_signoff maop_of_record_claim
regulatory_compliance_claim custody_transfer_certified filing_claim return_to_service
hca_designation no_leak_claim tariff_effectiveness_claim""".split())
TYPES = {bool: "boolean", type(None): "null", str: "string", list: "array",
         dict: "object", int: "integer", float: "number"}

# Minimum dispatch features and reader for the ordinary result variant. Scope,
# mode, deployment and operation-specific guards still apply inside handlers.
# A missing feature yields service.dispatch/201, independent of the success
# body. The CLI publishes the same IDs even when a handler is unavailable.
SURFACES = [
    ("offline", "public", "stack.show"),
    ("base", "PublicRead", """
        stack.verify open.list open.show anchor.show gate.list gate.show gate.check
        gate.run obligation.list question.list question.show question.run world.show
        world.explain explain.id survey.provenance.show survey.raw.get time.gasday.show
        units.basis.list units.conversion.run"""),
    ("base", "OperatorRead", """
        doctor.run filing.get filing.query log.show log.verify anchor.diff
        replay.bundle.prepare replay.bundle.check replay.bundle.show replay.bundle.verify
        replay.verify oracle.verify effect.check"""),
    ("base", "authenticated", "principal.show"),
    ("base", "Owner", "open.resolve"),
    ("base", "CertRead", "cert.show"),
    ("base", "RepairAdmin", "repair.prepare repair.check repair.run replay.restore.run"),
    ("base", "FilingWrite", "packet.prepare packet.check stamp.draft.check obligation.register"),
    ("base", "CiGateRunner", "gate.register"),
    ("base", "LeadDecision", "gate.decision.register"),
    ("base", "Harvester or OperatorRead for status", "survey.source.harvest"),
    ("base", "Harvester", "survey.raw.register"),
    ("m0", "OperatorRead", """
        tariff.ceiling.run tariff.cos.run ratebase.screen.run ratebase.known-answer.run
        forecast.show alignment.xwalk.get alignment.xwalk.explain survey.coverage.show"""),
    ("m0", "PublicRead", """
        tariff.hazard.run legal.exposure.show survey.source.check survey.source.list
        survey.source.show survey.terms.show survey.vintage.list survey.vintage.diff
        survey.vintage.get reg.show reg.diff reg.list lane.show"""),
    ("m0", "FilingWrite", """
        ratebase.screen.register forecast.register forecast.resolve stamp.draft.prepare"""),
    ("m0", "FilingWrite and OperatorRead", "forecast.receipt.record"),
    ("m0", "Owner", "survey.slot.register"),
    ("m1", "OperatorRead", """
        books.book.list books.slot.show books.slot.check books.trial-balance.show
        books.trial-balance.explain books.close.status books.metric-bridge.run
        books.metric.run prover.lauf-posterior.run
        batch.apportionment.show batch.position.show batch.qbank.show batch.linefill.show"""),
    ("m3", "OperatorRead", """
        linepack.solve.run linepack.whatif.run linepack.inventory.get linepack.capacity.run
        linepack.surge.check linepack.contract.explain"""),
    ("m1", "OperatorRead and family issuer", "effect.list effect.status effect.withdraw"),
    ("m1", "BillingIssuer", "tariff.bill.prepare tariff.bill.check"),
    ("m1", "TrackerFiler", "tariff.true-up.prepare tariff.true-up.check"),
    ("m1", "Scheduler", """
        batch.apportionment.prepare batch.apportionment.check batch.cycle.prepare batch.cycle.check"""),
    ("m1", "MeasurementAuthority", "prover.ppa.prepare prover.ppa.check"),
    ("m1 for sys_, m0+m1 for Form 2", "OperatorRead", "prover.fuel.show"),
    ("m0", "OperatorRead", "legal.show"),
    ("m0+m1", "OperatorRead", "tariff.capture.show firm.right.show firm.event.list firm.ladder.show"),
    ("m1 gym gateway", "Gym caller", """
        gym.agent.register gym.agent.check gym.budget.check gym.receipt.show
        effect.prepare effect.reconcile"""),
]


def require(ok, message):
    if not ok:
        raise ValueError(message)


def matches(doc, value, node=None):
    """Independent checks for the schema vocabulary reached by these samples."""
    if node is None:
        node = doc
    if type(node) is bool:
        return node
    if "$ref" in node:
        prefix, name = node["$ref"].rsplit("/", 1)
        require(prefix == "#/$defs", "nonlocal reference")
        if not matches(doc, value, doc["$defs"][name]):
            return False
    kind = node.get("type")
    allowed = kind if isinstance(kind, list) else [kind]
    actual = TYPES[type(value)]
    if kind and actual not in allowed and not (actual == "integer" and "number" in allowed):
        return False
    if "const" in node and (type(value) is not type(node["const"]) or value != node["const"]):
        return False
    if "enum" in node and not any(type(v) is type(value) and v == value for v in node["enum"]):
        return False
    if isinstance(value, dict):
        if not set(node.get("required", ())) <= value.keys():
            return False
        if not node.get("minProperties", 0) <= len(value) <= node.get("maxProperties", len(value)):
            return False
        for key, others in node.get("dependentRequired", {}).items():
            if key in value and not set(others) <= value.keys():
                return False
        for key, field in value.items():
            schema = node.get("properties", {}).get(key, node.get("additionalProperties", True))
            if not matches(doc, field, schema):
                return False
    elif isinstance(value, list):
        if not node.get("minItems", 0) <= len(value) <= node.get("maxItems", len(value)):
            return False
        if node.get("uniqueItems") and len({tl.canonical_json(v) for v in value}) != len(value):
            return False
        prefix = node.get("prefixItems", [])
        for index, item in enumerate(value):
            schema = prefix[index] if index < len(prefix) else node.get("items", True)
            if not matches(doc, item, schema):
                return False
        if "contains" in node:
            count = sum(matches(doc, item, node["contains"]) for item in value)
            if not node.get("minContains", 1) <= count <= node.get("maxContains", len(value)):
                return False
    elif isinstance(value, str):
        if not node.get("minLength", 0) <= len(value) <= node.get("maxLength", len(value)):
            return False
        if "pattern" in node and not re.search(node["pattern"], value):
            return False
    elif type(value) in (int, float):
        if not node.get("minimum", value) <= value <= node.get("maximum", value):
            return False
    if "if" in node:
        branch = "then" if matches(doc, value, node["if"]) else "else"
        if not matches(doc, value, node.get(branch, True)):
            return False
    if "not" in node and matches(doc, value, node["not"]):
        return False
    for key, check in (("allOf", all), ("anyOf", any), ("oneOf", lambda vals: sum(vals) == 1)):
        if key in node and not check(matches(doc, value, arm) for arm in node[key]):
            return False
    return True


def mutate(doc, value, *paths):
    """Check declaration order, deletion and type substitution independently."""
    require(matches(doc, value), "producer rejected")
    reordered = json.loads(json.dumps(doc), object_pairs_hook=lambda pairs: dict(reversed(pairs)))
    require(matches(reordered, value), "declaration order")
    for path in paths:
        changed = deepcopy(value)
        row = changed
        for key in path[:-1]:
            row = row[key]
        prior = row.pop(path[-1])
        require(not matches(doc, changed), "missing " + str(path))
        row[path[-1]] = False if type(prior) is not bool else 0
        require(not matches(reordered, changed), "wrong type " + str(path))


def frame_ok(obj):
    return (obj["v"] == 1 and obj["flags"].keys() == FLAGS
            and all(flag is False for flag in obj["flags"].values()))


def rates(answer):
    doc = json.loads((CATALOG / "question-run.schema.json").read_bytes())
    require(answer["question_id"] == "Q-RATES-02" and answer["authority_unchanged"], "question")
    require(all(frame_ok(step["envelope"]) for step in answer["steps"]), "step flags")
    for name, value in (("filing_claim", True), ("filing_claim", None), ("unregistered", False)):
        forged = deepcopy(answer)
        flags = forged["steps"][0]["envelope"]["flags"]
        if value is None:
            del flags[name]
        else:
            flags[name] = value
        require(not matches(doc, forged), "step flag " + name)
    if answer["answered_by_expected_refusal"]:
        require(answer["next_action"] is None, "refusal continuation")
        mutate(doc, answer, ("steps", -1, "envelope", "refusal", "code"))
        return
    first, second = (step["envelope"]["data"] for step in answer["steps"])
    require(first["rule_check"]["state"] == "satisfied" and first["comparison"]
            and second["gap_pp_exact"] == "10/1" and second["disposition"] == "undecidable"
            and answer["next_action"]["callable"] is False, "movement outcome")
    mutate(doc, answer, ("next_action", "guard"), ("next_action", "why"),
           ("steps", 0, "envelope", "data", "ceiling"),
           ("steps", 0, "envelope", "data", "comparison"),
           ("steps", 0, "envelope", "data", "rule_check", "state"),
           ("steps", 1, "envelope", "data", "gap_pp_exact"),
           ("steps", 1, "envelope", "data", "disposition"))
    forged = deepcopy(answer)
    forged["steps"][0]["envelope"]["data"]["ceiling"]["lower"]["unit"] = "USD/MWh"
    require(not matches(doc, forged), "fabricated unit")
    forged = deepcopy(answer)
    forged["steps"][0]["envelope"]["data"]["ceiling"] = None
    require(not matches(doc, forged), "indexed ceiling lost")
    forged = deepcopy(answer)
    forged["steps"][1]["envelope"]["data"]["gap_pp_exact"] = "10/0"
    require(not matches(doc, forged), "zero denominator")
    for name in ("idempotency_key", "args"):
        forged = deepcopy(answer)
        forged["next_action"][name] = {}
        require(not matches(doc, forged), "blocked action exposed " + name)


def gate_reply(doc, answer):
    """A gate reply fits one published variant, and that variant names its gate."""
    key = "gate_id" if "gate_id" in answer else "stage"
    mutate(doc, answer, (key,))
    require(not matches(doc, dict(answer, **{key: "GATE-UNREGISTERED"})), "unregistered gate")


def controls(docs):
    routes = [(verb, features, role) for features, role, names in SURFACES for verb in names.split()]
    require(len(routes) == len(docs) and {row[0] for row in routes} == docs.keys(), "profile coverage")
    # Standalone contract examples. No synthetic response is logged as a CLI call.
    page = dict(context="CELL-FIL", pinned_max_seq=2, next_cursor="opaque", batches=[
        dict(context="CELL-FIL", seq=1, batch_id="a", batch_digest="1"*64, delta_count=1)])
    mutate(docs["log.show"], page, ("next_cursor",), ("batches", 0, "delta_count"))
    hidden = dict(visibility="redacted", digest="1"*64, lane="2"*64)
    mutate(docs["explain.id"], hidden, ("digest",))
    require(not matches(docs["explain.id"], dict(hidden, id="forbidden")), "redacted identity")
    # An unavailable measurement remains nullable. The field must still be present.
    stage = dict(gate_id="g", stage="s", requirement="required", satisfied=False,
                 selected_record_id=None, missing_reason="missing", exclusions=[])
    gate = dict(milestone="M0", commit="HEAD", build_profile="m0", overall_pass=False,
                satisfied_stages=0, total_stages=1, ob_m0_stop_open=False,
                delivery_stopped=False, report_digest="1"*64, stages=[stage])
    mutate(docs["gate.check"], gate, ("overall_pass",), ("stages", 0, "selected_record_id"))
    retained = dict(gate_id="GATE-CORE-12/M0/internal", scope="retained_t1_receipts", manifest_digest="1"*64,
                    verified_external_receipts=1, counted=0, qualification="withheld")
    gate_reply(docs["gate.run"], retained)
    require(not matches(docs["gate.run"], dict(retained, counted=1)), "retained receipts earn no skill credit")


def main():
    bins = {k: str(Path(os.environ[k.upper()+"_BIN"]).resolve(strict=True)) for k in ("fpline", "fplined")}
    pins = {"bin:"+k: tl.blake3_file(v) for k, v in bins.items()}
    for k in bins:
        require(os.environ.get(k.upper()+"_BIN_BLAKE3", pins["bin:"+k]) == pins["bin:"+k], "binary drift")
    paths = dict(stack_lock="franken-stack.lock", fixtures=CATALOG / "outputs.json",
                 registry=CATALOG / "verbs.toml", driver=__file__, script="tests/e2e/bd-980.sh",
                 client="tests/e2e/keys_m0_matrix.py", carrier="crates/fpline-cli/tests/e2e_bd_980.rs",
                 questions="registries/questions.toml", testlog="tests/e2e/testlog_v1.py")
    pins.update({k: tl.blake3_file(str(v)) for k, v in paths.items()})
    label, pins["commit"] = tl.commit_digest(str(Path.cwd()), list(pins.values()))
    log = tl.TestlogWriter("BD-980", str(Path.cwd()), __file__, "m0", pins, label,
                           replay_argv=["bash", "tests/e2e/bd-980.sh"])
    stage = "catalog"
    execution, elapsed, refusal = None, 0, None

    def emit(ok):
        nonlocal execution, elapsed, refusal
        log.emit(step=stage, gate="GATE-VERBS-01", stage="M0/cli",
                 inputs={"fixture": pins["fixtures"], "registry": pins["registry"]},
                 expected={"t": "bool", "v": True, "src": "spec:BD-980/" + stage},
                 observed={"t": "bool", "v": ok}, cmp_op="eq", verdict="PASS" if ok else "FAIL",
                 decision="refused" if refusal else "measured", refusal=refusal, fault=None,
                 reason=None if ok else stage + " failed", exec_rec=execution, elapsed_ms=elapsed,
                 seed={"kind": "fixture", "value": "980"})
        execution, elapsed, refusal = None, 0, None

    def offline(argv, expected):
        nonlocal execution, elapsed
        proc, execution, elapsed = tl.run_binary("fpline", bins["fpline"], pins["bin:fpline"],
                                                  argv, str(Path.cwd()))
        execution["env"] = {k: v for k, v in execution["env"].items() if k in ("LANG", "TZ")}
        require(proc.returncode == 0 and len(proc.stdout.splitlines()) == 1, "offline command")
        frame = json.loads(proc.stdout)
        require(frame["event"] == "result" and not frame["refusal"] and frame["verb"] == expected
                and frame_ok(frame), "offline frame")
        execution.update(outcome="envelope", envelope_digest=tl.blake3_bytes(proc.stdout.encode()),
                         envelope_event="result", certs=[frame["certificate"]] if frame["certificate"] else [])
        return frame

    proc = None
    try:
        rows = tomllib.loads(paths["registry"].read_text())["verbs"]
        registry = {row["id"]: row for row in rows}
        body = offline(["robot-docs", "--json"], "faceplate.robot_docs")["data"]["catalog"]
        docs = {row["id"]: row["output_schema"] for row in body["verbs"]}
        require(len(rows) == len(registry) == len(body["verbs"]) and docs.keys() == registry.keys(), "registry")
        for row in body["verbs"]:
            source = registry[row["id"]]
            require(row["examples"] == source["examples"] and set(row["modes"]) == set(source["modes"]),
                    "examples or modes")
        require(len({doc["$id"] for doc in docs.values()}) == len(rows), "duplicate ID")
        controls(docs)
        emit(True)
        for verb in sorted(docs):
            stage = "schema." + verb.replace("-", "_")
            doc = docs[verb]
            schema = offline([*verb.split("."), "--schema"], "faceplate.schema")["data"]["schema"]
            require(schema == doc and doc["$id"] == registry[verb]["output_schema"]
                    and not matches(doc, {}) and not matches(doc, {"unrelated": True}), "schema parity")
            emit(True)
        stage = "stack"
        stack = offline(["stack", "show", "--json"], "stack.show")
        require(stack["data"]["source"] == "franken-stack.lock", "stack source")
        mutate(docs["stack.show"], stack, ("data", "rows", 0, "pin"), ("flags", "filing_claim"))
        emit(True)
        stage = "doctor"
        scratch = Path(tempfile.mkdtemp(prefix="fpl980-", dir="/tmp"))
        sock, op, owner, ci = (scratch / x for x in ("s", "op", "owner", "ci"))
        proc = km._start_daemon(bins["fplined"], scratch / "node", sock, op, owner, ci)
        client = km.Client(sock, bins["fpline"], pins["bin:fpline"])
        anchor = client.current_anchor(op)
        require(anchor, "anchor")
        for stage, verb, args, path in [
            ("doctor", "doctor.run", ["doctor"], ("checks", 0, "id")),
            ("gate", "gate.check", ["gate", "check", "--milestone", "M0"], ("stages", 0, "satisfied")),
            ("card", "question.show", ["question", "show", "Q-RATES-02"], ("card", "recipe", 0, "verb")),
            ("answer", "question.run", ["question", "run", "Q-AGENT-01"], ("steps", 0, "exit_code")),
            ("page", "log.show", ["log", "show", "--context", "CELL-FIL"], ("next_cursor",)),
            ("units", "units.basis.list", ["units", "basis", "list"], ("constants", 0, "denominator")),
            ("sources", "survey.source.list", ["survey", "source", "list"],
             ("sources", 0, "latency", "expected_seconds")),
            ("effect", "effect.check", ["effect", "check", "rate_filing", "--body", '{"floor_removal":true}'],
             ("preconditions", 0, "status")),
            *(("reply." + gate.lower().replace("-", "_"), "gate.run", ["gate", "run", gate], ("gate_id",))
              for gate in ("GATE-RB-01", "GATE-RB-05", "GATE-DATA-04", "KA-DATA-10")),
            ("denial", "doctor.run", ["doctor"], None),
        ]:
            rc, frame, _, execution, elapsed = client.invoke(ci if path is None else op, args, verb, {}, None,
                                                             anchor_before=anchor)
            for pos, arg in enumerate(execution["argv"]):
                if arg in ("--credential-file", "--socket"):
                    execution["argv"][pos+1] = "<redacted>"
            execution["anchor_after"] = client.current_anchor(op)
            execution["certs"] = [frame["certificate"]] if frame["certificate"] else []
            require(execution["anchor_after"] == anchor and frame_ok(frame) and frame["verb"] == verb, "frame")
            data = frame["data"]
            if path is None:
                reason = frame["refusal"]
                denied = (7, "FPLINE-REF-306", "RoleNotHeld")
                require((rc, reason["code"], reason["title"]) == denied and frame["event"] == "refusal"
                        and not (docs[verb]["properties"].keys() & data.keys()), "typed denial")
                require(matches(docs["question.run"], reason, docs["question.run"]["$defs"]["refusal"]), "refusal")
                refusal = dict(code=reason["code"], title=reason["title"])
            else:
                require(rc == 0 and frame["event"] == "result" and frame["refusal"] is None, "success")
                mutate(docs[verb], data, path)
                if verb == "gate.run":
                    require(data["gate_id"] == args[-1], "another gate replied")
                    gate_reply(docs[verb], data)
                if stage == "doctor":
                    require(any(check["id"] == "CHK-AUTHZ-CATALOG" for check in data["checks"]), "M0 required")
                if stage == "gate":
                    require(data["total_stages"] == len(data["stages"]) and not data["overall_pass"], "empty gate")
                if stage == "units":
                    require(all(int(row["denominator"]) > 0 for row in data["constants"]), "exact constants")
                    invalid = deepcopy(data)
                    invalid["constants"][0]["denominator"] = "0"
                    require(not matches(docs[verb], invalid), "zero denominator")
                if stage == "sources":
                    require(data["count"] == len(data["sources"]), "source inventory")
                if stage == "effect":
                    require(not data["ready"] and not frame["next_actions"] and any(
                        row["guard"] == "G-FLOOR" and row["code"] == "FPLINE-REF-402"
                        and row["status"] == "fail" for row in data["preconditions"]), "floor guard")
                if stage == "card":
                    require(data["card"]["answer_fields"] == ["ceiling", "comparison", "rule_check",
                            "gap_pp_exact", "disposition", "next_action"], "question contract")
                if stage == "answer":
                    require(data["authority_unchanged"] and data["next_action"] is None
                            and [step["verb"] for step in data["steps"]] == ["anchor.show", "doctor.run"], "answer")
                    for step in data["steps"]:
                        require(matches(docs[step["verb"]], step["envelope"]["data"]), "embedded response")
                    mutate(docs[verb], data, ("steps", 0, "envelope", "data", "anchor_id"),
                           ("steps", 1, "envelope", "data", "checks", 0, "status"))
            emit(True)
    except (OSError, RuntimeError, ValueError, KeyError, IndexError, TypeError, subprocess.SubprocessError) as exc:
        print(f"BD-980 {stage} failed ({type(exc).__name__})", file=sys.stderr)
        emit(False)
    finally:
        km._stop_daemon(proc)
    report = log.finish_and_write(os.environ["FPLINE_TESTLOG_OUT"])
    print(json.dumps(report, sort_keys=True))
    return 0 if report["verdict"] == "PASS" else 1


if __name__ == "__main__":
    try:
        if sys.argv[1:] == ["--rates"]:
            rates(json.load(sys.stdin))
        elif sys.argv[1:] == ["--gate-reply"]:
            gate_reply(json.loads((CATALOG / "outputs.json").read_bytes())["gate.run"], json.load(sys.stdin))
        else:
            sys.exit(main())
    except (AssertionError, KeyError, TypeError, ValueError, OSError, IndexError) as exc:
        print(f"BD-980 invalid evidence ({type(exc).__name__})", file=sys.stderr)
        sys.exit(8)
