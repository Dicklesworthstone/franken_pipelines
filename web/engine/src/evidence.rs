//! `fpline-claim`: what a number built from several others may be used for.
use crate::{Answer, Args, Stop, json};
use fpline_claim::{
    BlockingAxis, CalibrationId, Ceiling, ClaimState, Evidence, EvidenceAssessment, FilingFactId, Knowledge,
    NotObservableReason, Observation, Purpose, QueryCut, RenderMetadata, Rendered, ScopeId, SettlementEvidence,
    SourceEvidence, StateFacts, ViewDecision, render,
};
use fpline_core::{RuntimeId, hash::hash};
use fpline_time::{AvailabilityTime, Instant, TimeInterval};

fn ceiling(c: Ceiling) -> String {
    json::text(&format!("{c:?}"))
}

fn bad<E>(what: &'static str) -> impl FnOnce(E) -> Stop {
    move |_| Stop::bad(what)
}

/// Arguments: purpose (physical or prediction), then one input per line as `source,condition`, where source
/// is measured, reported, calibrated, uncalibrated, assumed or assertion, and condition is current, stale,
/// withheld or notyet.
pub fn evidence(mut args: Args<'_>) -> Answer {
    let purpose = match args.text()? { "prediction" => Purpose::Prediction, "filed" => Purpose::AsFiled, _ => Purpose::Physical };
    let scope = ScopeId::parse("site-example").map_err(bad("scope"))?;
    let digest = hash(b"site:synthetic-evidence");
    let at = Instant::from_unix_seconds;
    let cut = QueryCut::new(RuntimeId::parse("anc_site").map_err(bad("anchor"))?, 10, at(1_000)).map_err(bad("cut"))?;
    let mut states = Vec::new();
    let mut rows = Vec::new();
    for line in args.rest() {
        let (kind, condition) = line.split_once(',').ok_or_else(|| Stop::bad("input row needs two fields"))?;
        let source = match kind {
            "measured" => SourceEvidence::Measured { verification: digest, domain: scope.clone() },
            "reported" => SourceEvidence::Reported {
                filing: FilingFactId::parse("ff_site").map_err(bad("fact"))?, source: digest, reporting_basis: scope.clone(),
            },
            "calibrated" => SourceEvidence::ModelledCalibrated {
                calibration: CalibrationId::parse("calib_site").map_err(bad("calibration"))?, record: digest, domain: scope.clone(),
            },
            "uncalibrated" => SourceEvidence::ModelledUncalibrated,
            "assumed" => SourceEvidence::Assumed,
            "assertion" => SourceEvidence::Assertion,
            _ => return Err(Stop::bad("unknown evidence source")),
        };
        let evidence = Evidence::source(source, purpose, scope.clone());
        let facts = StateFacts {
            observation: if condition == "withheld" { Observation::NotObservable(NotObservableReason::NotCollected) } else { Observation::Observed },
            assessment: EvidenceAssessment::Admitted,
            validity: TimeInterval::new(at(0), at(if condition == "stale" { 500 } else { 10_000 })).map_err(bad("validity"))?,
            review_by: None, admitted_sequence: 1,
            availability: AvailabilityTime::at(at(if condition == "notyet" { 5_000 } else { 0 })),
            supersession: None, comparisons: Vec::new(), settlement: SettlementEvidence::NotApplicable,
        };
        let state = ClaimState::evaluate(&evidence, &facts, &cut, ViewDecision::Visible);
        rows.push(json::object([("ceiling", ceiling(state.ceiling())), ("knowledge", json::text(&format!("{:?}", state.knowledge())))]));
        states.push(state);
    }
    let all: Vec<_> = states.iter().collect();
    let whole = ClaimState::compose(&all).map_err(|e| Stop::refused(None, e))?;
    let meta = RenderMetadata::new("synthetic", "not stated").map_err(bad("metadata"))?;
    let (shown, blocking, code) = match render(Some(()), Some(&whole), meta) {
        Rendered::Value { .. } => ("value", "null".into(), None),
        Rendered::State { blocking } => {
            let name = match &blocking {
                BlockingAxis::Observability(_) => "NotObservable",
                BlockingAxis::Freshness(_) => "Stale",
                BlockingAxis::Knowledge(Knowledge::Unknown) => "Unknown",
                BlockingAxis::Knowledge(_) => "Indeterminate",
                BlockingAxis::Conflict(_) => "Conflicted",
                _ => "Withheld",
            };
            ("state", json::text(name), blocking.refusal_code())
        }
        Rendered::NotFound => ("absent", "null".into(), None),
    };
    Ok(json::object([
        ("inputs", json::array(rows)),
        ("ceiling", ceiling(whole.ceiling())),
        ("knowledge", json::text(&format!("{:?}", whole.knowledge()))),
        ("shown", json::text(shown)),
        ("blocking", blocking),
        ("code", code.map_or_else(|| "null".into(), |c| c.number().to_string())),
    ]))
}
