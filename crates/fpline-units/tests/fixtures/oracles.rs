// Generated mechanically from the independent Fraction oracle, not candidate output.
pub struct Oracle { pub id: &'static str, pub numerator: i128, pub denominator: u128, pub mantissa: i128, pub scale: u8 }
pub const ORACLES: &[Oracle] = &[
    Oracle { id: "KA-SUB-01", numerator: 1841250, denominator: 1837, mantissa: 1002314, scale: 3 },
    Oracle { id: "KA-SUB-01-INVERSE-ROUNDED", numerator: 920625409, denominator: 920625, mantissa: 1000000, scale: 3 },
    Oracle { id: "PSI-EXACT", numerator: 8896443230521, denominator: 1290320000, mantissa: 6894757293168361, scale: 12 },
    Oracle { id: "KA-SUB-02", numerator: 18677382000000, denominator: 1270920461503, mantissa: 14695948775513, scale: 12 },
    Oracle { id: "KA-SUB-05", numerator: 9936705933, denominator: 62500000000, mantissa: 158987294928, scale: 12 },
    Oracle { id: "KA-SUB-03", numerator: 52752792631, denominator: 50000000000, mantissa: 105505585262, scale: 11 },
    Oracle { id: "TEMP-ABS-32F", numerator: 5463, denominator: 20, mantissa: 27315, scale: 2 },
    Oracle { id: "TEMP-ABS-60F", numerator: 51967, denominator: 180, mantissa: 288705555556, scale: 9 },
    Oracle { id: "TEMP-DELTA-1F", numerator: 5, denominator: 9, mantissa: 555555556, scale: 9 },
    Oracle { id: "GAUGE-WITH-ATM", numerator: 64337, denominator: 125, mantissa: 514696, scale: 3 },
    Oracle { id: "HV-MATCHING-BASE", numerator: 1030, denominator: 1, mantissa: 1030000, scale: 3 },
    Oracle { id: "GSV-TO-NSV", numerator: 9950, denominator: 1, mantissa: 995000, scale: 2 },
    Oracle { id: "OIL-CALENDAR-FEB-2027", numerator: 16380000, denominator: 1, mantissa: 1638000000, scale: 2 },
    Oracle { id: "OIL-CALENDAR-MAR-2027", numerator: 18135000, denominator: 1, mantissa: 1813500000, scale: 2 },
];
pub fn oracle(id: &str) -> &'static Oracle { ORACLES.iter().find(|o|o.id==id).expect("independent oracle id") }
