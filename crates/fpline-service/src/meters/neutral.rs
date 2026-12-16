//! A bundle pins neutral S0 frames and a source root. An optional synthetic
//! PDA independently verifies the split and pins authorized correction roots.
use super::*;
use fpline_formats::allocation::{self as wire, AllocationState, MeasurementVintage};
use fpline_formats::hex::{decode, encode};
mod pda;

pub(super) struct Link {
    root: Digest,
    ms: MeasurementVintage,
    evidence: J,
    scenario: Option<pda::Scenario>,
}

impl Link {
    pub fn replay(
        &self,
        earlier: &[MeasVintageDelta],
        latest: &MeasVintageDelta,
        window: fpline_prover::allocation::Window,
    ) -> Result<J, ReadError> {
        let Some(scenario) = &self.scenario else {
            return self.citation(latest);
        };
        let first = earlier.first().unwrap_or(latest);
        let initial = self.citation(first)?;
        scenario.replay(initial, earlier.iter().chain([latest]).skip(1), window)
    }

    pub fn citation(&self, ticket: &MeasVintageDelta) -> Result<J, ReadError> {
        // The S0 ms_ codec numbers the original observation 1, CELL-MEAS
        // numbers it 0. Never align by quantity or by "latest" alone.
        if self.ms.gas_day.to_iso() != ticket.gas_day {
            return Err(GasDay);
        }
        if Some(self.ms.point.as_str()) != ticket.point_id.strip_prefix("pt_syn_") {
            return Err(Support);
        }
        if self.root != ticket.source_cas_digest
            || Some(self.ms.vintage) != ticket.vintage.checked_add(1)
        {
            return Err(Superseded);
        }
        if self.ms.measured_qty != ticket.quantity {
            return Err(Allocation);
        }
        Ok(self.evidence.clone())
    }
}

fn bytes(v: &J) -> Result<Vec<u8>, ReadError> {
    decode(v.as_str().ok_or(Allocation)?).map_err(|_| Allocation)
}

fn rows(v: &J) -> Result<&[J], ReadError> {
    let J::Array(a) = v else {
        return Err(Allocation);
    };
    (!a.is_empty()).then_some(a.as_slice()).ok_or(Allocation)
}

pub(super) type Links = BTreeMap<(usize, usize), Link>;

