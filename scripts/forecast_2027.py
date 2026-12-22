#!/usr/bin/env python3
"""Freeze calendar-2027 Form 2 page 520 forecasts from filed data (BD-444).

A forecast of 2027 counts only if it was committed before 2027-01-01T00:00:00Z
and an independent authority can prove it. This tool does the offline half. It
reads the filed values, fits one pooled law, writes one canonical registration
per pipeline and quantity in the byte format of `ForecastRegistration`, and
blinds each with its own nonce.

    freeze   write openings.json (private) and commitments.txt (public)
    verify   recompute every commitment, and check a timestamp token if given
    backtest score the same law on past years it had not seen
    vector   print the fixed vector that the Rust test compares with

It never opens a network connection. `freeze` also writes an RFC 3161 request
over commitments.txt; sending it to an authority is a separate, manual step.
openings.json holds the nonces. Without it no forecast can ever be revealed.
"""

import argparse
import collections
import datetime
import functools
import hashlib
import itertools
import json
import math
import os
from pathlib import Path
import re
import secrets
import sqlite3
import statistics
import struct
import subprocess
import sys

TARGET_START = 1_798_761_600  # 2027-01-01T00:00:00Z
TARGET_END = 1_830_297_600  # 2028-01-01T00:00:00Z
WORLD = "shp.prospective"
AUTHOR = "forecast-desk"
MIN_YEARS = 3
MIN_COHORT = 40  # §19.8.7
HEADER = "fpline calendar-2027 page 520 commitments v1"
# The filed-data export names columns after the XBRL elements. Annual rows only.
ANNUAL_ROWS = """
select entity_id as filer, end_date, publication_time, filing_name as filing,
       quantity_of_natural_gas_received_by_utility as received,
       quantity_of_natural_gas_delivered_by_utility_gas_used_for_compressor_station_fuel as page520_fuel,
       gas_account_gas_losses_and_gas_unaccounted_for_gas_account as page520_filed_lauf
from gas_account_natural_gas_520_duration
where start_date like '%-01-01' and end_date like '%-12-31'
  and substr(start_date, 1, 4) = substr(end_date, 1, 4) and system_name_axis <> 'total'
order by publication_time, filing_name
"""
DISCLOSURE_SEARCH = "ferc.ecollection.original-publication/1"
# §55.11 keeps GTN out of these cohorts while its XPress resolution is doubtful.
EXCLUDED = {"C000516": "excluded by plan section 55.11"}

# quantity -> question, page 520 line, XBRL element
QUANTITIES = {
    "page520_fuel": (
        "CY2027-P520-FUEL", "28",
        "QuantityOfNaturalGasDeliveredByUtilityGasUsedForCompressorStationFuel"),
    "page520_filed_lauf": (
        "CY2027-P520-LAUF", "32",
        "GasAccountGasLossesAndGasUnaccountedForGasAccount"),
}
GRID_NARROW = {
    "page520_fuel": (.04, .06, .08, .1, .13, .16, .2, .25, .3),
    "page520_filed_lauf": (.1, .2, .3, .4, .5, .6, .8, 1., 1.3),
}
GRID_WIDE = {
    "page520_fuel": (.4, .6, .8, 1.2, 1.8, 2.5, 3.5),
    "page520_filed_lauf": (1.5, 2.5, 4., 6., 9., 13., 20.),
}
SHARES = (.5, .6, .7, .8, .9)
# The scale of a losses forecast never falls below this share of gas received,
# so one near-zero year cannot produce a near-certain forecast.
LAUF_FLOOR = 0.001


def fail(message):
    sys.exit(f"forecast_2027: {message}")


@functools.lru_cache(maxsize=16)
def blake3(data):
    out = subprocess.run(["b3sum", "--no-names"], input=data, capture_output=True, check=True, timeout=60)
    return bytes.fromhex(out.stdout.decode().strip())


def canonical_json(value):
    return json.dumps(value, sort_keys=True, separators=(",", ":"), ensure_ascii=True).encode()


# --- canonical bytes (crates/fpline-forecast/src/{ledger,resolved_score}.rs) ---

