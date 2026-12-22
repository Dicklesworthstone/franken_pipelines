//! Fuzz driver for the BD-816 allocation records: `sch_` v1 and v2, `ms_`, `alc_`, `curt_` and the `bil_` credit.
//! Whatever decodes must encode back to the same bytes.

use fpline_formats::allocation::{self, AnyAllocationRecord};

#[forbid(unsafe_code)]
pub fn fuzz_one_input(data: &[u8]) {
    if let Ok(decoded) = allocation::decode_any(data) {
        let reencoded = match decoded {
            AnyAllocationRecord::ScheduledQuantity(d) => {
                if d.wire_version == allocation::SCH_LEGACY_VERSION {
                    d.record
                        .encode_legacy_v1()
                        .expect("decoded legacy v1 sch_ must re-encode")
                } else {
                    d.record.encode_v2().expect("decoded v2 sch_ must re-encode")
                }
            }
            AnyAllocationRecord::MeasurementVintage(m) => {
                m.encode().expect("decoded ms_ must re-encode")
            }
            AnyAllocationRecord::Allocation(a) => a.encode().expect("decoded alc_ must re-encode"),
            AnyAllocationRecord::CurtailmentEvent(c) => {
                c.encode().expect("decoded curt_ must re-encode")
            }
            AnyAllocationRecord::ServiceCreditCitation(s) => {
                s.encode().expect("decoded bil_ credit must re-encode")
            }
        };
        assert_eq!(reencoded.as_slice(), data);
    }
}
