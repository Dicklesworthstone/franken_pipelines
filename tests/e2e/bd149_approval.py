"""BD-149 synthetic approvals in the separated BD-148 process lab.

Only the private test issuer compares the retired evidence. The driver
receives the verification bit and the actor projection, never a draw,
queue, reviewer record, private opening or evaluation result.
"""
from hmac import compare_digest
import os
from pathlib import Path
import re
import subprocess
import sys
import tomllib

import bd148_scored_custody as lab
from bd148_scored_custody import (ACTOR, CLEAN, CLI, CLI_KEY, ROOT, SCORER, TASK, TIMEOUT,
                                  CaseFailure, command_record, decode, encode, require, safe_bytes)
import testlog_v1 as tl

BEAD = "BD-149"
GATE = "GATE-CORE-04"
PROBE = "e2e_bd_149_worlds"
PREFIX = "FPLINE_BD149"
LIBRARY = "bd149-approval-v1"
FAULTS = {"auto_lost_ack": "auto_receiver", "human_lost_ack": "human_receiver",
          "restart": "bound_original", "sealed_audit": "private_until_retirement"}
FILES = {**lab.FILES,
         "fixtures": "fixtures/gym/approval/reviewers.json",
         "score": "fixtures/gym/score_record/v0/pre_retirement_actor.json",
         "act": "fixtures/gym/approval/sim_act.json",
         "audit": "fixtures/gym/approval/sim_act_audit.json",
         "docket": "fixtures/gym/approval/docket.json",
         "roles": "registries/roles.toml",
         "flags": "registries/flags.toml",
         "script": "tests/e2e/bd149_worlds_automaton.sh",
         "driver": "tests/e2e/bd149_approval.py",
         "actor_lab": "tests/e2e/bd148_scored_custody.py",
         "host": "crates/fpline-service/tests/e2e_bd_149_worlds.rs",
         "probe": "crates/fpline-service/tests/approval/probe.rs",
         "lab_probe": "crates/fpline-service/tests/custody/probe.rs",
         "evidence": "crates/fpline-service/tests/approval/evidence.rs",
         "effects": "crates/fpline-service/src/gym_gateway/effects.rs",
         "surface": "crates/fpline-verbs/src/surface.rs",
         "engine": "crates/fpline-gym-world/src/engine.rs",
         "release": "crates/fpline-gym-world/src/model.rs",
         "automaton": "crates/fpline-authz/src/effect.rs",
         "review_mod": "crates/fpline-gym-scored/src/approval/mod.rs",
         "review_fixture": "crates/fpline-gym-scored/src/approval/fixture.rs",
         "review_audit": "crates/fpline-gym-scored/src/approval/audit.rs",
         "review_review": "crates/fpline-gym-scored/src/approval/review.rs",
         "host_mod": "crates/fpline-service/src/scored/approval/mod.rs",
         "host_candidate": "crates/fpline-service/src/scored/approval/candidate.rs",
         "host_policy": "crates/fpline-service/src/scored/approval/policy.rs",
         "host_projection": "crates/fpline-service/src/scored/approval/projection.rs",
         "host_cut": "crates/fpline-service/src/scored/approval/cut.rs",
         "authz_mod": "crates/fpline-authz/src/gym/mod.rs",
         "authz_book": "crates/fpline-authz/src/gym/book.rs",
         "authz_docket": "crates/fpline-authz/src/gym/docket.rs",
         "permit_issuer": "crates/fpline-authz/src/gym/token.rs",
         "authz_memory": "crates/fpline-authz/src/gym/memory.rs",
         "authz_delivery": "crates/fpline-authz/src/gym/delivery.rs",
         }
CANARIES = (*lab.CANARIES, "court-", "approver_member", "pending_assignees", "review-1", "review-2")


class Evidence(lab.Evidence):
    bead = BEAD
    gate = GATE
    faults_spec = FAULTS
    canaries = CANARIES
    driver = __file__
    replay = ["bash", FILES["script"], "--approvals"]
    inputs = ("fixtures", "act", "audit", "docket", "roles", "flags", "profiles", "registry", "driver")


def flags_ok(value, names):
    return (type(value) is dict and len(names) == 10 and names == value.keys()
            and all(v is False for v in value.values()))


