"""KA-CAP-02. Replay B3's existing 2025Q2 bytes, without a network or a source grant.

The checked-in regression input contains only sums by last day and two flags.
Supply the archived CSV as an argument to check the projection against the
original. A projection-only check is never a fresh same-export observation.
"""
import argparse
from collections import Counter, defaultdict
import csv
from datetime import date, datetime
from fractions import Fraction
from hashlib import sha256
from io import StringIO
import json
from pathlib import Path
import time

ORIGINAL = "3f289c800b8b518d341bcfe316fdb87d6f71c08e406d36790405cb0e5c464f97"
PROJECTION = "efea8edb6e1b425c3758c5103107d8047c7f3fe45412fbaaa430a4b5b6a1cbf6"
FIXTURE = Path(__file__).resolve().parents[2] / "fixtures/wp15/ka_cap_02_2025q2.csv"
AS_OF = date(2025, 4, 1)
FIELDS = ["last_service_day", "negotiated", "affiliate", "contracts", "path_mdq_dth_per_day"]
# B3 published the last three values rounded. Pin unrounded moments too.
EXPECTED = dict(contracts=176, path_mdq=4851750, weighted_days=7852056630,
                negotiated_mdq=470189, affiliate_mdq=733121, warcl_hundredths=443,
                negotiated_pct=10, affiliate_pct=15)


def contracts(source: bytes):
    """Collapse only the duplicate copies in this particular historical export."""
    if sha256(source).hexdigest() != ORIGINAL:
        raise ValueError("KA-CAP-02 export SHA-256 mismatch")
    grouped = defaultdict(list)
    for row in csv.DictReader(StringIO(source.decode("utf-8"), newline=""), strict=True):
        if (row["Report_Year"], row["Report_Quarter"]) != ("2025", "2"):
            continue
        if (row["H_Company_id"], row["H_First_Day_of_Calendar_Quarter"],
            row["H_Original_Revised_Indicator"], row["H_Unit_of_Measurement_for_Transportation_MDQ_(D)"]
        ) != ("C000626", "4/1/2025", "O", "Dth"):
            raise ValueError("KA-CAP-02 scope drift")
        grouped[row["D_Contract_Number"]].append(row)
    if "" in grouped or len(grouped) != 177:
        raise ValueError("KA-CAP-02 contract set drift")
    for copies in grouped.values():
        if len(copies) != 2 or copies[0] != copies[1]:
            raise ValueError("KA-CAP-02 ambiguous duplicate")
        row = copies[0]
        token = row["D_For_Transportation_Max_Daily_Quantity"]
        if not token or not row["D_Rate_Schedule"].upper().startswith("T-1"):
            continue
        end = datetime.strptime(row["D_Contract_Primary_Term_Expiration_Date"], "%m/%d/%Y").date()
        yield (end, row["D_Negotiated_Rates_Indicator"], row["D_Shipper_Affiliation_Indicator"],
               int(token.replace(",", "")))


def project(source: bytes) -> bytes:
    cells = defaultdict(Counter)
    for end, negotiated, affiliate, quantity in contracts(source):
        key = (end.isoformat(), negotiated, affiliate)
        cells[key]["count"] += 1
        cells[key]["mdq"] += quantity
    out = StringIO()
    writer = csv.writer(out, lineterminator="\n")
    writer.writerow(FIELDS)
    for key, values in sorted(cells.items()):
        writer.writerow([*key, values["count"], values["mdq"]])
    return out.getvalue().encode("ascii")


