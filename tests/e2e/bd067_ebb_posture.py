"""Offline OPEN-010 exercise. Both decisions belong to a new local fixture world."""
import json
import os
import re
import subprocess
import tempfile
from datetime import date
from pathlib import Path
from urllib.parse import urlsplit

import keys_m0_matrix as km
import testlog_v1 as tl

ROOT = Path(__file__).resolve().parents[2]
SOURCES = {
    "ebb.alliance": ("Alliance US", "ips.alliancepipeline.pembina.com", {"ebb.oac", "ebb.nonotice"}),
    "ebb.viking": ("Viking", "dtmidstream.trellisenergy.com", {"ebb.oac", "ebb.nonotice"}),
    "ebb.gtn": ("GTN", "tcplus.com", {"ebb.oac"}),
    "ebb.nbpl": ("NBPL", "ebb.tceconnects.com", {"ebb.oac"}),
}
GATES = {"GATE-DATA-04", "GATE-DATA-05", "GATE-SCHED-03", "KA-DATA-05", "KA-DATA-09", "KA-DATA-10"}
ROUTES = {"queued_fetch", "retry", "redirect", "retention_probe", "bootstrap", "link_check", "manual_register"}


def same(left, right):
    return json.dumps(left, sort_keys=True) == json.dumps(right, sort_keys=True)


def gtn_budget_lines(model):
    days = (date(2026, 11, 26) - date(2015, 6, 1)).days + 1
    return days == 4197 and same(model, {
        "start": "2015-06-01", "end_inclusive": "2026-11-26", "gas_days": days,
        "scenarios": [
            dict(days_per_response=1, requests=4197, backfill_per_day=60, minimum_days=70,
                 reserved_per_day=0, requires_range_proof=False),
            dict(days_per_response=30, requests=140, backfill_per_day=40, minimum_days=4,
                 reserved_per_day=20, requires_range_proof=True),
        ],
    })


def check_packet(packet, cards):
    if not (packet["version"] == 1 and packet["grants_access"] is False
            and packet["catalog_basis"] == "installed" and packet["endpoint_verification"] == "unattempted"
            and packet["independent_source"] == "ebb.ioc" and packet["default_requests"] == 0
            and packet["transactional_window_days"] == 90 and packet["days_at_risk_per_day_waiting"] == 1
            and set(packet["potential_gates"]) == GATES and len(packet["potential_gates"]) == len(GATES)
            and same(packet["shared_limits"], dict(host_interval_seconds=10, host_burst=3,
                                                   requests_per_pipeline_gas_day=60))
            and same(packet["separate_decisions"], [
                dict(decision="OPEN-DATA-8", action="NAESB registration", default=False),
                dict(decision="OPEN-DATA-9", action="NBPL browser test", default=False),
                dict(decision="OPEN-DATA-10", action="Archive purchase", default=False)])):
        return False
    remaining = set(SOURCES)
    for group in packet["pipelines"]:
        key = group["source_key"]
        if key not in remaining:
            return False
        remaining.remove(key)
        pipeline, host, feeds = SOURCES[key]
        card = cards[key]
        terms = group["terms"]
        if not (
            group["host"] == host == urlsplit(card["url_template"]).hostname
            and group["pipeline"] == pipeline and group["publisher"] == card["publisher"]
            and group["endpoint_template"] == card["url_template"]
            and group["catalog_last_verified"] == card["last_verified"]
            and group["access"] == card["access"] == "walled"
            and packet["catalog_digest"] == card["catalog_digest"]
            and packet["catalog_epoch"] == card["catalog_epoch"]
            and terms["id"] == card["access_terms"] and terms["valid"] is card["terms_valid"] is False
            and terms["automated_access"] == "unknown" and terms["robots"]["disallow"] == ["/"]
            and terms["robots"]["agent"] == "fpline-harvester" and terms["owner_ruling_refs"] == ["OPEN-010"]
            and terms["licence_class"] == card["licence_class"] == "L3"
            and terms["access_method"] == card["access_method"] == "manual_import"
        ):
            return False
        actions = {"retention_probe": None, "backfill": None, "forward_poll": None,
                   "purchase_catalogue_inspection": "OPEN-DATA-10"}
        if key == "ebb.nbpl":
            actions["browser_test"] = "OPEN-DATA-9"
        expected = {(feed, action) for feed in feeds for action in actions}
        for scope in group["scopes"]:
            pair = scope["dataset"], scope["action"]
            if pair not in expected or scope["default_requests"] != 0 or scope["additional_decision"] != actions[pair[1]]:
                return False
            expected.remove(pair)
            if key == "ebb.gtn" and pair == ("ebb.oac", "backfill"):
                if not gtn_budget_lines(scope["gtn_oac_budget"]):
                    return False
            elif scope["gtn_oac_budget"] is not None:
                return False
        if expected:
            return False
    return not remaining