def text(value):
    raw = value.encode()
    return struct.pack("<Q", len(raw)) + raw


def real(value):
    if not math.isfinite(value):
        fail("a law needs finite parameters")
    return struct.pack("<d", value + 0.0)  # + 0.0 turns -0.0 into 0.0, as CanonicalF64 does


def law_bytes(quantity, law):
    out = bytes([6]) + text(quantity) + text("Dth") + struct.pack("<Q", len(law))
    for mean, sd, weight in law:
        out += bytes([1]) + real(mean) + real(sd) + real(weight)
    return out + struct.pack("<Q", 0)


def resolution_binding(question, respondent, locator, cutoff, source_policy, time_policy):
    raw = b"fpline.forecast.resolution-rule.v1\0"
    raw += text(WORLD) + text(question) + text(respondent) + text(locator)
    raw += struct.pack("<qq", TARGET_START, TARGET_END) + bytes([1])  # 1: first published
    raw += text(DISCLOSURE_SEARCH) + struct.pack("<q", cutoff) + source_policy + time_policy
    return "fpline.forecast.resolution-rule.v1:" + raw.hex()


def record_bytes(question, respondent, anchor, binding, quantity, law, sources):
    out = b"fpline.forecast.registration.v2\0"
    for value in (WORLD, question, respondent, anchor, AUTHOR, "observable"):
        out += text(value)
    out += struct.pack("<q", TARGET_START) + text(binding) + law_bytes(quantity, law)
    unique = sorted(set(sources))
    return out + struct.pack("<Q", len(unique)) + b"".join(unique) + bytes([0])  # 0: not a nowcast


def commitment(nonce, record):
    return blake3(b"fpline.fc.v1" + nonce + record)


# --- filed values ---

def load(database, quantity, cutoff):
    """The latest annual value of each year that was public at the cutoff.

    Rows on the `total` axis belong to the compressor station schedule, which
    reuses the fuel element. Page 520 rows carry the reporting system's name.
    """
    con = sqlite3.connect(f"file:{database}?mode=ro", uri=True)
    con.row_factory = sqlite3.Row
    rows = con.execute(ANNUAL_ROWS).fetchall()
    con.close()
    filers = collections.defaultdict(dict)
    for row in rows:
        stamp = datetime.datetime.fromisoformat(row["publication_time"]).replace(tzinfo=datetime.timezone.utc)
        if row[quantity] is None or stamp.timestamp() >= cutoff:
            continue
        filers[row["filer"]][int(row["end_date"][:4])] = {
            "filing": row["filing"], "published": row["publication_time"], "value": float(row[quantity]),
            "received": None if row["received"] is None else float(row["received"])}
    return filers


def scale(quantity, rows):
    """Size of a pipeline's own history, or None when the law cannot use it."""
    values = [row["value"] for row in rows]
    if quantity == "page520_fuel":
        return statistics.fmean(values) if min(values) > 0 else None
    received = [row["received"] for row in rows if row["received"]]
    if not received:
        return None
    return max(math.sqrt(statistics.fmean(v * v for v in values)), LAUF_FLOOR * statistics.fmean(received))


# --- the law: a narrow and a wide Gaussian around a blend of last value and mean ---

def spread(delta, variance):
    sd = math.sqrt(variance)
    z = delta / sd
    return 2 * sd * math.exp(-z * z / 2) / math.sqrt(2 * math.pi) + delta * math.erf(z / math.sqrt(2))


def crps(error, share, narrow, wide):
    pair = 2 * share * (1 - share) * math.sqrt(narrow ** 2 + wide ** 2) / math.sqrt(2 * math.pi)
    own = (share ** 2 * narrow + (1 - share) ** 2 * wide) / math.sqrt(math.pi) + pair
    return share * spread(error, narrow ** 2) + (1 - share) * spread(error, wide ** 2) - own


def centre(blend, values):
    return blend * values[-1] + (1 - blend) * statistics.fmean(values)