def measure(projection: bytes) -> dict:
    """An independent rational oracle. Never assume the reported 51.6% estimate."""
    rows = csv.DictReader(StringIO(projection.decode("ascii")), strict=True)
    if rows.fieldnames != FIELDS:
        raise ValueError("KA-CAP-02 schema drift")
    total = contracts = weighted = negotiated = affiliate = 0
    seen = set()
    for row in rows:
        end = date.fromisoformat(row["last_service_day"])
        mdq, n = int(row["path_mdq_dth_per_day"]), int(row["contracts"])
        neg, aff = row["negotiated"], row["affiliate"]
        key = (end, neg, aff)
        if (key in seen or n <= 0 or mdq < 0 or neg not in ("N", "Y")
                or aff not in ("N", "Y") or None in row):
            raise ValueError("invalid KA-CAP-02 cell")
        seen.add(key)
        total += mdq
        contracts += n
        weighted += mdq * max(0, (end - AS_OF).days)
        negotiated += mdq if neg == "Y" else 0
        affiliate += mdq if aff == "Y" else 0
    if total <= 0:
        raise ValueError("no eligible path MDQ")
    return dict(contracts=contracts, path_mdq=total, weighted_days=weighted,
                negotiated_mdq=negotiated, affiliate_mdq=affiliate,
                warcl_hundredths=round(Fraction(weighted * 400, total * 1461)),
                negotiated_pct=round(Fraction(negotiated * 100, total)),
                affiliate_pct=round(Fraction(affiliate * 100, total)))


def expiry_ladder(projection: bytes) -> list[dict]:
    """Group the retained daily cells by last service year and rate flag."""
    years = defaultdict(Counter)
    for row in csv.DictReader(StringIO(projection.decode("ascii")), strict=True):
        y = date.fromisoformat(row["last_service_day"]).year
        qty = int(row["path_mdq_dth_per_day"])
        years[y]["contracts"] += int(row["contracts"])
        years[y]["path_mdq"] += qty
        if row["negotiated"] == "Y":
            years[y]["negotiated_mdq"] += qty
        if row["affiliate"] == "Y":
            years[y]["affiliate_mdq"] += qty
    return [dict(year=y, contracts=t["contracts"], path_mdq=t["path_mdq"],
                 negotiated_mdq=t["negotiated_mdq"], affiliate_mdq=t["affiliate_mdq"])
            for y, t in sorted(years.items())]


def annual_reference(source: bytes) -> list[dict]:
    """An independent year grouping of the original contracts before projection."""
    selected = list(contracts(source))
    years = sorted({end.year for end, *_ in selected})
    result = []
    for year in years:
        contracts_in_year = [(neg, aff, qty) for end, neg, aff, qty in selected if end.year == year]
        result.append(dict(year=year, contracts=len(contracts_in_year),
                           path_mdq=sum(q for _, _, q in contracts_in_year),
                           negotiated_mdq=sum(q for neg, _, q in contracts_in_year if neg == "Y"),
                           affiliate_mdq=sum(q for _, aff, q in contracts_in_year if aff == "Y")))
    return result


def compare(source: bytes | None) -> dict:
    projection = FIXTURE.read_bytes()
    if sha256(projection).hexdigest() != PROJECTION:
        raise ValueError("KA-CAP-02 projection SHA-256 mismatch")
    if source is not None and project(source) != projection:
        raise ValueError("KA-CAP-02 original differs from the retained projection")
    observed = measure(projection)
    if observed != EXPECTED:
        raise ValueError("KA-CAP-02 exact comparison failed")
    result = dict(source="same_export" if source is not None else "projection_only",
                  source_sha256=ORIGINAL, projection_sha256=sha256(projection).hexdigest(),
                  historical_only=True, unreplicated_estimate="51.6% expiring in 2025-26",
                  observed=observed)
    if source is not None:
        ladder = expiry_ladder(projection)
        if ladder != annual_reference(source):
            raise ValueError("KA-CAP-02 expiry allocation differs from the original rows")
        result.update(as_of=AS_OF.isoformat(), day_count="Actual/365.25", unit="Dth/d", by_expiry=ladder)
    return result


def check(original: Path | None = None) -> dict:
    return compare(None if original is None else original.read_bytes())