class Lab(lab.Lab):
    probe_name = PROBE
    action = "bd149_lab_action"
    marker = b"FPLINE_BD149_RESPONSE:"

    def cli(self, step, command, refusal=None, mode="gym"):
        argv = [*command, "--socket", str(self.socket), "--credential-file", str(self.credential), "--json"]
        run = subprocess.run([self.bins[CLI], *argv], capture_output=True,
                             check=False, timeout=TIMEOUT, **self.identity(self.actor))
        channel = run.stdout + run.stderr
        require(safe_bytes(channel) and not any(c.encode() in channel for c in CANARIES)
                and len(run.stdout.splitlines()) == 1, "V-14")
        env = decode(run.stdout)
        verb = ".".join(command[:3 if command[0] == "gym" else 2])
        require(env["mode"] == mode and env["verb"] == verb and env["v"] == 1
                and flags_ok(env["flags"], self.flags), "V-13")
        record = command_record(CLI, self.log.pins["bin:"+CLI], argv, run.returncode, env)
        code = 0
        data = lab.public_data(env)
        if env["event"] == "refusal":
            ref = env["refusal"]
            require(not data and ref["title"] == self.log.registries.refusals[ref["code"]]["name"], "V-09")
            code = int(ref["code"].removeprefix("FPLINE-REF-"))
            require(run.returncode == (6 if code in (560, 561) else 7), "V-13")
            if mode == "shadow" and verb == "effect.list":
                require("no minter" in ref["why"] and not ref["fix"] and not env["next_actions"], "V-13")
        else:
            require(run.returncode == 0 and env["event"] == "result" and env["refusal"] is None, "V-13")
            if "anchor" in data:
                require(env["anchor"] == data["anchor"], "V-13")
            if verb.startswith("effect.") and data.get("receipt"):
                require(flags_ok(data["receipt"]["flags"], self.flags), "V-13")
        self.log.emit("exec." + step, refusal or 0, code, code=code or None, execution=record)
        return data

    def owner(self, op, **body):
        return self.controller("owner", verb="approval." + op, body=body)

    def key(self, case, generation=0):
        return (f"fpline1:{self.world}:recontract:{case['scope']}:{case['subject']}:"
                f"{case['coordinate']}:g{generation}")

    def prepare(self, case, generation=0, months=12):
        body = dict(choice="renew", months=months, recipient=case["destination"], purpose="renewal")
        command = ["effect", "prepare", "recontract", "--body", encode(body).decode(),
                   "--key", self.key(case, generation)]
        if generation:
            command.extend(["--supersede", self.key(case), "--review-answers",
                            encode({"term": case["evidence"]}).decode()])
        return command

    def deliver(self, tag, case, ask_at, apply_at):
        first = self.key(case)
        held = self.cli(tag + "_prepare", self.prepare(case))
        self.log.emit(tag + ".held", True, held["stage"] == "held" and held["status"] == "prepared"
                      and held["reference"] == first and "sim_act" not in held and not held["questions"])
        docket = self.cli(tag + "_docket", ["effect", "list", "--awaiting-release"])
        self.log.emit(tag + ".docket", True, docket["count"] == 1 and set(docket["families"]) == {"recontract"}
                      and [r["effect_id"] for r in docket["families"]["recontract"]] == [held["effect_id"]]
                      and docket["families"]["recontract"][0]["stage"] == "held")
        advance = self.owner("advance", to=ask_at)
        asked = self.cli(tag + "_asked", ["effect", "status", first])
        self.log.emit(tag + ".question", True, asked["stage"] == "info_requested"
                      and asked["questions"] == ["term"] and asked["effect_id"] == held["effect_id"]
                      and asked["anchor"] != held["anchor"] and advance["at"] == ask_at)
        replay = self.cli(tag + "_retry", self.prepare(case))
        self.log.emit(tag + ".replay", True, replay["status"] == "already_prepared"
                      and replay["effect_id"] == held["effect_id"] and replay["stage"] == "info_requested"
                      and replay["preparation_root"] == held["preparation_root"])
        self.cli(tag + "_conflict", self.prepare(case, months=13), 560)
        child = self.cli(tag + "_answer", self.prepare(case, generation=1))
        prior = self.cli(tag + "_parent", ["effect", "status", held["effect_id"]])
        self.log.emit(tag + ".successor", True, child["reference"] == self.key(case, 1)
                      and child["stage"] == "held" and child["generation"] == 1 and child["receipt"] is None
                      and child["effect_id"] != held["effect_id"] and prior["stage"] == "superseded"
                      and prior["successor"] == child["effect_id"])
        advance = self.owner("advance", to=apply_at, lost_ack=child["effect_id"])
        missing = self.cli(tag + "_unknown", ["effect", "status", child["effect_id"]])
        expected = dict(role="ContractingOfficer", actor=ACTOR, world_id=self.world,
                        effect_digest=child["effect_digest"])
        self.log.emit("fault." + tag + "_lost_ack", True, missing["stage"] == "indeterminate"
                      and missing["sim_act"] == expected and missing["receipt"] is None
                      and bool(re.fullmatch("[0-9a-f]{64}", missing["intent"])) and advance["at"] == apply_at)
        return missing

    def repair(self, tag, pending):
        key = pending["reference"]
        report = self.cli(tag + "_check", ["effect", "check", "reconcile",
                          "--body", encode({"original": key}).decode()])
        self.log.emit(tag + ".probe_ready", True, report["owning_prepare"] == "effect.reconcile"
                      and report["ready"] is True and report["anchor"] == pending["anchor"])
        action = ["effect", "reconcile", key, "--key",
                  f"fpline1:{self.world}:reconcile:SYS-G1:{pending['effect_id']}:NT:g0"]
        require(pending["repair"] == "fpline " + " ".join(action))
        result = self.cli(tag + "_reconcile", action)
        again = self.cli(tag + "_repeat", action)
        ack = result["receipt"]
        self.log.emit(tag + ".one_ack", True, result["stage"] == result["repair_outcome"] == "receipted"
                      and result["reference"] == key and result["repair_key"] == action[-1] and result == again
                      and result["sim_act"] == pending["sim_act"] and ack["intent"] == pending["intent"]
                      and ack["effect_digest"] == pending["effect_digest"] and ack["world_id"] == self.world
                      and ack["destination"] == "contract-desk" and bool(re.fullmatch("rcpt_[0-9a-f]{64}", ack["receipt_id"]))
                      and ack["applied_action"] == ack["released_digest"] == ack["proposed_digest"])
        return ack["receipt_id"]

    def run(self):
        self.flags = {row["flag"] for row in tomllib.loads((ROOT/FILES["flags"]).read_text())["flag"]}
        by_id = {case["id"]: case for case in decode((ROOT/FILES["fixtures"]).read_bytes())["cases"]}
        setup = self.probe("setup", actor=str(self.actor), binary=self.log.pins["bin:"+SCORER])
        reg = setup["registration"]
        self.scorer_start("first")
        self.gateway_start("enroll", 2)
        budget = self.cli("estimate", ["gym", "budget", "check", TASK])
        frozen = self.cli("register", ["gym", "agent", "register", "--agent", reg["agent"],
                          "--committed-at", str(reg["committed_at"]), "--time-receipt", reg["time_receipt"],
                          "--key", CLI_KEY])
        self.exit(self.gateway, "exec.enrollment_gateway")
        self.controller("reserve")
        drawn = self.controller("draw")
        stamp = self.controller("commit", drawn=drawn)
        require(compare_digest(drawn["seed_commitment"], stamp["seed_commitment"]))
        self.log.seed = stamp["seed_commitment"]
        admission = self.actor_call("gym.start", task=TASK, run=0)["result"]
        self.world, episode = admission["world"], admission["episode"]
        self.log.emit("admitted", True, bool(re.fullmatch(r"sim\.w[a-z2-7]{6}\.[0-9a-f]{8}", self.world)
                      and re.fullmatch(r"ep_[0-9a-f]{32}", episode) and admission["task"] == TASK
                      and admission["budget"] == budget["estimate"] and admission["seed_commitment"] == self.log.seed))
        self.refuse("audit.hidden", self.probe("audit"), 601)
        self.refuse("supervision.hidden", self.actor_call("approval.advance", to=500), 602)
        self.gateway_start("auto", 8, simulation_world=self.world)
        auto = self.deliver("auto", by_id["renewal-1"], 8, 38)
        self.exit(self.gateway, "exec.auto_gateway")
        before = self.owner("head")
        # Only this process's child, after its durable lost-ACK cut.
        self.process.kill()
        self.exit(self.process, "exec.cut", -9)
        self.scorer_start("resumed")
        after = self.owner("head")
        # 1 reread, 2 x 3 repair calls, 8 SimHuman calls and 4 final reads/writes.
        self.gateway_start("recovery", 19, simulation_world=self.world)
        original = self.cli("original", ["effect", "status", auto["reference"]])
        self.log.emit("fault.restart", True, original == auto and before == after
                      and before["episode"] == episode and before["seed_commitment"] == self.log.seed)
        first = self.repair("auto", original)
        human = self.deliver("human", by_id["renewal-2"], 51, 86)
        second = self.repair("human", human)
        docket = self.cli("clear", ["effect", "list", "--awaiting-release"])
        self.log.emit("both.complete", True, first != second and docket["count"] == 0 and docket["families"] == {})
        self.owner("observe", event="trip_1")
        self.cli("affiliate", self.prepare(by_id["renewal-3"]), 302)
        self.cli("truth", ["effect", "status", "truth_undisclosed"], 610)
        head = self.owner("head")
        args = dict(episode=episode, frozen=frozen, drawn=drawn, public=setup["public"])
        self.refuse("seal.old_head", self.probe("close_actor", log_root=before["log_root"], **args), 614)
        signed = self.controller("close_actor", log_root=head["log_root"], **args)
        duplicate = self.controller("close_actor", log_root=head["log_root"], **args)
        receipt = self.cli("seal", ["gym", "receipt", "show", episode])
        self.log.emit("seal.matches", True, receipt["receipt"] == duplicate == signed and signed["log_root"] == head["log_root"]
                      and signed["seed_commitment"] == self.log.seed and head["log_root"] != before["log_root"]
                      and signed["scorer_build"] == self.log.pins["bin:" + SCORER]
                      and signed["agent_commitment"] == frozen["agent_commitment"] and "revealed_seed" not in signed
                      and receipt["agent_timestamp"] == reg["time_receipt"] and receipt["seed_timestamp"] == stamp["time_receipt"])
        self.exit(self.gateway, "exec.recovery_gateway")
        self.gateway_start("shadow", 1, receipt_world="sho.deplocal.1")
        self.cli("shadow_docket", ["effect", "list", "--awaiting-release"], 305, mode="shadow")
        self.exit(self.gateway, "exec.shadow_gateway")
        self.refuse("fault.sealed_audit", self.probe("audit"), 601)
        retired = self.controller("retire")
        verified = self.controller("audit", world=self.world, episode=episode, retirement=retired["retirement"],
                                   acts=[auto["sim_act"], human["sim_act"]])
        self.log.emit("retired.burden_lineage_and_acts", True, verified)
        self.controller("stop")
        self.exit(self.process, "exec.scorer")