def past_cases(quantity, filers):
    """Two-year-ahead cases, the horizon a December 2026 forecast of 2027 has."""
    cases = []
    for filer, years in sorted(filers.items()):
        for target in sorted(years):
            rows = [years[y] for y in sorted(years) if y <= target - 2]
            size = scale(quantity, rows) if rows else None
            if size:
                cases.append((target, [row["value"] for row in rows], years[target]["value"], size))
    return cases


def fit(quantity, cases, blends=None):
    best = None
    for blend in blends or [step / 10 for step in range(11)]:
        errors = [(actual - centre(blend, past)) / size for _, past, actual, size in cases]
        for share, narrow, wide in itertools.product(SHARES, GRID_NARROW[quantity], GRID_WIDE[quantity]):
            loss = statistics.fmean(crps(e, share, narrow, wide) for e in errors)
            if best is None or loss < best[0]:
                best = (loss, blend, share, narrow, wide)
    return best[1:]


def mean_loss(cases, model):
    blend, share, narrow, wide = model
    return [crps((actual - centre(blend, past)) / size, share, narrow, wide) for _, past, actual, size in cases]


def backtest(database, cutoff):
    for quantity, (_, line, _) in QUANTITIES.items():
        cases = past_cases(quantity, load(database, quantity, cutoff))
        print(f"{quantity} (page 520 line {line}), loss is CRPS divided by each pipeline's own size")
        for target in (2024, 2025):
            train = [c for c in cases if c[0] < target]
            test = [c for c in cases if c[0] == target]
            law = mean_loss(test, fit(quantity, train))
            # The hard benchmark: persistence with its own fitted spread, not a bare number.
            spread_persistence = mean_loss(test, fit(quantity, train, blends=[1.0]))
            point = [abs(actual - past[-1]) / size for _, past, actual, size in test]
            gap = [a - b for a, b in zip(law, point)]
            error = statistics.stdev(gap) / math.sqrt(len(gap))
            print(f"  {target}: {len(test)} pipelines, law {statistics.fmean(law):.4f}, "
                  f"last value {statistics.fmean(point):.4f}, last value with spread "
                  f"{statistics.fmean(spread_persistence):.4f}, "
                  f"skill over last value {1 - statistics.fmean(law) / statistics.fmean(point):+.1%} "
                  f"(gap {statistics.fmean(gap):+.4f}, standard error {error:.4f} if pipelines were independent)")


# --- freeze and verify ---

def source_policy(quantity):
    _, line, element = QUANTITIES[quantity]
    return canonical_json({
        "form": "FERC Form 2 or 2-A", "page": "520", "line": line, "element": element,
        "axis": "the respondent's named system, never the total axis", "unit": "Dth",
        "period": "2027-01-01 through 2027-12-31", "vintage": "first published",
        "search": DISCLOSURE_SEARCH})


def cohort_commitment(data):
    """Blind the denominator too: who is in, who is out and why, and the benchmarks.

    A losing forecast cannot later be dropped, nor an easier benchmark chosen.
    """
    frozen = {key: data[key] for key in ("information_cutoff_unix_secs", "database_blake3", "time_policy", "models",
                                         "persistence_models", "left_out", "source_policies")}
    frozen["registrations"] = sorted(entry["commitment"] for entry in data["registrations"])
    return blake3(b"fpline.fc-cohort.v1" + bytes.fromhex(data["cohort_nonce"]) + canonical_json(frozen)).hex()


def public_text(data):
    listed = sorted(entry["commitment"] for entry in data["registrations"])
    return "\n".join([HEADER, "cohort " + cohort_commitment(data), *listed]) + "\n"


