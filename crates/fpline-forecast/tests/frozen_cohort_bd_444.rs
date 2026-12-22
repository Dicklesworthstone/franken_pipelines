//! `scripts/forecast_2027.py` writes calendar-2027 registrations without the
//! daemon. These tests hold it to this crate's own bytes: the expected digest
//! is its `vector` output, and everything else is built here.
use fpline_core::hash::hash;
use fpline_core::{CanonicalF64, WorldId};
use fpline_forecast::resolved_score::{
    ForecastResolutionRule, ResolutionTarget, ResolutionVintage,
};
use fpline_forecast::{
    BlindedCommitment, BlindingNonce, DominatingMeasure, ForecastEstimand, ForecastRegistration,
    Gaussian, GaussianMixture, LedgerForecastError, LossValue, MixtureComponent, PositiveWeight,
    QuantitySpace, RegisteredLaw, RegisteredMixture, TargetScale, TargetValue,
};

const START: i64 = 1_798_761_600;
const COMMITMENT: &str = "fbb72b4696c6261d87ded50a0e4c91cb79c6706892c2466887ad0d87a650472d";
const INPUTS: &str = concat!(
    r#"[{"filing":"synthetic_2023","published":"2024-04-15 00:00:00","received":1000000.0,"value":900.0,"year":2023},"#,
    r#"{"filing":"synthetic_2024","published":"2025-04-15 00:00:00","received":1000000.0,"value":1100.0,"year":2024},"#,
    r#"{"filing":"synthetic_2025","published":"2026-04-15 00:00:00","received":1000000.0,"value":1000.0,"year":2025}]"#,
);
const SOURCE_POLICY: &str = concat!(
    r#"{"axis":"the respondent's named system, never the total axis","#,
    r#""element":"QuantityOfNaturalGasDeliveredByUtilityGasUsedForCompressorStationFuel","#,
    r#""form":"FERC Form 2 or 2-A","line":"28","page":"520","period":"2027-01-01 through 2027-12-31","#,
    r#""search":"ferc.ecollection.original-publication/1","unit":"Dth","vintage":"first published"}"#,
);

fn number(value: f64) -> CanonicalF64 {
    CanonicalF64::new(value).unwrap()
}

fn target(value: f64) -> TargetValue {
    let space = QuantitySpace::new("page520_fuel", "Dth").unwrap();
    TargetValue::new(space, number(value))
}

/// 80% N(1000, 160) and 20% N(1000, 1800).
fn mixture() -> GaussianMixture {
    let part = |sd| {
        let scale = TargetScale::new(target(sd)).unwrap();
        MixtureComponent::Gaussian(Gaussian::new(target(1000.0), scale).unwrap())
    };
    let weight = |w| PositiveWeight::new(number(w)).unwrap();
    GaussianMixture::new(
        vec![part(160.0), part(1800.0)],
        vec![weight(0.8), weight(0.2)],
    )
    .unwrap()
}

fn rule(cutoff: i64) -> ForecastResolutionRule {
    ForecastResolutionRule {
        target: ResolutionTarget {
            world: WorldId::parse("shp.prospective").unwrap(),
            question: "CY2027-P520-FUEL".into(),
            respondent: "C999999".into(),
            source_locator: "ferc-form2:C999999:520:28:2027".into(),
            target_start: START,
            target_end_exclusive: 1_830_297_600,
            vintage: ResolutionVintage::FirstPublished,
        },
        first_disclosure_search: "ferc.ecollection.original-publication/1".into(),
        information_cutoff_unix_secs: cutoff,
        source_policy: hash(SOURCE_POLICY.as_bytes()),
        time_policy: hash(b"policy"),
    }
}

fn registration(rule: &ForecastResolutionRule) -> ForecastRegistration {
    let law = mixture();
    let measure = DominatingMeasure::lebesgue(law.quantity_space().clone());
    let inputs = hash(INPUTS.as_bytes());
    ForecastRegistration::freeze(
        WorldId::parse("shp.prospective").unwrap(),
        "CY2027-P520-FUEL",
        "C999999",
        format!("anc_offline-{}", &inputs.to_hex()[..16]),
        "forecast-desk",
        ForecastEstimand::Observable,
        START,
        rule.registration_binding(),
        RegisteredLaw::GaussianMixture(RegisteredMixture::new(law, measure).unwrap()),
        vec![inputs, hash(b"database")],
        false,
    )
    .unwrap()
}

fn nonce() -> BlindingNonce {
    BlindingNonce::from_bytes(std::array::from_fn(|i| u8::try_from(i).unwrap())).unwrap()
}

#[test]
fn offline_record_opens_as_a_counted_calendar_registration() {
    let rule = rule(START - 86_400);
    let registration = registration(&rule);
    let commitment = BlindedCommitment::commit(&registration, nonce());
    assert_eq!(commitment.commitment_digest.to_hex(), COMMITMENT);
    // The scorer recovers the frozen source and time policies from the record itself.
    assert_eq!(
        ForecastResolutionRule::for_registration(&registration).unwrap(),
        rule
    );
}

#[test]
fn a_changed_cutoff_or_nonce_does_not_open_it() {
    let original = registration(&rule(START - 86_400));
    let commitment = BlindedCommitment::commit(&original, nonce());
    commitment.verify_reveal(&original, nonce()).unwrap();

    let moved = registration(&rule(START - 86_401));
    let mut bytes = *nonce().as_bytes();
    bytes[31] ^= 1;
    let other = BlindingNonce::from_bytes(bytes).unwrap();
    for (record, nonce) in [(&moved, nonce()), (&original, other)] {
        assert_eq!(
            commitment.verify_reveal(record, nonce),
            Err(LedgerForecastError::CommitmentMismatch)
        );
    }
}

#[test]
fn a_cutoff_at_the_target_start_is_not_a_calendar_registration() {
    let registration = registration(&rule(START));
    assert!(matches!(
        ForecastResolutionRule::for_registration(&registration),
        Err(LedgerForecastError::InvalidRegistration(_))
    ));
}

/// The tool picks its law, and the persistence benchmark, by this loss. The
/// expected values are the tool's; a midpoint integral of the squared CDF
/// difference over [-30000, 32000] agrees with each within 1e-5 Dth.
#[test]
fn the_tool_and_the_library_score_the_law_alike() {
    for (outcome, expected) in [
        (1000.0, 60.276_219_633_266_69),
        (1300.0, 205.146_242_432_481_24),
        (-4000.0, 4_671.498_855_217_545_5),
    ] {
        let LossValue::Finite(loss) = mixture().crps(&target(outcome)).unwrap().loss() else {
            panic!("a finite outcome has a finite loss");
        };
        assert!(
            (loss.get() - expected).abs() <= 1e-9 * expected,
            "{outcome}: library {}, tool {expected}",
            loss.get()
        );
    }
}
