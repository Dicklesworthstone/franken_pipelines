# Independent local time regressions

These fixtures are development regression inputs. They are **not** the reviewed
BD-041/BD-265 temporal oracle pack, and they establish no delivery-gate PASS.
The implementation and fixture computations were assigned to different agents.
The fixture agent did not read or execute `fpline-time` before computing these
expected answers.

## Snapshot provenance

`iana-2026c/America_Chicago.tzif` is an unchanged copy of
`/usr/share/zoneinfo/America/Chicago` in the execution environment. It is a
3,592-byte TZif version 2 file with the POSIX footer
`CST6CDT,M3.2.0,M11.1.0`. The installed `tzdata.zi` starts with `# version 2026c`
and labels its zic input public domain. Its SHA-256 at extraction was
`af5c1d3bebe136d372c131bb1a45725f955a8cc2a5ae2fc5a31d3b372e145f49`.
No signed upstream release archive or release-signature verification is claimed.

The zone file's digests are:

- SHA-256: `feba326ebe88eac20017a718748c46c68469a1e7f5e7716dcb8f1d43a6e6f686`
- BLAKE3: `c297c8c60400f9a5c0051faad0b44086318366dfd490d09753c7712627929f05`

## Expected-answer method

`generate_regressions.py` uses Python 3's standard-library `datetime` for dates,
Unix day numbers and ISO weeks, and `zoneinfo.ZoneInfo.from_file` to read the
exact pinned TZif bytes. The generation run used Python 3.12.14. It does not use
the system's ambient zone lookup, a candidate calendar formula or candidate
Rust. Gas-day lengths are differences of UTC instants; subtracting same-zone
Python datetimes would incorrectly count wall-clock hours on DST days.

- `civil_1900_2200.csv` contains every civil date from 1900-01-01 through
  2200-12-31: 109,938 rows, Unix epoch day, ISO year/week/weekday, and Chicago's
  UTC offset in seconds at 09:00 local. This includes historical rules and
  POSIX-footer extrapolation beyond the last explicit TZif transition.
- `chicago_gasdays_2026_2030.csv` contains the ten non-24-hour gas days with
  UTC start/end epoch seconds and duration. All unlisted dates in those five
  years are 24-hour days. Consumers must check that complete set, not merely
  the listed rows.
- `regression_manifest.json` pins file sizes and SHA-256/BLAKE3 digests and
  explicitly records the absence of production qualification. BLAKE3 uses
  the repository's existing `tests/e2e/testlog_v1.py` helper, not candidate
  time code.

Reproduce and compare every byte from the repository root:

```bash
python3 crates/fpline-time/fixtures/generate_regressions.py
```

The generator refuses to replace differing bytes, including with `--write`.
That option only creates missing outputs during initial capture. Changed zone
data requires a new fixture version. The missing reviewed tariff/Order 809
transcriptions, signed IANA capture and independent qualification remain with
BD-041 and BD-265; these regression files must not be substituted for them.
