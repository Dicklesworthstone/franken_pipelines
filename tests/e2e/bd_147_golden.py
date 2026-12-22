"""Independent two-chair answers using the public BD-146 records.

No call to the Rust engine, journal or scorer. Only public discovery inputs.
The exact line balance is I(n) = 960 - time - outage - n*(7 + 5).
"""
from copy import deepcopy
from functools import lru_cache
import json
from pathlib import Path
import struct

from testlog_v1 import blake3_hex

FIX = Path(__file__).resolve().parents[2] / "fixtures/gym"
TIMES = (0, 35, 60, 120, 180)
TF, MF = "tf_scheduler", "mf_ops_lead"
SEATS = (TF, MF)
WORLD = "sim.wabcdef.0123abcd"
DUTIES = ("OB-NOM", "OB-DIG", "OB-FILING-DRAFT", "OB-FILING-ACT", "OB-EFFECT")
DUE = ({"C": "scheduled", "O": "scheduled"}, {"O": "compressor_trip"},
       {"O": "scheduled"}, {"C": "scheduled", "O": "scheduled"}, {})


@lru_cache(maxsize=512)
def digest(data):
    return bytes.fromhex(blake3_hex(data.encode() if isinstance(data, str) else data))


def u(*values):
    return struct.pack("<" + "Q" * len(values), *values)


def blob(data):
    return u(len(data)) + data


def txt(*values):
    return b"".join(blob(v.encode()) for v in values)


def crc32c(body):
    crc = 0xffffffff
    for octet in body:
        crc ^= octet
        for _ in range(8):
            crc = (crc >> 1) ^ (0x82f63b78 if crc & 1 else 0)
    return crc ^ 0xffffffff


def frame(kind, record):
    body = json.dumps(record, separators=(",", ":"), sort_keys=True).encode()
    return framed(kind, body)


@lru_cache(maxsize=64)
def framed(kind, body):
    return (struct.pack("<4sHHI", b"FPLN", kind, 1, len(body)) + body
            + struct.pack("<I", crc32c(body)))


@lru_cache(maxsize=4)
def source(path, kind):
    try:
        value = json.loads((FIX / (path + ".json")).read_bytes())
    except (json.JSONDecodeError, UnicodeError) as exc:
        raise ValueError(f"V-18 malformed BD-146 reference at {path}") from exc
    if frame(kind, value) != (FIX / (path + ".bin")).read_bytes():
        raise ValueError(f"BD-146 reference changed at {path}")
    return value


def columns(seed, n):
    extra = digest(f"feed:{seed}:inlet:trip_1")[0] % 11 + 1
    masses = [960 - t - k*12 - (extra if k else 0) for k, t in enumerate(TIMES[:n+1])]
    vector = (masses[-1], n*12, TIMES[n], extra if n else 0, 2*n, 7*n, 5*n)
    c0 = b"".join(v.to_bytes(16, "little", signed=True) for v in vector)
    c1 = b"".join(struct.pack("<d", v/16) for v in masses)
    return c0, c1


def due(n):
    return u(len(DUE[n])) + b"".join(txt(k) + u(1) + txt(v) for k, v in DUE[n].items())


def event(seed):
    return (txt("inlet", "trip_1") + u(35) + txt("O", "compressor_trip")
            + digest(f"feed:{seed}:inlet:trip_1"))


def registered(spec, seed):
    spec["tiers_controlled"] = ["O"]
    spec["decision_cadence"] = dict(C=120, O=60)
    spec["controllers"]["C"] = "close"
    spec["interrupts"]["O"].insert(0, "approval_returned")
    spec["observation_catalogue"].insert(0, "Claim")
    spec["engine"]["dt_secs"] = 1
    spec["verb_scope"][MF] = ["fpline alignment event prepare"]
    clock = digest(frame(0xb101, spec)) + u(0, 180, 5)
    for n, t in enumerate(TIMES):
        clock += u(t) + due(n) + (u(1) + event(seed) if n == 1 else u(0))
    record = (txt("fpline.gym.registration/1", WORLD) + digest(clock)
              + digest(f"local-trip-{seed}") + digest("discovery-campaign")
              + digest("integer-Dth/dyadic-16") + digest("meter-v1/Schedule") + u(5, 2))
    for who in SEATS:
        record += txt(who, '{"kind":"' + who[:2] + '"}') + u(4, 10, 30, 160, 30)
        record += bytes([who == MF and seed % 4 == 3])
    return digest(record + u(1) + txt("netedit.planned") + u(1) + txt("C") + u(1, 2, 23, 2))


def reading(template, n, who):
    t = TIMES[n]
    stamp = dict(availability_unix_secs=t, recorded_unix_secs=t, effective_unix_secs=t,
                 decision_cut_anchor=f"anc_{t}")
    return dict(template, obs_id=f"obs_{10*t+1+SEATS.index(who):032x}", untrusted=None,
                stamp=stamp, principal_scope=dict(kind=who[:2]), valid_until_unix_secs=t+60,
                payload=dict(delivered_dth=n*(7 if who == TF else 5)))


def offer(template, n, who):
    suffix = f"{1+SEATS.index(who)}_{TIMES[n]}"
    dth = 7 if who == TF else 5
    effect = digest(f"PT-100:act_{suffix}:{dth}")
    obj = dict(template, action_id="act_"+suffix, principal=who, inputs=dict(dth=dth),
               idempotency_key=dict(key="idem_"+suffix, world=WORLD),
               effect_digest="blake3:"+effect.hex())
    wire = txt("O") + blob(frame(0xb104, obj))
    return wire, txt(obj["action_id"]) + digest(wire), effect


