#!/usr/bin/env python3
"""Freeze calendar-2027 Form 2 page 520 and Form 6 page 700 forecasts (BD-444).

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

To send the request, once the owner has approved it:
    curl -sS -H 'Content-Type: application/timestamp-query' \\
         --data-binary @commitments.tsq -o digicert.tsr http://timestamp.digicert.com
"""

import argparse
import collections
import concurrent.futures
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
HEADER = "fpline calendar-2027 filing commitments v1"
DISCLOSURE_SEARCH = "ferc.ecollection.original-publication/1"
# Plan section 55.11 keeps GTN out while its XPress resolution is doubtful.
EXCLUDED = {"C000516": "excluded by plan section 55.11"}

# The PUDL exports name columns after the XBRL elements. Annual rows only. In
# Form 2, page 331 reuses the fuel element without a system axis, which PUDL
# exports as `total`; page 520 rows carry the reporting system's name.
ANNUAL_ROWS = {
    "form2": """
select entity_id as filer, end_date, publication_time, filing_name as filing,
       quantity_of_natural_gas_received_by_utility as received,
       quantity_of_natural_gas_delivered_by_utility_gas_used_for_compressor_station_fuel as page520_fuel,
       gas_account_gas_losses_and_gas_unaccounted_for_gas_account as page520_filed_lauf
from gas_account_natural_gas_520_duration
where start_date like '%-01-01' and end_date like '%-12-31'
  and substr(start_date, 1, 4) = substr(end_date, 1, 4) and system_name_axis <> 'total'
order by publication_time, filing_name
""",
    "form6": """
select entity_id as filer, end_date, publication_time, filing_name as filing, null as received,
       cost_of_service as page700_cos, interstate_operating_revenues as page700_revenue,
       number_of_barrel_miles_received_and_delivered_out_interstate as page700_barrel_miles
from annual_cost_of_service_based_analysis_schedule_700_duration
where start_date like '%-01-01' and end_date like '%-12-31'
  and substr(start_date, 1, 4) = substr(end_date, 1, 4)
order by publication_time, filing_name
""",
}
# Section 19.8.7: at least 40 gas and 50 oil pipelines.
MIN_COHORT = {"form2": 40, "form6": 50}
FORM_NAME = {"form2": "FERC Form 2 or 2-A", "form6": "FERC Form 6"}
AXIS = {"form2": "the respondent's named system, never the total axis", "form6": "no dimensions"}

Quantity = collections.namedtuple("Quantity", "form question page line element unit narrow wide")
TIGHT, BROAD = (.02, .03, .04, .06, .08, .1, .13, .16, .2, .25, .3), (.3, .4, .6, .8, 1.2, 1.8, 2.5, 3.5, 5.)
QUANTITIES = {
    "page520_fuel": Quantity(
        "form2", "CY2027-P520-FUEL", "520", "28",
        "QuantityOfNaturalGasDeliveredByUtilityGasUsedForCompressorStationFuel", "Dth", TIGHT, BROAD),
    "page520_filed_lauf": Quantity(
        "form2", "CY2027-P520-LAUF", "520", "32",
        "GasAccountGasLossesAndGasUnaccountedForGasAccount", "Dth",
        (.1, .2, .3, .4, .5, .6, .8, 1., 1.3), (1.5, 2.5, 4., 6., 9., 13., 20., 30.)),
    "page700_cos": Quantity(
        "form6", "CY2027-P700-COS", "700", "9", "CostOfService", "USD", TIGHT, BROAD),
    "page700_revenue": Quantity(
        "form6", "CY2027-P700-REV", "700", "10", "InterstateOperatingRevenues", "USD", TIGHT, BROAD),
    "page700_barrel_miles": Quantity(
        "form6", "CY2027-P700-BBLMI", "700", "12",
        "NumberOfBarrelMilesReceivedAndDeliveredOutInterstate", "bbl-mi", TIGHT, BROAD),
}
SHARES = (.5, .6, .7, .8, .9, .95)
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
    out = bytes([6]) + text(quantity) + text(QUANTITIES[quantity].unit) + struct.pack("<Q", len(law))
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

def load(database, quantity):
    """Every published value of each year, oldest first. A filing restates the year before it."""
    con = sqlite3.connect(f"file:{database}?mode=ro", uri=True)
    con.row_factory = sqlite3.Row
    rows = con.execute(ANNUAL_ROWS[QUANTITIES[quantity].form]).fetchall()
    con.close()
    filers = collections.defaultdict(lambda: collections.defaultdict(list))
    for row in rows:
        if row[quantity] is not None:
            filers[row["filer"]][int(row["end_date"][:4])].append({
                "filing": row["filing"], "published": row["publication_time"], "value": float(row[quantity]),
                "received": None if row["received"] is None else float(row["received"])})
    return filers


