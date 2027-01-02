#!/usr/bin/env python3
"""BD-265: derive the Chicago gas-day and civil-date oracle tables from a signed IANA release.

The offsets come from IANA's reference zic and zdump, built from the pinned tzcode archive. The dates and ISO weeks
come from Python's datetime. No fpline crate is read or run.

Usage: generate_tables.py OUT_DIR [--cc COMPILER]
OUT_DIR must hold neither table yet. A JSON summary goes to stdout.
"""
import argparse
import base64
import bisect
import calendar
import datetime
import hashlib
import json
import pathlib
import re
import subprocess
import sys
import tarfile
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
RELEASE = "2026f"
SOURCES = HERE / "sources" / f"iana-{RELEASE}"
KEY_FINGERPRINT = "7e3792a9d8acf7d633bc1588ed97e90e62aa7e34"
ZONE = "America/Chicago"
CIVIL = "civil_1900_2200.csv"
GAS_DAYS = "chicago_gasdays_2026_2030.csv"
SHA512_DIGEST_INFO = bytes.fromhex("3051300d060960864801650304020305000440")
EPOCH = datetime.date(1970, 1, 1)
DAY = datetime.timedelta(days=1)
NINE_AM = 9 * 3600


def dearmor(text):
    """Return the binary packets of an ASCII-armored OpenPGP file (RFC 4880, section 6.2)."""
    lines = text.splitlines()
    start = next(i for i, line in enumerate(lines) if line.startswith("-----BEGIN PGP "))
    blank = next(i for i in range(start, len(lines)) if not lines[i].strip())
    body = []
    for line in lines[blank + 1:]:
        if line.startswith(("=", "-----END PGP ")):
            break
        body.append(line.strip())
    return base64.b64decode("".join(body), validate=True)


def packets(data):
    """Yield (tag, body) for each packet with a definite length."""
    at = 0
    while at < len(data):
        head = data[at]
        if not head & 0x80:
            raise ValueError("not an OpenPGP packet")
        at += 1
        if head & 0x40:
            tag, first = head & 0x3F, data[at]
            if first < 192:
                size, at = first, at + 1
            elif first < 224:
                size, at = ((first - 192) << 8) + data[at + 1] + 192, at + 2
            elif first == 255:
                size, at = int.from_bytes(data[at + 1:at + 5], "big"), at + 5
            else:
                raise ValueError("partial packet lengths are not supported")
        else:
            tag, kind = (head >> 2) & 0x0F, head & 3
            if kind == 3:
                raise ValueError("indeterminate packet lengths are not supported")
            width = 1 << kind
            size, at = int.from_bytes(data[at:at + width], "big"), at + width
        if at + size > len(data):
            raise ValueError("truncated OpenPGP packet")
        yield tag, data[at:at + size]
        at += size


def mpi(data, at):
    bits = int.from_bytes(data[at:at + 2], "big")
    end = at + 2 + (bits + 7) // 8
    return int.from_bytes(data[at + 2:end], "big"), end


def primary_key(armored):
    """Return (fingerprint, modulus, exponent) of the primary RSA key."""
    tag, body = next(packets(dearmor(armored)))
    if tag != 6 or body[0] != 4 or body[5] != 1:
        raise ValueError("expected a version 4 RSA public key")
    fingerprint = hashlib.sha1(b"\x99" + len(body).to_bytes(2, "big") + body).hexdigest()
    modulus, at = mpi(body, 6)
    exponent, _ = mpi(body, at)
    return fingerprint, modulus, exponent


def verify_signature(data, armored_signature, armored_key):
    """Check a detached RSA/SHA-512 signature over a binary document. Raise ValueError if it does not hold."""
    fingerprint, modulus, exponent = primary_key(armored_key)
    if fingerprint != KEY_FINGERPRINT:
        raise ValueError(f"signing key {fingerprint} is not the pinned key")
    (tag, body), *rest = packets(dearmor(armored_signature))
    if tag != 2 or rest:
        raise ValueError("expected exactly one signature packet")
    version, kind, algorithm, digest_kind = body[:4]
    if (version, kind, algorithm, digest_kind) != (4, 0, 1, 10):
        raise ValueError("expected a version 4 RSA/SHA-512 signature over a binary document")
    hashed_end = 6 + int.from_bytes(body[4:6], "big")
    unhashed_end = hashed_end + 2 + int.from_bytes(body[hashed_end:hashed_end + 2], "big")
    trailer = body[:hashed_end] + b"\x04\xff" + hashed_end.to_bytes(4, "big")
    digest = hashlib.sha512(data + trailer).digest()
    if body[unhashed_end:unhashed_end + 2] != digest[:2]:
        raise ValueError("signature does not match the archive")
    signature, _ = mpi(body, unhashed_end + 2)
    size = (modulus.bit_length() + 7) // 8
    tail = b"\x00" + SHA512_DIGEST_INFO + digest
    expected = b"\x00\x01" + b"\xff" * (size - 2 - len(tail)) + tail
    if pow(signature, exponent, modulus).to_bytes(size, "big") != expected:
        raise ValueError("signature does not match the archive")


def verify_release(sources=SOURCES):
    key = (sources / "signing-key.asc").read_text(encoding="ascii")
    for name in ("tzcode", "tzdata"):
        archive = sources / f"{name}{RELEASE}.tar.gz"
        signature = archive.with_name(archive.name + ".asc").read_text(encoding="ascii")
        verify_signature(archive.read_bytes(), signature, key)


def run(argv, cwd):
    done = subprocess.run(argv, cwd=cwd, capture_output=True, text=True, check=False)
    if done.returncode:
        raise RuntimeError(f"{argv[0]} exited {done.returncode}: {done.stderr.strip()[:2000]}")
    return done.stdout