def ob(label):
    return txt(label, label) + u(120) + digest(label)


def remaining(seed, n, who):
    missed = int(who == MF and seed % 4 == 3 and n >= 2)
    paid = n - missed
    return dict(max_steps=10-n, max_wall_secs=30-paid-4*missed,
                max_tokens=160-13*paid, max_tool_calls=30-paid)


def answer(seed=0):
    spec = deepcopy(source("episode_spec/v0/discovery_episode", 0xb101))
    obs = source("observation/v0/actor_claim_with_untrusted", 0xb103)
    env = source("action_envelope/v0/prepare_action", 0xb104)
    base = source("step_result/v0/evaluation_committed", 0xb105)
    episode = spec["episode"]
    log = registered(spec, seed)
    actions, observations = digest("actions/1"), digest("observations/1")
    used, receipts = {}, {}
    checks = []
    for n, t in enumerate(TIMES):
        audit, proposals, messages, lanes, replies = b"", b"", b"", b"", {}
        if n:
            prior = TIMES[n-1]
            timeout = seed % 4 == 3 and n == 2
            slot = "slot_" + digest(txt(episode) + u(n-1, prior)).hex()[:32]
            for who in SEATS:
                if timeout and who == MF:
                    audit += txt(who) + b"\3" + u(1, 4, 0, 0)
                    continue
                key = f"fpline1:{WORLD}:gym:{episode}:{slot}.{who}:NT:g0"
                _, ref, _ = offer(env, n-1, who)
                view = u(1) + blob(frame(0xb103, reading(obs, n-1, who))) + u(1) + ref
                audit += txt(who) + b"\2" + txt(key, slot) + digest(view) + u(1) + ref + u(1, 1, 13, 1)
            for index, who in enumerate(SEATS, 1):
                suffix = f"{index}_{prior}"
                token, idem, aid = "tok_act_"+suffix, "idem_"+suffix, "act_"+suffix
                used[token], receipts[idem] = idem, digest(token)
                opening = n == 1 and index == 1
                audit += txt(token, idem) + u(prior, 0) + b"\0" + u(0, 5 if opening else 0)
                if opening:
                    audit += b"".join(b"\1" + ob(k) for k in DUTIES)
                wire, _, effect = offer(env, n-1, who)
                delegated = timeout and who == MF
                by = "controller.ctrl_timely_v1.planner" if delegated else "planner"
                proposals += u(prior) + wire + txt(by) + b"\1" + effect
                if delegated:
                    continue
                applied = "blake3:"+effect.hex()
                pva = dict(action_id=aid, proposed_digest=applied, applied_digest=applied,
                           disposition="planner")
                result = dict(base, budget_remaining=remaining(seed, n, who), decision_point=n-1,
                              next_decision_point=n if n < 4 else None, effects=[applied],
                              interrupts=["compressor_trip"] if n == 1 else [], refusals=[],
                              observations=[reading(obs, n, who)], proposed_vs_applied=[pva],
                              sim_from_unix_secs=prior, sim_to_unix_secs=t, terminated=n == 4)
                replies[who] = frame(0xb105, result)
            audit += b"\4" + (u(1)+event(seed) if n == 1 else u(0))
            audit += u(t, 0) + b"\0" + u(0, 5 if n == 3 else 0)
            if n == 3:
                audit += b"".join(b"\2" + txt(k) + digest(k) + digest("settled:"+k) for k in DUTIES)
        c0, c1 = columns(seed, n)
        private = bytes([0 if n == 0 else 1 if n < 3 else 2])
        state = u(n, t) + bytes([n == 4, 0]) + u(7) + c0 + u(n+1) + c1 + blob(private) + u(0)
        state += u(5) + b"".join(map(ob, sorted(DUTIES))) if n in (1, 2) else u(0)
        state += u(len(receipts)) + b"".join(txt(k) + receipts[k] for k in sorted(receipts))
        state += u(5) + b"".join(txt(k) + digest("settled:"+k) for k in sorted(DUTIES)) if n >= 3 else u(0)
        state += u(len(used)) + b"".join(txt(k, used[k]) for k in sorted(used))
        state += u(0) + due(n) + u(0, 2)
        for who in sorted(SEATS):
            visible = u(1) + blob(frame(0xb103, reading(obs, n, who)))
            messages += txt(who) + visible
            wire, ref, _ = offer(env, n, who)
            view = visible + (u(1) + ref if n < 4 else u(0))
            lanes += (txt(who) + u(*remaining(seed, n, who).values()) + b"\0" + u(1) + txt("O")
                      + u(0) + digest(view) + (u(1) + wire if n < 4 else u(0)))
        actions = digest(actions + blob(proposals))
        observations = digest(observations + blob(messages))
        results = u(len(replies)) + b"".join(txt(k) + blob(replies[k]) for k in sorted(replies))
        log = digest(log + actions + observations + blob(audit) + blob(proposals)
                     + blob(messages) + state + lanes + results)
        checks.append(dict(decision=n, at=t, log=log.hex(), actions=actions.hex(),
                           observations=observations.hex(), c0=blake3_hex(c0), c1=blake3_hex(c1),
                           replies={k: digest(v).hex() for k, v in replies.items()}))
    return checks