def utc(stamp):
    return datetime.datetime.fromisoformat(stamp).replace(tzinfo=datetime.timezone.utc).timestamp()


def as_of(years, cutoff):
    """The latest value of each year that was public before the cutoff."""
    rows = []
    for year in sorted(years):
        public = [row for row in years[year] if utc(row["published"]) < cutoff]
        if public:
            rows.append(dict(year=year, **public[-1]))
    return rows


def scale(quantity, rows):
    """Size of a pipeline's own history, or None when the law cannot use it."""
    values = [row["value"] for row in rows]
    if quantity != "page520_filed_lauf":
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
    """What this forecast would have been in earlier Decembers.

    History is what was public on 22 December of the year before the target.
    The outcome is the first value published for the target year.
    """
    cases = []
    for filer, years in sorted(filers.items()):
        for target in sorted(years):
            issued = datetime.datetime(target - 1, 12, 22, tzinfo=datetime.timezone.utc).timestamp()
            rows = as_of(years, issued)
            size = scale(quantity, rows) if rows else None
            if size:
                cases.append((target, [row["value"] for row in rows], years[target][0]["value"], size))
    return cases


def fit(quantity, cases, blends=None):
    best = None
    for blend in blends or [step / 10 for step in range(11)]:
        errors = [(actual - centre(blend, past)) / size for _, past, actual, size in cases]
        for share, narrow, wide in itertools.product(SHARES, QUANTITIES[quantity].narrow, QUANTITIES[quantity].wide):
            loss = statistics.fmean(crps(e, share, narrow, wide) for e in errors)
            if best is None or loss < best[0]:
                best = (loss, blend, share, narrow, wide)
    return best[1:]


def mean_loss(cases, model):
    blend, share, narrow, wide = model
    return [crps((actual - centre(blend, past)) / size, share, narrow, wide) for _, past, actual, size in cases]


def backtest(databases):
    for quantity, about in QUANTITIES.items():
        cases = past_cases(quantity, load(databases[about.form], quantity))
        print(f"{quantity} (page {about.page} line {about.line}); loss is CRPS over each pipeline's own size")
        for target in (2024, 2025):
            train = [c for c in cases if c[0] < target]
            test = [c for c in cases if c[0] == target]
            model = fit(quantity, train)
            law = mean_loss(test, model)
            # The hard benchmark: persistence with its own fitted spread, not a bare number.
            persistence = mean_loss(test, fit(quantity, train, blends=[1.0]))
            point = [abs(actual - past[-1]) / size for _, past, actual, size in test]
            gap = [a - b for a, b in zip(law, persistence)]
            error = statistics.stdev(gap) / math.sqrt(len(gap))
            print(f"  {target}: {len(test)} pipelines; law {statistics.fmean(law):.4f}, last value with spread "
                  f"{statistics.fmean(persistence):.4f}, bare last value {statistics.fmean(point):.4f}; "
                  f"law minus last value with spread {statistics.fmean(gap):+.4f} "
                  f"(standard error {error:.4f} if pipelines were independent)")


# --- freeze and verify ---

