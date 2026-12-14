//! BD-094 per-target Ratebase defaults for the 2026 T-1 comparison.
//! The series vintage and actual multiplier come from the frozen inputs.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Index {
    OilNotice,
    PpiFinishedGoods,
    IdentityPhysical,
}

impl Index {
    pub const fn reference(self) -> &'static str {
        match self {
            Self::OilNotice => "oil_index_multiplier",
            Self::PpiFinishedGoods => "ppi_fg_ratio:WPUFD49207:2025/2024",
            Self::IdentityPhysical => "identity:physical_quantity",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Target {
    pub unit: &'static str,
    pub index: Index,
}

pub fn t1_target(kind: &str) -> Option<Target> {
    let (unit, index) = match kind {
        "oil.page700.cos" => ("USD", Index::PpiFinishedGoods),
        "oil.page700.revenue" => ("USD", Index::OilNotice),
        "oil.page700.barrel_miles" => ("bbl-mi", Index::IdentityPhysical),
        "gas.page520.fuel" | "gas.page520.filed_lauf" => ("Dth", Index::IdentityPhysical),
        _ => return None,
    };
    Some(Target { unit, index })
}