pub(super) fn read(
    input: &J,
    system: &str,
    days: &[String],
    points: &[String; 4],
    basis: &str,
) -> Result<Links, ReadError> {
    let mut links = Links::new();
    let mut ids = BTreeSet::new();
    for bundle in rows(input)? {
        let mut keys = vec![
            "source_root",
            "measurement",
            "allocations",
            "schedules",
            "curtailments",
        ];
        if bundle.get("pda").is_some() {
            keys.push("pda");
        }
        let fields = plan::fields(bundle, &keys).ok_or(Allocation)?;
        let root = Digest::parse_hex(fields["source_root"].as_str().ok_or(Allocation)?)
            .map_err(|_| Allocation)?;
        let ms = wire::decode_measurement_vintage(&bytes(&fields["measurement"])?)
            .map_err(|_| Allocation)?;
        let day = days
            .binary_search(&ms.gas_day.to_iso())
            .map_err(|_| GasDay)?;
        let axis = points[..2]
            .iter()
            .position(|p| p.strip_prefix("pt_syn_") == Some(ms.point.as_str()))
            .ok_or(Support)?;
        let q = &ms.measured_qty;
        if !ids.insert(ms.id.as_str().to_owned())
            || q.kind != "Dth"
            || q.basis != basis
            || q.mantissa < 0
            || q.currency.is_some()
        {
            return Err(Basis);
        }
        let J::Array(events) = &fields["curtailments"] else {
            return Err(Allocation);
        };
        let mut citations = BTreeMap::new();
        let mut cited = BTreeSet::new();
        for frame in events {
            let event = wire::decode_curtailment_event(&bytes(frame)?).map_err(|_| Allocation)?;
            if event.gas_day != ms.gas_day {
                return Err(GasDay);
            }
            if event.supersedes.is_some() {
                return Err(Superseded);
            }
            if event.system_id != system.strip_prefix("sys_").ok_or(Support)?
                || !event.affected_scope.iter().any(|s| s == ms.point.as_str())
                || event.source_access_scope != "scope:public-tariff-curtailment"
            {
                return Err(Support);
            }
            let citation = event.citation().map_err(|_| Allocation)?;
            if citations.insert(citation, event.cycle).is_some() {
                return Err(Allocation);
            }
        }
        let mut schedules = BTreeMap::new();
        let mut posted = BTreeMap::new();
        for frame in rows(&fields["schedules"])? {
            let decoded =
                wire::decode_scheduled_quantity(&bytes(frame)?).map_err(|_| Allocation)?;
            let sch = decoded.record;
            if sch.point != ms.point {
                return Err(Support);
            }
            if sch.gas_day != ms.gas_day {
                return Err(GasDay);
            }
            if decoded.wire_version != wire::SCH_CURRENT_VERSION
                || sch.posted_receipt.is_none()
                || sch.qty.basis != basis
                || sch.qty.kind != "Dth_per_d"
                || !ids.insert(sch.id.as_str().to_owned())
            {
                return Err(Allocation);
            }
            if let Some(c) = &sch.curtailment_ref {
                if citations.get(c) != Some(&sch.cycle)
                    || sch.receipt_scope != c.source_access_scope
                {
                    return Err(Support);
                }
                cited.insert(c.clone());
            }
            schedules.insert(
                sch.id.as_str().to_owned(),
                J::string(decoded.original_bytes_digest.to_hex()),
            );
            posted.insert(sch.id.as_str().to_owned(), sch);
        }
        if cited.len() != citations.len() {
            return Err(Allocation);
        }
        let mut allocations = BTreeMap::new();
        let mut binding = Vec::new();
        let mut parties = BTreeSet::new();
        let mut sum = 0_i128;
        for frame in rows(&fields["allocations"])? {
            let raw = bytes(frame)?;
            let a = wire::decode_allocation(&raw).map_err(|_| Allocation)?;
            if a.point != ms.point {
                return Err(Support);
            }
            if a.gas_day != ms.gas_day {
                return Err(GasDay);
            }
            if a.ms != ms.id {
                return Err(Superseded);
            }
            if a.state != AllocationState::Binding
                || a.supersedes.is_some()
                || a.qty.kind != q.kind
                || a.qty.basis != q.basis
                || a.qty.scale != q.scale
                || a.qty.currency.is_some()
                || !ids.insert(a.id.as_str().to_owned())
                || a.curtailment_ref
                    .as_ref()
                    .is_some_and(|c| !cited.contains(c))
            {
                return Err(Allocation);
            }
            let key = match &a.party {
                wire::AllocationParty::ShipperContract {
                    shipper_id,
                    contract_id,
                } => {
                    if a.qty.mantissa < 0 {
                        return Err(Allocation);
                    }
                    (Some(shipper_id.clone()), contract_id.as_str().to_owned())
                }
                wire::AllocationParty::ObaOperatorAccount {
                    operator_account_id,
                } => (None, operator_account_id.clone()),
            };
            if !parties.insert(key) {
                return Err(Allocation);
            }
            sum = sum.checked_add(a.qty.mantissa).ok_or(Arithmetic)?;
            allocations.insert(a.id.as_str().to_owned(), J::string(hash(&raw).to_hex()));
            binding.push(a);
        }
        if sum != q.mantissa {
            return Err(Allocation);
        }
        let mut events = Map::new();
        for c in cited {
            if events
                .insert(
                    c.curtailment_id.as_str().to_owned(),
                    J::string(encode(&c.originating_receipt.digest)),
                )
                .is_some()
            {
                return Err(Allocation);
            }
        }
        let scenario = fields
            .get("pda")
            .map(|input| pda::prepare(input, &ms, posted, &binding))
            .transpose()?;
        let evidence = J::Object(Map::from([
            ("measurement".into(), J::string(ms.id.as_str())),
            (
                "measurement_digest".into(),
                J::string(ms.canonical_digest().map_err(|_| Allocation)?.to_hex()),
            ),
            ("allocations".into(), J::Object(allocations)),
            ("schedules".into(), J::Object(schedules)),
            ("curtailment_receipts".into(), J::Object(events)),
        ]));
        if links
            .insert(
                (day, axis),
                Link {
                    root,
                    ms,
                    evidence,
                    scenario,
                },
            )
            .is_some()
        {
            return Err(Allocation);
        }
    }
    Ok(links)
}