def source_policy(quantity):
    about = QUANTITIES[quantity]
    return canonical_json({
        "form": FORM_NAME[about.form], "page": about.page, "line": about.line, "element": about.element,
        "axis": AXIS[about.form], "unit": about.unit,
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
    about = QUANTITIES[quantity]
    blend, share, narrow, wide = model
    values = [row["value"] for row in rows]
    mean, size = centre(blend, values), scale(quantity, rows)
    law = [[mean, narrow * size, share], [mean, wide * size, round(1 - share, 10)]]
    inputs = blake3(canonical_json(rows))
    record = record_bytes(
        about.question, filer, f"anc_offline-{inputs.hex()[:16]}",
        resolution_binding(about.question, filer, f"ferc-{about.form}:{filer}:{about.page}:{about.line}:2027", cutoff,
                           blake3(source_policy(quantity)), policy_digest),
        quantity, law, [inputs, database_digest])
    digest = commitment(nonce, record)
    return {"id": f"fc_{digest.hex()[:16]}", "commitment": digest.hex(), "nonce": nonce.hex(),
            "record": record.hex(), "quantity": quantity, "respondent": filer, "law": law, "inputs": rows}


def build_all(jobs):
    # Each registration waits on b3sum twice; four at a time keeps this under a minute.
    with concurrent.futures.ThreadPoolExecutor(4) as pool:
        return list(pool.map(lambda job: build(*job), jobs))


def freeze(args):
    now = int(datetime.datetime.now(datetime.timezone.utc).timestamp())
    if now >= TARGET_START:
        fail("2027 has begun; a forecast made now is a nowcast and cannot be counted")
    out = Path(args.out)
    if out.exists():
        fail(f"{out} exists; a frozen cohort is never rewritten")
    policy = Path(args.time_policy).read_bytes()
    databases = {"form2": args.form2, "form6": args.form6}
    digests = {form: blake3(Path(path).read_bytes()) for form, path in databases.items()}
    jobs, left_out, models, persistence = [], [], {}, {}
    for quantity, about in QUANTITIES.items():
        filers = load(databases[about.form], quantity)
        cases = past_cases(quantity, filers)
        models[quantity] = fit(quantity, cases)
        persistence[quantity] = fit(quantity, cases, blends=[1.0])
        kept = 0
        for filer, years in sorted(filers.items()):
            rows = as_of(years, now)
            reason = (EXCLUDED.get(filer)
                      or ("" if rows and rows[-1]["year"] == 2025 else "no 2025 value")
                      or ("" if len(rows) >= MIN_YEARS else f"fewer than {MIN_YEARS} annual values")
                      or ("" if scale(quantity, rows) else "history the law cannot scale"))
            if reason:
                left_out.append({"quantity": quantity, "respondent": filer, "reason": reason})
                continue
            kept += 1
            jobs.append((quantity, filer, rows, models[quantity], now, blake3(policy),
                         secrets.token_bytes(32), digests[about.form]))
        if kept < MIN_COHORT[about.form]:
            fail(f"{quantity}: {kept} pipelines qualify, {MIN_COHORT[about.form]} are required")
        print(f"{quantity}: {kept} pipelines, blend/share/narrow/wide {models[quantity]}")
    entries = build_all(jobs)
    out.mkdir(mode=0o700, parents=True)
    data = {"information_cutoff_unix_secs": now, "database_blake3": {f: d.hex() for f, d in digests.items()},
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
    rebuilt = build_all([
        (entry["quantity"], entry["respondent"], entry["inputs"], data["models"][entry["quantity"]],
         data["information_cutoff_unix_secs"], policy_digest, bytes.fromhex(entry["nonce"]),
         bytes.fromhex(data["database_blake3"][QUANTITIES[entry["quantity"]].form]))
        for entry in data["registrations"]])
    for entry, again in zip(data["registrations"], rebuilt, strict=True):
        if again != entry:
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
    stated = re.findall(r"(0x[0-9A-Fa-f]+|\d+) (seconds|millis|micros)", accuracy[1]) if accuracy else []
    if stated:
        units = {"seconds": 1.0, "millis": 1e-3, "micros": 1e-6}
        margin = sum(int(n, 0) * units[u] for n, u in stated)
    else:
        # No Accuracy line, "Accuracy: unspecified", or an Accuracy whose every component openssl prints as
        # "unspecified": none is stated, so the time policy's one second applies.
        margin = 1.0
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
    sub.add_argument("--form2", required=True, help="PUDL ferc2_xbrl.sqlite")
    sub.add_argument("--form6", required=True, help="PUDL ferc6_xbrl.sqlite")
    sub.add_argument("--time-policy", required=True, help="the authorities and roots accepted as proof of time")
    sub.add_argument("--out", required=True, help="a new private directory")
    sub = commands.add_parser("verify")
    sub.add_argument("--out", required=True)
    sub.add_argument("--receipt", help="RFC 3161 response over commitments.txt")
    sub.add_argument("--trust-root", help="PEM of the pinned root")
    sub = commands.add_parser("backtest")
    sub.add_argument("--form2", required=True)
    sub.add_argument("--form6", required=True)
    commands.add_parser("vector")
    args = parser.parse_args()
    if args.command == "freeze":
        freeze(args)
    elif args.command == "verify":
        verify(args)
    elif args.command == "backtest":
        backtest({"form2": args.form2, "form6": args.form6})
    else:
        print(json.dumps(vector(), indent=1, sort_keys=True))


if __name__ == "__main__":
    main()