def build(quantity, filer, rows, model, cutoff, policy_digest, nonce, database_digest):
    question, line, _ = QUANTITIES[quantity]
    blend, share, narrow, wide = model
    values = [row["value"] for row in rows]
    mean, size = centre(blend, values), scale(quantity, rows)
    law = [[mean, narrow * size, share], [mean, wide * size, round(1 - share, 10)]]
    inputs = blake3(canonical_json(rows))
    record = record_bytes(
        question, filer, f"anc_offline-{inputs.hex()[:16]}",
        resolution_binding(question, filer, f"ferc-form2:{filer}:520:{line}:2027", cutoff,
                           blake3(source_policy(quantity)), policy_digest),
        quantity, law, [inputs, database_digest])
    digest = commitment(nonce, record)
    return {"id": f"fc_{digest.hex()[:16]}", "commitment": digest.hex(), "nonce": nonce.hex(),
            "record": record.hex(), "quantity": quantity, "respondent": filer, "law": law, "inputs": rows}


def freeze(args):
    now = int(datetime.datetime.now(datetime.timezone.utc).timestamp())
    if now >= TARGET_START:
        fail("2027 has begun; a forecast made now is a nowcast and cannot be counted")
    out = Path(args.out)
    if out.exists():
        fail(f"{out} exists; a frozen cohort is never rewritten")
    policy = Path(args.time_policy).read_bytes()
    database = Path(args.database)
    database_digest = blake3(database.read_bytes())
    entries, left_out, models, persistence = [], [], {}, {}
    for quantity in QUANTITIES:
        filers = load(database, quantity, now)
        cases = past_cases(quantity, filers)
        models[quantity] = fit(quantity, cases)
        persistence[quantity] = fit(quantity, cases, blends=[1.0])
        kept = 0
        for filer, years in sorted(filers.items()):
            rows = [dict(year=y, **years[y]) for y in sorted(years)]
            reason = (EXCLUDED.get(filer)
                      or ("" if 2025 in years else "no 2025 value")
                      or ("" if len(rows) >= MIN_YEARS else f"fewer than {MIN_YEARS} annual values")
                      or ("" if scale(quantity, rows) else "history the law cannot scale"))
            if reason:
                left_out.append({"quantity": quantity, "respondent": filer, "reason": reason})
                continue
            kept += 1
            entries.append(build(quantity, filer, rows, models[quantity], now, blake3(policy),
                                 secrets.token_bytes(32), database_digest))
        if kept < MIN_COHORT:
            fail(f"{quantity}: {kept} pipelines qualify, {MIN_COHORT} are required")
    out.mkdir(mode=0o700, parents=True)
    data = {"information_cutoff_unix_secs": now, "database_blake3": database_digest.hex(),
            "time_policy": policy.decode(), "models": models, "persistence_models": persistence,
            "left_out": left_out, "source_policies": {q: source_policy(q).decode() for q in QUANTITIES},
            "cohort_nonce": secrets.token_hex(32), "registrations": entries}
    public = public_text(data)
    (out / "commitments.txt").write_text(public)
    openings = out / "openings.json"
    with os.fdopen(os.open(openings, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600), "w") as handle:
        json.dump(data, handle, indent=1, sort_keys=True)
    subprocess.run(["openssl", "ts", "-query", "-data", str(out / "commitments.txt"), "-sha256", "-cert",
                    "-out", str(out / "commitments.tsq")], check=True, timeout=60)
    verify_openings(out)
    print(f"froze {len(entries)} registrations, left out {len(left_out)}; "
          f"commitments.txt sha256 {hashlib.sha256(public.encode()).hexdigest()}")


def verify_openings(directory):
    data = json.loads((directory / "openings.json").read_text())
    policy_digest = blake3(data["time_policy"].encode())
    for entry in data["registrations"]:
        rebuilt = build(entry["quantity"], entry["respondent"], entry["inputs"], data["models"][entry["quantity"]],
                        data["information_cutoff_unix_secs"], policy_digest,
                        bytes.fromhex(entry["nonce"]), bytes.fromhex(data["database_blake3"]))
        if rebuilt != entry:
            fail(f"{entry['id']} does not follow from its own inputs, model and nonce")
    if (directory / "commitments.txt").read_text() != public_text(data):
        fail("the openings and the public commitments differ")
    return len(data["registrations"])