def historical_log(original: Path, out: Path) -> dict:
    """Record the exact same-export observation without copying a source row."""
    import testlog_v1 as tl
    root = FIXTURE.parents[2]
    if out.exists() or out.is_symlink():
        raise FileExistsError("supply a fresh historical evidence path")
    start = time.monotonic_ns()
    pins = {"driver": tl.blake3_file(__file__), "ka": tl.blake3_file(str(FIXTURE)),
            "format": tl.blake3_file(tl.__file__),
            "registry": tl.blake3_file(str(root / "registries/gates.toml")),
            "stack_lock": tl.blake3_file(str(root / "franken-stack.lock"))}
    result = None
    try:
        source = original.read_bytes()
    except FileNotFoundError:
        verdict, reason = "NOT-RUN", "not run: fixture unobtainable (operator-supplied archive path checked)"
    else:
        pins["archive"] = tl.blake3_bytes(source)
        pins["archive_sha256"] = "sha256:" + sha256(source).hexdigest()
        try:
            result = compare(source)
        except (ValueError, ArithmeticError, KeyError, csv.Error):
            verdict, reason = "FAIL", "Historical export or projection differs from KA-CAP-02"
        else:
            verdict, reason = "PASS", None
    pins["fixtures"] = tl.blake3_bytes("\n".join(pins[k] for k in ("ka", "archive") if k in pins).encode())
    revision = "snapshot-" + tl.blake3_bytes(tl.canonical_json(pins).encode()).split(":")[1]
    pins["commit"] = tl.blake3_bytes(revision.encode())
    writer = tl.TestlogWriter("BD-141", str(root), __file__, "historical-only", pins, revision,
                             replay_argv=["python3", "-B", "tests/e2e/bd141_nbpl.py", "$ARCHIVE",
                                          "--testlog", "$FPLINE_TESTLOG_OUT"])
    observed = tl.capture_typed_value(result["observed"] if result else reason)
    if verdict == "NOT-RUN":
        observed = {"t": "not_run", "reason": reason}
    writer.emit(step="ka.same_export", gate="KA-CAP-02", inputs=pins, seed={"kind": "lab", "value": "141"},
                expected=dict(tl.capture_typed_value(EXPECTED), src="spec:BD-141"), cmp_op="eq",
                observed=observed, verdict=verdict, decision="accepted" if result else "withheld",
                reason=reason, refusal=None, fault=None, exec_rec=None,
                elapsed_ms=(time.monotonic_ns() - start) / 1e6)
    if result:
        start = time.monotonic_ns()
        annual = annual_reference(source)
        writer.emit(step="ka.by_expiry", gate="KA-CAP-02", inputs=pins, seed={"kind": "lab", "value": "141"},
                    expected=dict(tl.capture_typed_value(annual), src="spec:BD-141"),
                    observed=tl.capture_typed_value(result["by_expiry"]), cmp_op="eq",
                    verdict="PASS" if annual == result["by_expiry"] else "FAIL", decision="measured",
                    reason=None if annual == result["by_expiry"] else "Expiry allocation changed",
                    refusal=None, fault=None, exec_rec=None, elapsed_ms=(time.monotonic_ns() - start) / 1e6)
    report = writer.finish_and_write(str(out.absolute()))
    raw, trace = tl.validate_log_bytes(
        out.read_bytes(), expected_bead="BD-141", expected_bin_digests={}, log_path=out,
        registries=tl.TestlogRegistries(root / "registries"))
    if raw != report["log_digest"] or trace != report["trace_digest"]:
        raise ValueError("historical test log changed")
    return dict(report, result=result, reason=reason, eligible=False)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path)
    parser.add_argument("--testlog", type=Path)
    args = parser.parse_args()
    data = historical_log(args.archive, args.testlog) if args.testlog else check(args.archive)
    print(json.dumps(data, sort_keys=True))
    if args.testlog and data["verdict"] != "PASS":
        raise SystemExit(8)
