"""R5 A-01: physical/title/tracker separation in the period close (P5 §39.6).

Numpy-only. Run: python3 -I planning/review/R5-sims/P5/a01_close_policy.py

Compares the superseded §39.6 rule (G = U - r_U*R, refuse if |G| > band; liquids
U = R - D - dLF - dT - PLA) with a ClosePolicy that keeps four components apart:
physical balance, title allocation, tracker reconciliation and settlement status.
All quantities are illustrative inputs, not measurements.
"""
import numpy as np


def old_gas(R, D, F, dLP, dS, retained, band):
    U = R - D - F - dLP - dS
    G = U - retained
    return U, G, ("refuse" if abs(G) > band else "accept")


def new_gas(R, D, F, dLP, dS, retained, band, pipeline_owned_dinv):
    """Return the component vector of the ClosePolicy.

    physical: matched-basis residual, no tariff term.
    title: shippers' title = receipts - deliveries - retained - d(imbalance);
           pipeline's in-kind account = retained - fuel - LAUF - d(owned inventory) - in-kind receivable.
    tracker: retained collections minus eligible actual (fuel + LAUF), the §19.4 increment
             (positive = over-recovery owed to shippers).
    """
    U = R - D - F - dLP - dS
    physical = "in_band" if abs(U) <= band else "discrepancy"
    d_imbalance = R - D - retained  # shipper imbalance change that closes shipper title exactly
    shipper_title_residual = R - D - retained - d_imbalance
    pipeline_title_residual = retained - F - U - pipeline_owned_dinv + d_imbalance
    tracker_increment = retained - (F + U)
    return {
        "U": U,
        "physical": physical,
        "shipper_title_residual": shipper_title_residual,
        "shipper_imbalance_change": d_imbalance,
        "pipeline_title_residual": pipeline_title_residual,
        "tracker_increment": tracker_increment,
    }


def old_liquids(R, D, dLF, dT, PLA, band):
    U = R - D - dLF - dT - PLA
    return U, ("refuse" if abs(U) > band else "accept")


def new_liquids(R, D, dLF, dT, PLA, band, carrier_owned_dinv):
    U = R - D - dLF - dT
    physical = "in_band" if abs(U) <= band else "discrepancy"
    shipper_entitlement = R - PLA  # settlement deduction applied only in the settlement schedule
    shipper_settlement_residual = shipper_entitlement - D
    carrier_title_residual = PLA - U - carrier_owned_dinv
    return {
        "U": U,
        "physical": physical,
        "shipper_settlement_residual": shipper_settlement_residual,
        "carrier_title_residual": carrier_title_residual,
    }


