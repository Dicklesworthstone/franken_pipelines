# Crate Contract: fpline-time

- Crate: fpline-time
- Layer: S0
- Owners: §9, §38
- First ship: M0
- Bead: BD-016 (fpl-bd-016-0fw), partial qualification
- **Earliest consuming bead:** `BD-021` (`fpl-bd-021-uvv`)

## Purpose

Provide one explicit temporal vocabulary for civil dates, gas days, nomination
and production months, accounting periods, filing deadlines and evidence clocks.
Calculations depend on supplied source versions and timezone bytes, never the
host timezone or an assumed 24-hour gas day.

## Inputs

Checked Gregorian dates, local clock times, Unix-second instants, source-linked
calendar and cycle rows, jurisdiction/authority/rule scope, effective calendar
versions, holiday rows, typed TIME providers, and BLAKE3-pinned TZif files.
A canonical manifest binds the timezone release, zone names and raw file digests.
The in-memory registry checks are not authority, source-review or registry-epoch
admission.

## Outputs

Civil and ISO-week coordinates; half-open physical spans; gas-day duration and
elapsed-hour slots; complete cycle deadlines and flow-start coordinates; distinct
liquids nomination and production months; versioned business-day and filing
receipts; imported timestamps with their declared clocks; quad-temporal and legal
stamps; conservative temporal eligibility predicates. Output fields are Exact
integer, identifier and digest representations.

## Invariants

All value fields are private and valid at construction. Civil dates span
0001-01-01 through 9999-12-31; arithmetic never wraps. Gregorian arithmetic and
ISO weeks use integer algorithms. A Month is not a gas day or a production month.

A gas day runs from its calendar's declared local start to the next date's
declared local start. Both endpoints resolve under the same pinned snapshot.
NAESB/CCT days have 23, 24 or 25 hours; tests cover the entire 2026–2030 exception
set. Other registered zones retain their exact duration; hours() refuses a
nonintegral-hour duration. No API silently divides a DST day by 24. Elapsed slots
are monotone UTC instants even where local wall hours repeat.

The five-cycle table retains its source evidence. Timely and Evening refer to
the prior civil date; ID1/ID2/ID3 flow starts are 5/9/13 elapsed hours after the
NAESB start. Event ordering is checked both in registered wall coordinates and
in resolved UTC. EPSQ arithmetic and its tariff-selected divisor belong to the
scheduler.

Timezone parsing validates both TZif compatibility and 64-bit blocks, lengths,
counts, sorted transitions, type indices, abbreviations, indicator flags and
footer continuity. Local gaps and repeated times refuse explicitly. POSIX M-rule
future transitions use the prior offset and neighboring years; historical dates
use the captured transition table. Unknown zones never fall back to UTC.

Business-day calculations require the requested jurisdiction, authority, rule
and zone, with a unique applicable source version. Missing, expired, conflicting
or wrong-scope calendars yield typed unavailability and no derived date. The FERC
filing calendar, liquids tariff calendar and posting calendar remain distinct.
D + 3 on the gas-day clock is not replaced by business-day addition.

Availability is a closed supported interval or explicitly Unknown. Decision
eligibility uses its latest endpoint and separate authority-cut membership.
Physical, collection, availability/publication and record clocks remain distinct.
A legal effective interval may precede its issuer act. No due date substitutes
for observed availability, and these predicates do not authorize recipients,
lanes or observation-policy access.

## Refusals

Domain refusals 103 (SupportMismatch), 184 (unknown zone or undeclared clock) and
186 (GasDayBoundaryMismatch) retain exit 3. Calendar unavailability has its own
typed result. Ambiguous/nonexistent local times, malformed or unsupported TZif,
digest mismatch and numeric overflow remain distinct errors; no unregistered
refusal number is invented.

## Determinism class

Exact for the public value records and their fields, conditional on supplied
inputs. No float, clock sampling, ambient timezone, chrono or time dependency,
filesystem read or network request is used by the calendar algorithms.
The Clock wrapper delegates only through an explicit TimeCapability provider;
runtime authorization of that provider remains the runtime's responsibility.

## Evidence class of outputs

These are neutral temporal calculations with retained provenance. A digest
match proves byte identity, not source authenticity or production qualification.
Synthetic calendar rows remain labelled synthetic. Supplied reviewed-tariff
references are retained and still require admission by their owning registry.
Filing rules are source-linked inputs, not implicit claims of current law.

## Validity domain

Civil dates 0001–9999; integral Unix seconds without leap-second scale.
TZif versions 2 and 3, fixed offsets, explicit transitions and POSIX M.m.w
daylight rules are supported. Version 3 signed transition times are accepted
within their bounded range. J/n rules, transition-time suffix extensions,
leap-bearing files and unsupported versions fail explicitly. An empty future
footer with historical transitions refuses requests after the last transition;
it does not invent an indefinitely valid offset.

Snapshots are bounded to 1,024 zones, 4 MiB per TZif, 100,000 transitions per zone,
256 local types and 65,536 abbreviation bytes. Snapshot manifests are canonical
and independent of file input order. Gas calendar identities bind the snapshot.

## Oracles

The independently generated regression corpus in fixtures binds exact copied
IANA 2026c America/Chicago TZif bytes, 109,938 civil/ISO/09:00-offset rows for
1900–2200, and all ten exceptional gas days in 2026–2030. Its generator uses
Python's standard datetime and ZoneInfo.from_file against the pinned bytes,
without reading or executing this Rust implementation. The manifest and tests
pin exact digests. It is labelled local regression evidence, not BD-265's
reviewed/signed production clock pack.

Stipulated cycle times, filing examples and nomination dates come from BD-016.
Minimal synthetic TZif encodings exercise fixed and southern-hemisphere future
rules; they are not represented as real tariff or source captures.

## Known gaps

BD-041 reviewed source capture and BD-265's independently reviewed Order 809,
three-tariff, signed tzdata/tzcode and zic/zdump oracle pack remain absent.
Production eCFR edition verification belongs to BD-066. Full versioned registry
loading/admission, authority anchors, runtime TIME capability admission,
production claim admission, the integrated CLI and the candidate-bound
FMT-TESTLOG-1/CAS end-to-end qualification are not claimed.

The independent fixture generator was run separately. Rust source was reviewed
and syntax-formatted; runtime tests, compile-fail doctests and Clippy require
the repository's rch validation path. These checks are not implied by the
presence of test source. No gate or bead is closed by this implementation.