#[cfg(test)]
mod tests {
    use super::*;
    use fpline_core::{MeasurementVintageId, PointId};
    const MS: &[u8] =
        include_bytes!("../../../../fixtures/formats/allocation/v1/ms_pt100_100dth.bin");
    const A: &[u8] =
        include_bytes!("../../../../fixtures/formats/allocation/v1/alc_shipper_a_60dth.bin");
    const B: &[u8] =
        include_bytes!("../../../../fixtures/formats/allocation/v1/alc_shipper_b_40dth.bin");
    const SCH: &[u8] =
        include_bytes!("../../../../fixtures/formats/allocation/v2/sch_bumped_epsq_curt_1.bin");
    const OTHER: &[u8] =
        include_bytes!("../../../../fixtures/formats/allocation/v2/sch_curt_2.bin");
    const EVENT: &[u8] =
        include_bytes!("../../../../fixtures/formats/allocation/v1/curt_event_001.bin");
    const REPLACEMENT: &[u8] =
        include_bytes!("../../../../fixtures/formats/allocation/v1/curt_event_001_superseding.bin");

    fn bundle(first: &[u8], second: &[u8], event: &[u8]) -> Result<Links, ReadError> {
        let frames = |xs: &[&[u8]]| J::Array(xs.iter().map(|x| J::string(encode(x))).collect());
        let item = J::Object(Map::from([
            ("source_root".into(), J::string(hash(b"test root").to_hex())),
            ("measurement".into(), J::string(encode(MS))),
            ("allocations".into(), frames(&[first, second])),
            ("schedules".into(), frames(&[SCH, OTHER])),
            ("curtailments".into(), frames(&[event])),
        ]));
        read(
            &J::Array(vec![item]),
            "sys_SYS-GAS-1",
            &["2025-02-01".into()],
            &["pt_syn_PT-100", "pt_syn_d", "pt_syn_f", "pt_syn_i"].map(str::to_owned),
            "BTU-IT",
        )
    }

    #[test]
    fn neutral_receipt_and_allocation_require_the_same_vintage_and_exact_closure() {
        let links = bundle(A, B, EVENT).unwrap();
        let link = &links[&(0, 0)];
        let mut ticket = MeasVintageDelta {
            claim_id: "clm_first".into(),
            point_id: "pt_syn_PT-100".into(),
            gas_day: "2025-02-01".into(),
            vintage: 0,
            supersedes_vintage: None,
            quantity: link.ms.measured_qty.clone(),
            heating_value: None,
            source_cas_digest: link.root,
            correction_reason: None,
        };
        let v = link.citation(&ticket).unwrap();
        assert_eq!(
            v.get("curtailment_receipts")
                .unwrap()
                .get("curt_20250201_001")
                .unwrap()
                .as_str(),
            Some("0470839cefc422fd3c1d6181ae4020d14c2b617b802eab6232a398f011b2f857")
        );
        assert_eq!(
            bundle(B, A, EVENT).unwrap()[&(0, 0)].citation(&ticket),
            Ok(v)
        );
        ticket.vintage = 1;
        ticket.supersedes_vintage = Some(0);
        assert_eq!(link.citation(&ticket), Err(Superseded));
        ticket.vintage = 0;
        ticket.supersedes_vintage = None;
        ticket.source_cas_digest = hash(b"different");
        assert_eq!(link.citation(&ticket), Err(Superseded));
        assert_eq!(bundle(A, A, EVENT).err(), Some(Allocation));
        assert_eq!(bundle(A, B, REPLACEMENT).err(), Some(Superseded));
        for change in 0..5 {
            let mut a = wire::decode_allocation(A).unwrap();
            match change {
                0 => a.ms = MeasurementVintageId::parse("ms_other").unwrap(),
                1 => a.point = PointId::parse("PT-101").unwrap(),
                2 => a.gas_day = wire::GasDayKey::new(2025, 2, 2).unwrap(),
                3 => a.qty.mantissa -= 1,
                _ => a.state = AllocationState::Provisional,
            }
            let reason = [Superseded, Support, GasDay, Allocation, Allocation][change];
            assert_eq!(
                bundle(&a.encode().unwrap(), B, EVENT).err(),
                Some(reason),
                "{change}"
            );
        }
    }
}