def zdump_output(work, compiler, sources=SOURCES):
    """Build zic and zdump from the pinned archives, compile the zone and return zdump's listing of it."""
    source = work / "tz"
    for name in ("tzcode", "tzdata"):
        with tarfile.open(sources / f"{name}{RELEASE}.tar.gz") as archive:
            archive.extractall(source, filter="data")
    if (source / "version").read_text(encoding="ascii").strip() != RELEASE:
        raise ValueError("the archives are not the pinned release")
    # The two headers the release's Makefile writes before it compiles anything.
    (source / "tzdir.h").write_text('#define TZDEFAULT "/etc/localtime"\n#define TZDIR "/usr/share/zoneinfo"\n',
                                    encoding="ascii")
    (source / "version.h").write_text('static char const PKGVERSION[]="(tzcode) ";\n'
                                      f'static char const TZVERSION[]="{RELEASE}";\n'
                                      'static char const REPORT_BUGS_TO[]="tz@iana.org";\n', encoding="ascii")
    run([compiler, "-O1", "-o", "zic", "zic.c"], source)
    run([compiler, "-O1", "-DUSE_LTZ=1", "-o", "zdump", "zdump.c", "localtime.c", "strftime.c"], source)
    zones = work / "zones"
    run([str(source / "zic"), "-d", str(zones), "northamerica"], source)
    return run([str(source / "zdump"), "-V", "-c", "1899,2202", str(zones / ZONE)], source)


LINE = re.compile(r"  \w{3} (\w{3}) +(\d+) (\d\d):(\d\d):(\d\d) (\d+) UT = .* isdst=[01] gmtoff=(-?\d+)$")


def transitions(listing):
    """Read zdump -V. Return the first offset and the sorted (UTC second, new offset) changes."""
    months = {name: i for i, name in enumerate(calendar.month_abbr) if name}
    rows = []
    for line in listing.splitlines():
        found = LINE.search(line)
        if not found:
            raise ValueError(f"unexpected zdump line: {line!r}")
        month, day, hour, minute, second, year, offset = found.groups()
        moment = calendar.timegm((int(year), months[month], int(day), int(hour), int(minute), int(second)))
        rows.append((moment, int(offset)))
    if not rows or len(rows) % 2:
        raise ValueError("zdump must print two lines for each transition")
    first, changes = rows[0][1], []
    for (before, old), (after, new) in zip(rows[::2], rows[1::2]):
        if after != before + 1 or old != (changes[-1][1] if changes else first):
            raise ValueError("zdump transitions do not join up")
        changes.append((after, new))
    return first, changes


class Offsets:
    def __init__(self, listing):
        self.first, changes = transitions(listing)
        self.moments = [moment for moment, _ in changes]
        self.values = [value for _, value in changes]

    def at(self, moment):
        found = bisect.bisect_right(self.moments, moment)
        return self.values[found - 1] if found else self.first

    def nine_am(self, day):
        """Return the UTC second and offset of 09:00 local time. Exactly one offset must fit."""
        local = (day - EPOCH).days * 86400 + NINE_AM
        fits = [o for o in {self.first, *self.values} if self.at(local - o) == o]
        if len(fits) != 1:
            raise ValueError(f"09:00 on {day} has {len(fits)} offsets")
        return local - fits[0], fits[0]


def tables(listing):
    offsets = Offsets(listing)
    civil = ["date,unix_day,iso_year,iso_week,iso_weekday,offset_seconds_at_0900"]
    day = datetime.date(1900, 1, 1)
    while day <= datetime.date(2200, 12, 31):
        year, week, weekday = day.isocalendar()
        civil.append(f"{day},{(day - EPOCH).days},{year},{week},{weekday},{offsets.nine_am(day)[1]}")
        day += DAY
    gas = ["date,start_unix_seconds,end_unix_seconds,hours"]
    day = datetime.date(2026, 1, 1)
    while day <= datetime.date(2030, 12, 31):
        start, end = offsets.nine_am(day)[0], offsets.nine_am(day + DAY)[0]
        hours, odd = divmod(end - start, 3600)
        if odd:
            raise ValueError(f"gas day {day} is not a whole number of hours")
        if hours != 24:
            gas.append(f"{day},{start},{end},{hours}")
        day += DAY
    return {CIVIL: ("\n".join(civil) + "\n").encode("ascii"), GAS_DAYS: ("\n".join(gas) + "\n").encode("ascii")}


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("out", type=pathlib.Path)
    parser.add_argument("--cc", default="cc")
    options = parser.parse_args()
    verify_release()
    with tempfile.TemporaryDirectory(prefix="bd-265-tz-") as work:
        listing = zdump_output(pathlib.Path(work), options.cc)
    # zdump starts each line with the path it was given, which changes from run to run.
    plain = "".join(ZONE + line[line.index("  "):] + "\n" for line in listing.splitlines())
    made = tables(listing)
    options.out.mkdir(parents=True, exist_ok=True)
    for name, raw in made.items():
        with open(options.out / name, "xb") as file:
            file.write(raw)
    print(json.dumps({"release": RELEASE, "zone": ZONE, "signatures": "verified", "signing_key": KEY_FINGERPRINT,
                      "zdump_sha256": hashlib.sha256(plain.encode()).hexdigest(),
                      "zdump_lines": len(plain.splitlines()),
                      "tables": {name: hashlib.sha256(raw).hexdigest() for name, raw in made.items()}}, sort_keys=True))
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (ValueError, RuntimeError, OSError, StopIteration, IndexError) as error:
        print(f"BD-265 table generation failed: {error}", file=sys.stderr)
        sys.exit(1)
