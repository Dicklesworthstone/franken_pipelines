//! Exact definitions from the plan §38.2 and the identified physical-unit
//! definitions below. Tariff-dependent heating values are deliberately absent;
//! Btu definitions other than IT require a cited row.
use crate::Rational;
fn ratio(n: i128, d: u128) -> Rational {
    Rational::new(n, d).expect("positive exact constant denominator")
}
pub fn foot_metres() -> Rational {
    ratio(381, 1250)
}
pub fn survey_foot_metres() -> Rational {
    ratio(1200, 3937)
}
pub fn inch_metres() -> Rational {
    ratio(127, 5000)
}
pub fn mile_metres() -> Rational {
    ratio(201168, 125)
}
pub fn gallon_cubic_metres() -> Rational {
    ratio(473176473, 125000000000)
}
pub fn barrel_cubic_metres() -> Rational {
    ratio(9936705933, 62500000000)
}
pub fn mcf_cubic_metres() -> Rational {
    ratio(55306341, 1953125)
}
pub fn pound_kilograms() -> Rational {
    ratio(45359237, 100000000)
}
pub fn standard_gravity() -> Rational {
    ratio(196133, 20000)
}
/// Physical hour = 3600 seconds, independently of calendar or gas-day length.
pub fn hour_seconds() -> Rational {
    Rational::from_integer(3600)
}
/// Mechanical horsepower = 550 international foot-pound-force per second.
/// The exact ratio is 550 × (381/1250) × (45359237/100000000)
/// × (196133/20000). The NIST SP 811 Appendix B.9 power table identifies
/// this definition separately from electric, metric, boiler and water hp.
pub fn mechanical_horsepower_watts() -> Rational {
    ratio(37284993579113511, 50000000000000)
}
pub fn psi_pascals() -> Rational {
    ratio(8896443230521, 1290320000)
}
pub fn atmosphere_pascals() -> Rational {
    Rational::from_integer(101325)
}
pub fn btu_it_joules() -> Rational {
    ratio(52752792631, 50000000)
}
pub fn dth_it_gigajoules() -> Rational {
    ratio(52752792631, 50000000000)
}
pub const fn therm_btus() -> Rational {
    Rational::from_integer(100_000)
}
pub const fn dth_btus() -> Rational {
    Rational::from_integer(1_000_000)
}
pub fn rankine_kelvin() -> Rational {
    ratio(5, 9)
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Constant {
    pub id: &'static str,
    pub value: Rational,
    pub source: &'static str,
}
pub fn all() -> Vec<Constant> {
    [
        (
            "CONST-FOOT-M",
            foot_metres(),
            "International yard and pound agreement; plan §38.2",
        ),
        (
            "CONST-US-SURVEY-FOOT-M",
            survey_foot_metres(),
            "85 FR 62698; legacy only, deprecated 2023-01-01",
        ),
        (
            "CONST-INCH-M",
            inch_metres(),
            "International inch definition; plan §38.2",
        ),
        (
            "CONST-MILE-M",
            mile_metres(),
            "5280 international feet; plan §38.2",
        ),
        (
            "CONST-GALLON-M3",
            gallon_cubic_metres(),
            "US gallon = 231 cubic international inches; plan §38.2",
        ),
        (
            "CONST-BARREL-M3",
            barrel_cubic_metres(),
            "Barrel = 42 US gallons; plan §38.2",
        ),
        (
            "CONST-MCF-M3",
            mcf_cubic_metres(),
            "Mcf = 1000 cubic international feet; no change of gas base",
        ),
        (
            "CONST-POUND-KG",
            pound_kilograms(),
            "International pound definition; plan §38.2",
        ),
        (
            "CONST-GRAVITY",
            standard_gravity(),
            "Standard gravity definition; plan §38.2",
        ),
        (
            "CONST-PSI-PA",
            psi_pascals(),
            "International pound × standard gravity / square inch; plan §38.2",
        ),
        (
            "CONST-ATM-PA",
            atmosphere_pascals(),
            "Standard atmosphere definition; plan §38.2",
        ),
        (
            "CONST-BTU-IT-J",
            btu_it_joules(),
            "IT Btu exact definition; NIST SP 811 Appendix B.9 rounded table, plan §38.2",
        ),
        (
            "CONST-THERM-BTU",
            therm_btus(),
            "Therm = 100,000 Btu; NIST SP 811 Appendix B.9, plan §38.2",
        ),
        (
            "CONST-DTH-BTU",
            dth_btus(),
            "Dth = 10 therms = 1 MMBtu; plan §38.2",
        ),
        (
            "CONST-DTH-IT-GJ",
            dth_it_gigajoules(),
            "One million IT Btu expressed in GJ; plan §38.2 and KA-SUB-03",
        ),
        (
            "CONST-RANKINE-K",
            rankine_kelvin(),
            "Rankine/Kelvin scale ratio; plan §38.2",
        ),
        (
            "CONST-HOUR-S",
            hour_seconds(),
            "Physical hour = 3600 seconds; NIST SP 811 Appendix B.9, Time",
        ),
        (
            "CONST-HP-MECHANICAL-W",
            mechanical_horsepower_watts(),
            "550 international ft·lbf/s; NIST SP 811 Appendix B.9, Power; exact foot, pound and standard gravity from plan §38.2",
        ),
    ]
    .into_iter()
    .map(|(id, value, source)| Constant { id, value, source })
    .collect()
}