def main():
    band = 3.0
    print("== Gas case A: zero physical residual, nonzero retention (review counterexample)")
    R, D, F, dLP, dS, ret = 1000.0, 990.0, 0.0, 10.0, 0.0, 10.0
    U, G, verdict = old_gas(R, D, F, dLP, dS, ret, band)
    print(f"superseded rule: U = {U:g}, G = U - r*R = {G:g}, |G| = {abs(G):g} vs band {band:g} -> {verdict}")
    a = new_gas(R, D, F, dLP, dS, ret, band, pipeline_owned_dinv=10.0)
    print(f"ClosePolicy: {a}")
    assert verdict == "refuse" and G == -10.0
    assert a["physical"] == "in_band" and a["U"] == 0.0
    assert a["shipper_title_residual"] == 0.0 and a["shipper_imbalance_change"] == 0.0
    assert a["pipeline_title_residual"] == 0.0
    assert a["tracker_increment"] == 10.0

    print("\n== Gas case B: nonzero physical residual exactly matched by retention")
    R, D, F, dLP, dS, ret = 1000.0, 990.0, 0.0, 0.0, 0.0, 10.0
    U, G, verdict = old_gas(R, D, F, dLP, dS, ret, band)
    print(f"superseded rule: U = {U:g}, G = {G:g} -> {verdict}")
    b = new_gas(R, D, F, dLP, dS, ret, band, pipeline_owned_dinv=0.0)
    print(f"ClosePolicy: {b}")
    assert verdict == "accept" and G == 0.0
    assert b["physical"] == "discrepancy" and b["U"] == 10.0
    assert b["tracker_increment"] == 0.0 and b["pipeline_title_residual"] == 0.0

    print("\n== Gas case C: vintage correction changes measurement, tariff unchanged")
    r = 0.01
    v1 = dict(R=1000.0, D=990.0, F=0.0, dLP=10.0, dS=0.0)
    v2 = dict(v1, R=1002.0)  # PPA: receipt meter corrected by +2 Dth; written as a new vintage
    c1 = new_gas(**v1, retained=r * v1["R"], band=band, pipeline_owned_dinv=10.0)
    c2 = new_gas(**v2, retained=r * v2["R"], band=band, pipeline_owned_dinv=10.0)
    print(f"v1: {c1}")
    print(f"v2: {c2}")
    assert c1 == new_gas(**v1, retained=10.0, band=band, pipeline_owned_dinv=10.0)  # v1 unchanged
    assert np.isclose(c2["U"], 2.0) and c2["physical"] == "in_band"
    assert np.isclose(c2["shipper_title_residual"], 0.0)

    print("\n== Gas case D: tariff change changes retention, physical trajectory unchanged")
    base = dict(R=1000.0, D=990.0, F=0.0, dLP=10.0, dS=0.0)
    d1 = new_gas(**base, retained=10.0, band=band, pipeline_owned_dinv=10.0)
    d2 = new_gas(**base, retained=12.0, band=band, pipeline_owned_dinv=10.0)
    _, G1, v_1 = old_gas(**base, retained=10.0, band=band)
    _, G2, v_2 = old_gas(**base, retained=12.0, band=band)
    print(f"r = 1.0%: {d1}; superseded G = {G1:g} ({v_1})")
    print(f"r = 1.2%: {d2}; superseded G = {G2:g} ({v_2})")
    assert d1["U"] == d2["U"] == 0.0 and d1["physical"] == d2["physical"] == "in_band"
    assert d2["tracker_increment"] == 12.0 and d2["shipper_imbalance_change"] == -2.0
    assert d2["pipeline_title_residual"] == 0.0

    print("\n== Liquids case A: zero physical residual, PLA deducted in settlement")
    lband = 50.0  # illustrative meter band, 0.05% of 100,000 bbl
    R, D, dLF, dT, PLA = 100000.0, 99800.0, 0.0, 200.0, 0.002 * 100000.0
    U, verdict = old_liquids(R, D, dLF, dT, PLA, lband)
    la = new_liquids(R, D, dLF, dT, PLA, lband, carrier_owned_dinv=200.0)
    print(f"superseded rule: U - PLA = {U:g} vs band {lband:g} -> {verdict}")
    print(f"ClosePolicy: {la}")
    assert verdict == "refuse" and U == -200.0
    assert la["physical"] == "in_band" and la["U"] == 0.0
    assert la["shipper_settlement_residual"] == 0.0 and la["carrier_title_residual"] == 0.0

    print("\n== Liquids case B: physical loss hidden by an equal PLA")
    R, D, dLF, dT = 100000.0, 99800.0, 0.0, 0.0
    U, verdict = old_liquids(R, D, dLF, dT, PLA, lband)
    lb = new_liquids(R, D, dLF, dT, PLA, lband, carrier_owned_dinv=0.0)
    print(f"superseded rule: U - PLA = {U:g} -> {verdict}")
    print(f"ClosePolicy: {lb}")
    assert verdict == "accept" and U == 0.0
    assert lb["physical"] == "discrepancy" and lb["U"] == 200.0

    print("\nALL ASSERTIONS PASSED")


if __name__ == "__main__":
    main()