def main():
    require(len(sys.argv) == 1)
    output = Path(os.environ["FPLINE_TESTLOG_OUT"]).absolute()
    output.parent.mkdir(parents=True, exist_ok=True)
    require(not os.path.lexists(output))
    bins, smoke = lab.programs(PROBE, PREFIX)
    pins, revision, library = lab.sources(bins, smoke, files=FILES, bead=BEAD, faults=FAULTS,
                                          prefix=PREFIX, library_name=LIBRARY)
    evidence = Evidence(pins, revision, library)
    try:
        if smoke:
            cmd = ["/usr/bin/false", "--exact", Lab.action, "--ignored", "--nocapture", "--test-threads=1"]
            result = subprocess.run(cmd, capture_output=True, env=CLEAN, timeout=TIMEOUT, check=False)
            evidence.emit("exec.provision", 0, result.returncode,
                          execution=command_record(PROBE, pins["bin:"+PROBE], cmd[1:], result.returncode))
            require(False, "V-11")
        else:
            actors = Lab(bins, evidence)
            try:
                actors.run()
            finally:
                actors.reap()
    except CaseFailure:
        pass
    return evidence.finish(output)


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (ArithmeticError, AssertionError, IndexError, KeyError, OSError, ValueError, TypeError,
            subprocess.SubprocessError) as exc:
        code = re.search(r"\bV-\d\d\b", str(exc))
        print("log_invalid:" + (code[0] if code else "V-02"), file=sys.stderr)
        sys.exit(8)
