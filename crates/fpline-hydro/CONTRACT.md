# Crate Contract: `fpline-hydro`

- **Crate:** `fpline-hydro`
- **Layer (§42.2):** `E`
- **Subsystem (§42.3):** `Linepack (gas)`
- **kLOC TARGET (§42.3):** `22.0`
- **First-ship milestone (§42.3, §42.4):** `M3`
- **Authoring bead:** `BD-209`
- **Earliest consuming bead:** `BD-212`

## Purpose

Solve how gas settles and moves in a pipeline network: pressure at every place, flow through every pipe and station, and
the gas held in the line, both at rest and through a day of station trips, valve moves and changing demand. It also finds
the most a customer can take, and follows the pressure wave of a valve closing on a liquid line.

## Inputs

One network document, read by `Model::read`. It has one item to a line: `system`, `gas`, `place`, `pipe`, `station`,
`regulator`, `valve`, `run` and `at`. The module `model` shows an example, and `fixtures/linepack/` holds two. Values are
in SI units and each name says which. A misspelt name, a missing value or a repeated item is refused with its line.

- Every connected part of the network needs a place whose pressure is held.
- A pipe has a roughness or one Darcy friction factor. Its bore is the inside diameter.
- A station needs at least one of an outlet pressure, a pressure ratio and a shaft power. It works to the tightest.
- `Surge::read` takes one `surge` line: a tank, a level liquid line, and a valve that closes evenly. It needs the pressure
  at which the liquid boils (`vapour_pa`, counted from a vacuum), and has no default for it.

## Outputs

`Snapshot`, `DayReport`, `CapacityReport`, `SurgeReport`, `Choice` and `DailyChange`. Every number is a `CanonicalF64` whose field name ends in its
unit. A day carries a receipt: the digest of the network, θ, the step sizes, how many steps and iterations it took, steps
shortened after events counted apart from steps halved for the solver, what held each station before and after every event,
and the worst gain or loss of gas in any step.

## Invariants

- The steady state is the step with its storage and inertia terms removed, in one code path (INV-HYD-02).
- A step changes the gas in the pipes by what crossed the boundary, to 1e-12 of the gas held (INV-HYD-01).
- Stored gas follows the slope of the equation of state, never a constant Z where Z varies (A-02).
- Friction opposes the flow, follows 64/Re below a Reynolds number of 2,300, and has a finite slope at rest (P-03).
- A pressure above an operating limit is solved as it is and recorded. It is never held down to the limit (INV-HYD-13).
- Every event starts a step of its own.
- An answer that did not settle is a refusal with the worst places named, never a state (INV-HYD-10).

## Refusals

The plan's §7.6 defines each code. This crate answers with:

- Newton's method did not settle, or links side by side leave open how the gas divides between them (`FPLINE-REF-130`);
- no steady flow meets the conditions, because a pressure ran down below that of the air or below half the lowest pressure
  the document names, or a customer falls below their floor; the places are named (`FPLINE-REF-131`);
- gas faster than 0.3 of the speed of sound, or a Reynolds number above 1e8 (`FPLINE-REF-132`);
- a step within a day above 30 minutes, or a wave that crosses more than one cell in a step (`FPLINE-REF-133`);
- a station that keeps switching between two limits within one step (`FPLINE-REF-134`);
- a wave window that used its budget of steps before its end, or a wave that would take a liquid line below the pressure of
  the air or the pressure at which it boils, whichever is higher, where the liquid can part (`FPLINE-REF-230`);
- a setpoint above the limit where it delivers, or a surge above its limit (`FPLINE-REF-490`).

A document or option that cannot be used is a usage error and carries no code.

## Determinism class

`DeterministicPerIsa` (§43.1): the same input gives the same bits on one instruction set, on any number of threads.
Powers and logarithms come from `fpline_core::det`, and every reduction runs in a fixed order.

## Evidence class of outputs

`ModelledUncalibrated`, exported as `EVIDENCE`. No named pipeline has passed GATE-HYD-CAL, so no output is a measurement or
a statement about a real system's pressures (INV-HYD-05).

## Validity domain

Single-phase gas at one temperature. Steps of up to 30 minutes with θ from 0.50 to 0.55. At θ = 0.50 the scheme rings after
a sudden trip; the default is 0.55, with steps of 5 minutes that start at 30 seconds after an event. `tests/adequacy.rs`
holds that default to D-15's contract on 100 made-up days of each fixture network, against steps of a minute at most on a
mesh four times as fine: 1% of the day's swing in linepack, 0.05 MPa on the lowest delivery and 1% of shaft work at the
95th percentile. It holds it to the same contract on the same days against the acoustic solver in `tests/acoustic` (R3 of
GATE-PHYS-ADEQ), which follows every sound wave, keeps the convective term and shares no code with this crate. Both passed
in the verifier's run at 0c9ca39b on 2026-12-24. Up to 1,500 places. The surge check covers one level line with a tank at its start.

`Model::choose` measures the same three on the caller's own network and events, for the settled state and for steps from
30 minutes down to 2, and names the cheapest that is accurate enough. It judges the steps and the cells, not the
equations. It refuses (230) when the finer run it judges by hasn't itself settled to a fifth of what is allowed.

## Oracles

`scripts/hydro_reference.py` computes the known answers by other methods: closed forms for one pipe and one compressor,
scipy's `root` on squared pressures for the 26-place Y network, and Radau on a staggered grid for the station trip. The
tests in `src/tests/` compare against them. The wave check is Joukowsky's ρ·a·v, with its period of 4L/a.

## Known gaps

- Temperature along the pipe, gas composition and quality tracking.
- Compressor maps with surge, choke and speed limits (refusal 135), and units run in parallel or in series. Links side by side
  that hold the same pressure are refused (130); draw them as one.
- The compiled route graph of `alignment` as the only way in (INV-HYD-06). Documents are written by hand for now.
- `Model::daily_change` gives the range that unsure inputs put on a day's change in stored gas. It leaves out what the
  model gets wrong, and it has no second equation of state (GERG-2008 or DETAIL) to give §13.9's `eos_model_gap`.
- Calibration (GATE-HYD-CAL).
- Pumps and slack flow on liquid lines. A line whose liquid would part is refused, not followed.
