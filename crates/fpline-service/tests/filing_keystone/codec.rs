//! Canonical declaration mutations cannot introduce selected facts or values.
use super::*;

fn mutate(input: &KeystoneInput, change: impl FnOnce(&mut JsonValue)) -> Vec<u8> {
    let mut encoded = json::parse(&encode_keystone_input(input).unwrap()).unwrap();
    let fields = owner_config::map(&mut encoded);
    let payload = fields.get_mut("payload").unwrap();
    change(payload);
    let checksum = hash(&json::encode(payload).unwrap());
    fields.insert("checksum".into(), JsonValue::string(checksum.to_hex()));
    json::encode(&encoded).unwrap()
}

#[test]
fn recomputed_checksum_cannot_hide_added_operands_duplicate_years_or_noncanonical_order() {
    let Setup { input, .. } = setup(vec![csv(None, None, false)]);
    for bad in [
        mutate(&input, |payload| {
            owner_config::map(payload).insert("cer_flows".into(), JsonValue::Array(vec![]));
        }),
        mutate(&input, |payload| {
            owner_config::map(owner_config::path(payload, &["years", "5", "filing"]))
                .insert("selected".into(), JsonValue::Null);
        }),
        mutate(&input, |payload| {
            let JsonValue::Array(years) = owner_config::path(payload, &["years"]) else { panic!("years array") };
            years[5] = years[0].clone();
        }),
        mutate(&input, |payload| {
            let JsonValue::Array(years) = owner_config::path(payload, &["years"]) else { panic!("years array") };
            years.pop();
        }),
        mutate(&input, |payload| {
            let JsonValue::Array(years) = owner_config::path(payload, &["years"]) else { panic!("years array") };
            years.reverse();
        }),
        mutate(&input, |payload| {
            *owner_config::path(payload, &["filed_basis", "unit"]) = JsonValue::string("m3");
        }),
        mutate(&input, |payload| {
            *owner_config::path(payload, &["captures", "0", "revision"]) = JsonValue::unsigned(0);
        }),
    ] {
        assert!(decode_keystone_input(&bad).is_err());
    }
}

#[test]
fn installed_declaration_never_accepts_an_already_selected_filing_operand() {
    let Setup { rig, mut input, anchor, .. } = setup(vec![csv(None, None, false)]);
    let result = visible(rig.compute(&input, &anchor).unwrap());
    input.spec.years.get_mut(&2025).unwrap().filing.as_mut().unwrap().selected =
        Some(result.years[&2025].result.as_ref().unwrap().filing.clone());
    assert!(input.fingerprint().is_err());
    assert!(encode_keystone_input(&input).is_err());
    assert!(rig.compute(&input, &anchor).is_err());
}