def receipt_bounds(token_text):
    """Earliest and latest UTC second a token supports, from `openssl ts -reply -text`."""
    stamp = re.search(r"^Time stamp: (.+) GMT$", token_text, re.M)
    if not stamp:
        fail("the token has no timestamp")
    form = "%b %d %H:%M:%S.%f %Y" if "." in stamp[1] else "%b %d %H:%M:%S %Y"
    when = datetime.datetime.strptime(re.sub(r"\s+", " ", stamp[1]), form).replace(tzinfo=datetime.timezone.utc)
    accuracy = re.search(r"^Accuracy: (.+)$", token_text, re.M)
    if not accuracy or accuracy[1].strip() == "unspecified":
        margin = 1.0
    else:
        units = {"seconds": 1.0, "millis": 1e-3, "micros": 1e-6}
        margin = sum(int(n, 0) * units[u] for n, u in
                     re.findall(r"(0x[0-9A-Fa-f]+|\d+) (seconds|millis|micros)", accuracy[1]))
    return math.floor(when.timestamp() - margin), math.ceil(when.timestamp() + margin)


def verify(args):
    out = Path(args.out)
    print(f"{verify_openings(out)} registrations open to their published commitments")
    if not args.receipt:
        print("no timestamp token given: nothing here proves when they were made")
        return
    if not args.trust_root:
        fail("a token needs --trust-root, the certificate pinned in the time policy")
    der = subprocess.run(["openssl", "x509", "-in", args.trust_root, "-outform", "DER"],
                         capture_output=True, check=True, timeout=60).stdout
    root = hashlib.sha256(der).hexdigest()
    data = json.loads((out / "openings.json").read_text())
    if root not in data["time_policy"]:
        fail(f"root {root} is not pinned in the frozen time policy")
    check = subprocess.run(["openssl", "ts", "-verify", "-in", args.receipt, "-data", str(out / "commitments.txt"),
                            "-CAfile", args.trust_root], capture_output=True, text=True, timeout=60)
    if check.returncode != 0:
        fail(f"the timestamp token does not verify:\n{check.stdout}{check.stderr}")
    reply = subprocess.run(["openssl", "ts", "-reply", "-in", args.receipt, "-text"],
                           capture_output=True, text=True, check=True, timeout=60).stdout
    earliest, latest = receipt_bounds(reply)
    if earliest < data["information_cutoff_unix_secs"]:
        fail("the token claims a time before the information cutoff")
    if latest >= TARGET_START:
        fail("the token does not prove a time before 2027-01-01T00:00:00Z")
    shown = datetime.datetime.fromtimestamp(latest, datetime.timezone.utc).isoformat()
    print(f"timestamp verified under root {root}; made no later than {shown}")


def vector():
    rows = [{"filing": f"synthetic_{year}", "published": f"{year + 1}-04-15 00:00:00", "received": 1000000.0,
             "value": value, "year": year} for year, value in ((2023, 900.0), (2024, 1100.0), (2025, 1000.0))]
    return build("page520_fuel", "C999999", rows, (0.5, 0.8, 0.16, 1.8), TARGET_START - 86_400, blake3(b"policy"),
                 bytes(range(32)), blake3(b"database"))


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    commands = parser.add_subparsers(dest="command", required=True)
    sub = commands.add_parser("freeze")
    sub.add_argument("--database", required=True, help="PUDL ferc2_xbrl.sqlite")
    sub.add_argument("--time-policy", required=True, help="the authorities and roots accepted as proof of time")
    sub.add_argument("--out", required=True, help="a new private directory")
    sub = commands.add_parser("verify")
    sub.add_argument("--out", required=True)
    sub.add_argument("--receipt", help="RFC 3161 response over commitments.txt")
    sub.add_argument("--trust-root", help="PEM of the pinned root")
    sub = commands.add_parser("backtest")
    sub.add_argument("--database", required=True)
    commands.add_parser("vector")
    args = parser.parse_args()
    if args.command == "freeze":
        freeze(args)
    elif args.command == "verify":
        verify(args)
    elif args.command == "backtest":
        backtest(args.database, TARGET_START)
    else:
        print(json.dumps(vector(), indent=1, sort_keys=True))


if __name__ == "__main__":
    main()
