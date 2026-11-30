#!/usr/bin/env python3
"""BD-014 independent arithmetic oracles from the plan's closed forms.
No candidate Rust code is imported or executed. All arithmetic is rational;
the only decimal rounding is the explicit final HalfEven step.
"""
from fractions import Fraction as F
from pathlib import Path
import hashlib
import json

def rational(value):
    value = F(value)
    return {"numerator": str(value.numerator), "denominator": str(value.denominator)}

def half_even(value, scale):
    value = F(value)
    units, remainder = divmod(abs(value.numerator) * 10 ** scale, value.denominator)
    if 2 * remainder > value.denominator or (2 * remainder == value.denominator and units % 2):
        units += 1
    return -units if value < 0 else units

def answer(case_id, expression, inputs, value, unit, scale, **extra):
    return {
        "id": case_id, "expression": expression, "inputs": inputs,
        "exact": rational(value), "unit": unit,
        "rounded": {"mantissa": str(half_even(value, scale)), "scale": scale, "mode": "HalfEven"},
        **extra,
    }

inch_m = F(127, 5000)
pound_kg = F("0.45359237")
gravity = F("9.80665")
psi_pa = pound_kg * gravity / inch_m ** 2
atm_psi = F(101325) / psi_pa
bbl_m3 = 42 * 231 * inch_m ** 3
btu_it_j = F(105505585262, 100000000)
dth_gj = 1000000 * btu_it_j / 1000000000
rebase = F("14.73") / F("14.696")
original_mcf = F("1000.000")
rebased_mcf = original_mcf * rebase
rounded_mcf = F(half_even(rebased_mcf, 3), 1000)
roundtrip_mcf = rounded_mcf / rebase

assert psi_pa == F(8896443230521, 1290320000)
assert bbl_m3 == F(9936705933, 62500000000)
assert dth_gj == F("1.05505585262")
assert abs(rebase - F("1.0023135547")) <= F(1, 10**10)
assert abs(atm_psi - F("14.695948776")) <= F(1, 10**9)

cases = [
    answer("KA-SUB-01", "1000 * (14.73 / 14.696) * (T2 / T1) * (Z2 / Z1)",
           {"volume_mcf": "1000.000", "p1_psia": "14.73", "p2_psia": "14.696",
            "t1_f": "60", "t2_f": "60", "z1": "1", "z2": "1", "water": "Dry"},
           rebased_mcf, "Mcf", 3, factor=rational(rebase), authority_cap="ModelledUncalibrated"),
    answer("KA-SUB-01-INVERSE-ROUNDED", "round_half_even(1000 * 14.73 / 14.696, 3) * 14.696 / 14.73",
           {"volume_mcf": str(rounded_mcf), "source_mantissa": str(half_even(rebased_mcf, 3)),
            "source_scale": 3, "p1_psia": "14.696", "p2_psia": "14.73"},
           roundtrip_mcf, "Mcf", 3, factor=rational(1 / rebase),
           exact_error_from_1000=rational(roundtrip_mcf - original_mcf),
           rounded_error_mantissa=str(half_even(roundtrip_mcf, 3) - 1000000)),
    answer("PSI-EXACT", "(0.45359237 * 9.80665) / (0.0254 ** 2)",
           {"pound_kg": "0.45359237", "gravity_m_s2": "9.80665", "inch_m": "0.0254"},
           psi_pa, "Pa/psi", 12),
    answer("KA-SUB-02", "101325 / ((0.45359237 * 9.80665) / (0.0254 ** 2))",
           {"pressure_pa": "101325", "psi_pa": rational(psi_pa)}, atm_psi, "psia", 12),
    answer("KA-SUB-05", "42 * 231 * (127 / 5000) ** 3",
           {"barrels": "1", "gallons_per_barrel": "42", "cubic_inches_per_gallon": "231",
            "inch_m": rational(inch_m)}, bbl_m3, "m3", 12),
    answer("KA-SUB-03", "1000000 * (105505585262 / 100000000) / 1000000000",
           {"dth_it": "1", "btu_per_dth": "1000000", "btu_it_j": rational(btu_it_j),
            "joules_per_gj": "1000000000"}, dth_gj, "GJ", 11),
    answer("TEMP-ABS-32F", "(32 + 459.67) * 5 / 9", {"fahrenheit_absolute": "32"},
           (F(32) + F("459.67")) * F(5, 9), "K", 2),
    answer("TEMP-ABS-60F", "(60 + 459.67) * 5 / 9", {"fahrenheit_absolute": "60"},
           (F(60) + F("459.67")) * F(5, 9), "K", 9),
    answer("TEMP-DELTA-1F", "1 * 5 / 9", {"fahrenheit_delta": "1"},
           F(5, 9), "K_delta", 9),
    answer("GAUGE-WITH-ATM", "500 + 14.696",
           {"gauge_psi": "500", "atmospheric_claim_psia": "14.696",
            "claim_scope": "illustrative stated atmosphere; no measured site claim implied"},
           F(500) + F("14.696"), "psia", 3),
    answer("HV-MATCHING-BASE", "1000 * 1.030",
           {"volume_mcf": "1000", "hv_mmbtu_per_mcf": "1.030", "btu_definition": "IT",
            "base": "BASE-US-1473-60F-DRY", "water": "Dry", "claim_scope": "same meter and period"},
           F(1000) * F("1.030"), "Dth", 3),
    answer("GSV-TO-NSV", "10000.00 * (1 - 0.005)",
           {"gsv_bbl": "10000.00", "sediment_water_fraction": "0.005",
            "from_basis": "Gsv60F", "to_basis": "Nsv60F"},
           F("10000.00") * (1 - F("0.005")), "bbl", 2),
    answer("OIL-CALENDAR-FEB-2027", "585000 * 28",
           {"barrels_per_calendar_day": "585000", "calendar_days": "28", "month": "2027-02"},
           F(585000) * 28, "bbl", 2, time_basis="CalendarDay", preserve_input_time_basis=True),
    answer("OIL-CALENDAR-MAR-2027", "585000 * 31",
           {"barrels_per_calendar_day": "585000", "calendar_days": "31", "month": "2027-03"},
           F(585000) * 31, "bbl", 2, time_basis="CalendarDay", preserve_input_time_basis=True),
]

document = {
    "schema": 1,
    "bead": "BD-014",
    "source": "COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md sections 38.2-38.4 and 38.11; BD-014 unit-test closed forms",
    "computed_by": "audit_bootstrap review agent, independently of the units implementation agent",
    "method": "Python standard-library fractions.Fraction; integer-only final HalfEven rounding",
    "scope": "Illustrative arithmetic oracles from the plan's stipulated constants; not measured claims or independently qualified tariff/standards registry rows",
    "rounding_scope": "Mcf and Dth scale 3 and bbl scale 2 are specified by BD-014; other display scales are fixture choices, with exact rational results authoritative",
    "cases": cases,
}
payload = (json.dumps(document, ensure_ascii=False, sort_keys=True, separators=(",", ":")) + "\n").encode("utf-8")
dest = Path("/tmp/bd014-oracles-independent.json")
dest.write_bytes(payload)
print(json.dumps({"path": str(dest), "bytes": len(payload), "sha256": hashlib.sha256(payload).hexdigest(),
                  "cases": [{"id": row["id"], "exact": row["exact"], "rounded": row["rounded"]} for row in cases]}, indent=2))