def check_routes(results, phase):
    expected = ROUTES
    if phase == "partial":
        expected = ROUTES - {"queued_fetch"} | {"wrong_operator", "wrong_dataset", "wrong_endpoint",
                                               "wrong_action", "other_pipeline"}
    return same(results[phase], dict.fromkeys(expected, 340))


def main():
    scratch = Path(tempfile.mkdtemp(prefix="fpl067-", dir="/tmp"))
    binaries = {k: str(Path(os.environ[k.upper() + "_BIN"]).resolve(strict=True))
                for k in ("fpline", "fplined")}
    inventory_path = os.environ.get("FPLINE_TEST_INVENTORY")
    pins = {"bin:" + k: tl.blake3_file(v) for k, v in binaries.items()}
    pins.update(stack_lock=tl.blake3_file(str(ROOT / "franken-stack.lock")),
                registry=tl.blake3_file(str(ROOT / "registries/gates.toml")),
                sources=tl.blake3_file(str(ROOT / "registries/sources.toml")),
                open_registry=tl.blake3_file(str(ROOT / "registries/open.toml")),
                fixtures=tl.blake3_file(inventory_path or __file__))
    label, pins["commit"] = tl.commit_digest(str(ROOT), list(pins.values()))
    log = tl.TestlogWriter(
        bead="BD-067", repo_root=str(ROOT), script_path=__file__, build_profile="m0",
        start_inputs=pins, git_label=label, replay_argv=["bash", "tests/e2e/bd067_ebb_posture.sh"])
    proc = None

    def emit(step, ok, execution=None, elapsed=0, refusal=None, *, stop=True):
        log.emit(step=step, gate=None, stage=None, inputs={"manifest": pins["fixtures"]},
                 expected={"t": "bool", "v": True, "src": "spec:BD-067"},
                 observed={"t": "bool", "v": bool(ok)}, cmp_op="eq", verdict="PASS" if ok else "FAIL",
                 decision="refused" if refusal else "accepted", reason=None if ok else step + " failed",
                 refusal=refusal, fault=None, exec_rec=execution, elapsed_ms=elapsed)
        if not ok and stop:
            raise RuntimeError(step)

    try:
        sock, op, owner, ci = (scratch / name for name in ("sock", "op", "owner", "ci"))
        proc = km._start_daemon(binaries["fplined"], scratch / "node", sock, op, owner, ci)
        client = km.Client(sock, binaries["fpline"], pins["bin:fpline"])
        cases = json.loads(Path(inventory_path).read_text(encoding="utf-8"))

        def invoke(step, words, check, *, key=None, denied=False):
            verb = ".".join(words[:3] if words[0] == "survey" else words[:2])
            rc, env, _, execution, elapsed = client.invoke(owner if key else op, words, verb, {}, key)
            reason = env.get("refusal")
            ok = env["verb"] == verb and env["event"] == ("refusal" if denied else "result")
            if denied:
                ok = (ok and rc == 7 and reason and reason["code"] == "FPLINE-REF-340"
                      and "OPEN-010" in reason["evidence"])
            else:
                ok = ok and rc == 0 and reason is None
            try:
                ok = ok and check(env["data"])
            except (IndexError, ValueError, TypeError, KeyError):
                ok = False
            emit(step, ok, execution, elapsed, {"code": reason["code"], "title": reason["title"]} if reason else None)
            return env

        cards = {}
        for source in SOURCES:
            env = invoke("card." + source, ["survey", "source", "show", source],
                         lambda d: d["source_key"] == source and d["terms_valid"] is False)
            cards[source] = env["data"]
        emit("sourcecards_load", len({c["catalog_digest"] for c in cards.values()}) == 1)
        rendered = invoke("packet_render", ["open", "show", "OPEN-010"],
                          lambda d: {"18 CFR 284.12(b)(3)(v)", "18 CFR 284.13(b)"} <= set(d["evidence_links"])
                          and check_packet(d["ebb_decision_packet"], cards))
        packet = rendered["data"]["ebb_decision_packet"]
        start = rendered["anchor"]
        invoke("open_show", ["open", "show", "OPEN-EBB-HARVEST", "--as-of", start],
               lambda d: d["id"] == "OPEN-010" and d["matched_as"] == "OPEN-EBB-HARVEST"
               and same(packet, d["ebb_decision_packet"]) and d["decision_count"] == 0)

        def held(source, step):
            invoke(step, ["survey", "source", "check", source, "--param", "dataset=oac"],
                   lambda d: not set(d).intersection({"endpoint", "plan", "admission_fingerprint"}),
                   denied=True)

        for source in SOURCES:
            held(source, "check." + source)
        emit("attempt_routes_default", cases["no_plan"] == 340 and check_routes(cases, "pending"))

        # The queue record lives only in the fresh fixture daemon. It cannot
        # turn the installed invalid terms into a working network capability.
        common = ["open", "resolve", "OPEN-010", "--scope", cases["scope"], "--evidence", cases["evidence"]]
        granted = invoke("owner_resolve_fixture", common + ["--decision", cases["decision"],
                         "--decided-at", "2026-11-29", "--expires-at", "2026-12-01"],
                         lambda d: d["odr_id"] == cases["odr_id"],
                         key=f"fpline1:{km.WORLD}:odr:OPEN-010:decision:NT:g0")
        held("ebb.gtn", "check.unresolved.terms")
        emit("scoped_admit", cases["admitted_by"] == cases["odr_id"]
             and re.fullmatch("odr_[0-9a-f]{16}", cases["odr_id"]) is not None
             and cases["approved_dataset"] == "oac" and cases["wrong_plan"] == 340
             and cases["independent_ioc"] is True and cases["captcha"] == 342 and cases["blocked"] == 347
             and check_routes(cases, "partial") and check_routes(cases, "expired"))
        revoked = invoke("revoke", common + ["--supersedes", cases["odr_id"], "--decided-at", "2026-11-30",
                         "--decision", "Withdraw the synthetic GTN fixture only"],
                         lambda d: d["odr_id"] != cases["odr_id"],
                         key=f"fpline1:{km.WORLD}:odr:OPEN-010:decision:NT:g1")
        # Pin the evaluation date separately from the append-only history cut.
        history = ["open", "show", "OPEN-010", "--as-of-date", "2026-11-30", "--as-of"]
        invoke("history.retained", history + [granted["anchor"]],
               lambda d: d["decision_count"] == 1 and d["decision_history"][0]["odr_id"] == cases["odr_id"]
               and same(d["ebb_decision_packet"], packet))
        invoke("history.revoked", history + [revoked["anchor"]],
               lambda d: d["decision_count"] == 2 and same(d["ebb_decision_packet"], packet))
        held("ebb.gtn", "check.withdrawn")
        emit("attempt_after_revoke", cases["stale"] == cases["late_dispatch"] == 340
             and check_routes(cases, "revoked"))
    except (OSError, RuntimeError, IndexError, ValueError, TypeError, KeyError, subprocess.SubprocessError) as err:
        if not log.step_fail:
            emit(("launch." if proc is None else "invoke.") + type(err).__name__.lower(), False, stop=False)
    finally:
        km._stop_daemon(proc)
    report = log.finish_and_write(os.environ["FPLINE_TESTLOG_OUT"])
    print(json.dumps(report, sort_keys=True))
    return 0 if report["verdict"] == "PASS" else 8


if __name__ == "__main__":
    raise SystemExit(main())
