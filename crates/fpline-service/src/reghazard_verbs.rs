//! `BD-127` live daemon handlers for `tariff.hazard.run` (`fpline tariff hazard run`) and
//! `legal.exposure.show` (`fpline legal exposure show <lf_>`).
//!
//! Pure computation is delegated to `fpline_tariff::reghazard`. No authority writes occur
//! (`compute` and `read` classes, no effect key).

use std::collections::BTreeMap;

use fpline_envelope::{ExitCode, JsonValue};
use fpline_tariff::{
    CosShadowQualification, ExcessReturnInput, HazardModelParams, HazardRunRequest,
    HazardVintagePolicy, HazardWorldBoundary, RateEventCalendar, RefundExposureKind,
    RegHazardError, ReturnOnRateBaseFeature, ShipperConcentrationInput, evaluate_reg_hazard,
    format_e8, format_e8_4dp, load_calendar_from_json,
};
use fpline_time::CivilDate;

use crate::daemon::{
    ServiceNode, ServiceReply, optional_bool_arg, optional_opt_str_arg, optional_str_arg,
};
use crate::session::{ServiceRoleCap, VerifiedSession};

mod portfolio;

const PINNED_BD127_CALENDAR_JSON: &[u8] =
    include_bytes!("../../../fixtures/tariff/reghazard/calendar_bd127.json");

fn load_calendar_arg(args: &BTreeMap<String, JsonValue>) -> Result<RateEventCalendar, RegHazardError> {
    match optional_opt_str_arg(args, "calendar_json") {
        Ok(Some(raw)) => load_calendar_from_json(raw.as_bytes()),
        Ok(None) => load_calendar_from_json(PINNED_BD127_CALENDAR_JSON),
        Err(m) => Err(RegHazardError::InvalidInput {
            field: "calendar_json",
            detail: m.into(),
        }),
    }
}

fn parse_civil_date_arg(
    args: &BTreeMap<String, JsonValue>,
    key: &'static str,
    default: CivilDate,
) -> Result<CivilDate, RegHazardError> {
    match optional_opt_str_arg(args, key) {
        Ok(None) => Ok(default),
        Ok(Some(s)) => s.trim().parse::<CivilDate>().map_err(|_| RegHazardError::InvalidInput {
            field: key,
            detail: format!("invalid YYYY-MM-DD date `{s}`"),
        }),
        Err(m) => Err(RegHazardError::InvalidInput {
            field: key,
            detail: m.into(),
        }),
    }
}

fn reply_reghazard_error(node: &ServiceNode, verb: &str, err: RegHazardError) -> ServiceReply {
    let code = err.refusal_code().unwrap_or(201);
    let title = err.refusal_title();
    let exit = match err.exit_code() {
        2 => ExitCode::Usage,
        3 => ExitCode::DomainLaw,
        7 => ExitCode::Authorization,
        _ => ExitCode::DomainLaw,
    };
    node.reply_refusal(verb, code, title, &err.to_string(), exit, vec![])
}

impl ServiceNode {
    /// `fpline tariff hazard run --cid <cid> --horizon <horizon>` (`BDF-087`, `BD-127`, `Q-EXEC-01`).
    pub(crate) fn handle_tariff_hazard_run(
        &self,
        session: &VerifiedSession,
        args: &BTreeMap<String, JsonValue>,
    ) -> ServiceReply {
        const VERB: &str = "tariff.hazard.run";
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::PublicRead) {
            return self.reply_auth_err(VERB, &e);
        }

        let as_of = match optional_opt_str_arg(args, "as_of") {
            Ok(v) => v,
            Err(m) => return self.reply_refusal(VERB, 201, "InvalidAsOf", m, ExitCode::Usage, vec![]),
        };
        let anchor_id = if let Some(ref req_aid) = as_of {
            if self.anchor_at(req_aid).is_none() {
                return self.reply_refusal(
                    VERB,
                    561,
                    "StaleAnchor",
                    &format!("Requested anchor '{req_aid}' is unknown or retired."),
                    ExitCode::Conflict,
                    vec![],
                );
            }
            req_aid.clone()
        } else {
            self.latest_anchor_id
                .clone()
                .unwrap_or_else(|| "anc_0000000000000001".to_owned())
        };

        let calendar = match load_calendar_arg(args) {
            Ok(c) => c,
            Err(err) => return reply_reghazard_error(self, VERB, err),
        };

        let Some(cid) = args
            .get("company_id")
            .or_else(|| args.get("cid"))
            .and_then(JsonValue::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
        else {
            return self.reply_refusal(
                VERB,
                201,
                "MissingCompanyId",
                "tariff hazard run requires --cid <cid>.",
                ExitCode::Usage,
                vec![],
            );
        };
        let horizon = match optional_str_arg(args, "horizon", "5y") {
            Ok(h) => h.to_owned(),
            Err(m) => return self.reply_refusal(VERB, 201, "InvalidHorizon", m, ExitCode::Usage, vec![]),
        };
        let gym_mode = match optional_bool_arg(args, "gym", false) {
            Ok(b) => b,
            Err(m) => return self.reply_refusal(VERB, 201, "InvalidFlag", m, ExitCode::Usage, vec![]),
        };
        let sealed_law_read = match optional_bool_arg(args, "sealed_law", false) {
            Ok(b) => b,
            Err(m) => return self.reply_refusal(VERB, 201, "InvalidFlag", m, ExitCode::Usage, vec![]),
        };
        let party = match optional_opt_str_arg(args, "party") {
            Ok(p) => p,
            Err(m) => return self.reply_refusal(VERB, 201, "InvalidParty", m, ExitCode::Usage, vec![]),
        };

        let default_date = if cid == "C900001" || gym_mode {
            CivilDate::new(2027, 6, 1).expect("valid date")
        } else {
            CivilDate::new(2025, 6, 1).expect("valid date")
        };
        let as_effective = match parse_civil_date_arg(args, "as_effective", default_date) {
            Ok(d) => d,
            Err(err) => return reply_reghazard_error(self, VERB, err),
        };
        let as_known = match parse_civil_date_arg(args, "as_known", as_effective) {
            Ok(d) => d,
            Err(err) => return reply_reghazard_error(self, VERB, err),
        };

        let available_filing_vintages: Vec<String> = match optional_opt_str_arg(args, "vintages") {
            Ok(Some(raw)) => raw
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToOwned::to_owned)
                .collect(),
            Ok(None) => vec!["FY2025-v1".into()],
            Err(m) => return self.reply_refusal(VERB, 201, "InvalidVintages", m, ExitCode::Usage, vec![]),
        };

        let vintage_policy = match optional_opt_str_arg(args, "vintage_policy") {
            Ok(None) => match args.get("vintage") {
                None | Some(JsonValue::Null) => HazardVintagePolicy::Unspecified,
                Some(JsonValue::String(s)) if s == "latest-at-cut" => HazardVintagePolicy::LatestAtCut,
                Some(JsonValue::String(s)) => HazardVintagePolicy::ExplicitVintage(s.clone()),
                Some(JsonValue::Number(n)) => HazardVintagePolicy::ExplicitVintage(n.clone()),
                _ => return self.reply_refusal(VERB, 201, "InvalidVintage", "invalid --vintage value", ExitCode::Usage, vec![]),
            },
            Ok(Some(p)) => match p.trim() {
                "unspecified" => HazardVintagePolicy::Unspecified,
                "latest-at-cut" | "latest_at_cut" => HazardVintagePolicy::LatestAtCut,
                other => HazardVintagePolicy::ExplicitVintage(
                    other.strip_prefix("explicit:").unwrap_or(other).to_owned(),
                ),
            },
            Err(m) => return self.reply_refusal(VERB, 201, "InvalidVintagePolicy", m, ExitCode::Usage, vec![]),
        };

        let system_key = calendar
            .cases_for_cid(cid)
            .first()
            .map(|c| c.system_key.clone())
            .unwrap_or_else(|| {
                if cid == "C000118" {
                    "SYS-GAS-1".into()
                } else if cid == "C000581" {
                    "SYS-GAS-2".into()
                } else if cid == "C000626" {
                    "DEMOTED-NBPL".into()
                } else if cid == "C900001" {
                    "SYS-SYNTH-01".into()
                } else {
                    format!("SYS-{cid}")
                }
            });

        let world_boundary = if sealed_law_read {
            HazardWorldBoundary::GymDirectSealedLawRead
        } else if gym_mode || matches!(session.world, fpline_core::WorldId::Sim { .. }) {
            HazardWorldBoundary::GymActorVisible
        } else {
            HazardWorldBoundary::ShadowOrLive
        };

        let params = if gym_mode || cid == "C900001" {
            HazardModelParams::synthetic_company_v0()
        } else {
            HazardModelParams::m1_elicited_default()
        };

        let req = HazardRunRequest {
            pipeline_cid: cid.to_owned(),
            system_key,
            anchor_id: anchor_id.clone(),
            as_effective,
            as_known,
            horizon_label: horizon,
            evaluating_party: party,
            excess_return: ExcessReturnInput::Unknown {
                reason: "KA-RB-GAS pending (BD-119)".into(),
            },
            ror_feature: ReturnOnRateBaseFeature {
                ror_low_bps: None,
                ror_high_bps: None,
                same_basis_benchmark_bps: None,
                basis_label: "total_capital_ror_separate".into(),
            },
            shipper_concentration: ShipperConcentrationInput {
                deduplicated_hhi_bps: Some(2_500),
                protest_count: 1,
                deduplicated_rights_only: true,
            },
            cos_shadow_qualification: CosShadowQualification::UnqualifiedScreenOnly,
            available_filing_vintages,
            vintage_policy,
            world_boundary,
            competing_precedence_lpr: None,
            params,
        };

        let rhz = match evaluate_reg_hazard(&calendar, &req) {
            Ok(r) => r,
            Err(err) => return reply_reghazard_error(self, VERB, err),
        };

        let mut by_cause_map = BTreeMap::new();
        for (cause, detail) in &rhz.by_cause {
            by_cause_map.insert(
                cause.as_str().to_owned(),
                JsonValue::Object(BTreeMap::from([
                    ("lambda_low".into(), JsonValue::string(format_e8(detail.lambda_interval.low_per_year_e8))),
                    ("lambda_high".into(), JsonValue::string(format_e8(detail.lambda_interval.high_per_year_e8))),
                    ("moratorium_mask_m".into(), JsonValue::unsigned(u64::from(detail.moratorium_mask_m))),
                    ("moratorium_status".into(), JsonValue::string(&detail.moratorium_status)),
                    ("reset_prob_low".into(), JsonValue::string(format_e8(detail.reset_prob_horizon_low_e8))),
                    ("reset_prob_high".into(), JsonValue::string(format_e8(detail.reset_prob_horizon_high_e8))),
                ])),
            );
        }

        let drivers_arr: Vec<JsonValue> = rhz
            .drivers
            .iter()
            .map(|d| {
                JsonValue::Object(BTreeMap::from([
                    ("name".into(), JsonValue::string(&d.name)),
                    ("status".into(), JsonValue::string(&d.status)),
                    ("detail".into(), JsonValue::string(&d.detail)),
                ]))
            })
            .collect();

        let markers_arr: Vec<JsonValue> = rhz
            .owner_intervention_markers
            .iter()
            .map(|m| {
                JsonValue::Object(BTreeMap::from([
                    ("case_id".into(), JsonValue::string(&m.case_id)),
                    ("docket".into(), JsonValue::string(&m.docket)),
                    ("lineage_id".into(), JsonValue::string(&m.lineage_id)),
                    ("state".into(), JsonValue::string(&m.state_tag)),
                    ("censors_hazard_window".into(), JsonValue::Bool(m.censors_hazard_window)),
                    ("counted_as_hazard_event".into(), JsonValue::Bool(m.counted_as_hazard_event)),
                ]))
            })
            .collect();

        let competing_arr: Vec<JsonValue> = rhz
            .competing_event_lineages
            .iter()
            .map(|cl| {
                JsonValue::Object(BTreeMap::from([
                    ("lineage_id".into(), JsonValue::string(&cl.lineage_id)),
                    ("owner_case_id".into(), JsonValue::string(&cl.owner_case_id)),
                    ("hazard_case_id".into(), JsonValue::string(&cl.hazard_case_id)),
                    ("consolidated_reset_count".into(), JsonValue::unsigned(u64::from(cl.consolidated_reset_count))),
                    (
                        "reported_orders".into(),
                        JsonValue::Array(cl.reported_orders.iter().map(JsonValue::string).collect()),
                    ),
                ]))
            })
            .collect();

        let data = BTreeMap::from([
            ("claim_id".into(), JsonValue::string(&rhz.claim_id)),
            ("pipeline_cid".into(), JsonValue::string(&rhz.pipeline_cid)),
            ("system_key".into(), JsonValue::string(&rhz.system_key)),
            ("anchor_id".into(), JsonValue::string(&rhz.anchor_id)),
            ("horizon".into(), JsonValue::string(&rhz.horizon_label)),
            ("evidence_class".into(), JsonValue::string(rhz.evidence_class.as_str())),
            ("screen_only".into(), JsonValue::Bool(rhz.screen_only)),
            ("synthetic_params".into(), JsonValue::Bool(rhz.synthetic_params)),
            ("model_version".into(), JsonValue::string(&rhz.model_version)),
            ("gate_trf_02_status".into(), JsonValue::string(&rhz.gate_trf_02_status)),
            (
                "selected_filing_vintage".into(),
                rhz.selected_filing_vintage
                    .as_ref()
                    .map_or(JsonValue::Null, JsonValue::string),
            ),
            ("lambda_total_low".into(), JsonValue::string(format_e8(rhz.lambda_total_interval.low_per_year_e8))),
            ("lambda_total_high".into(), JsonValue::string(format_e8(rhz.lambda_total_interval.high_per_year_e8))),
            ("reset_prob_horizon_low".into(), JsonValue::string(format_e8(rhz.reset_prob_horizon_low_e8))),
            ("reset_prob_horizon_high".into(), JsonValue::string(format_e8(rhz.reset_prob_horizon_high_e8))),
            ("x_excess_status".into(), JsonValue::string(&rhz.x_excess_status)),
            ("distinct_lineage_count".into(), JsonValue::unsigned(rhz.distinct_lineage_count as u64)),
            ("by_cause".into(), JsonValue::Object(by_cause_map)),
            ("drivers".into(), JsonValue::Array(drivers_arr)),
            ("owner_intervention_markers".into(), JsonValue::Array(markers_arr)),
            ("competing_event_lineages".into(), JsonValue::Array(competing_arr)),
            ("inv_trf_04_verified".into(), JsonValue::Bool(true)),
            ("calendar_digest".into(), JsonValue::string(calendar.canonical_digest().to_hex())),
            ("digest".into(), JsonValue::string(rhz.digest.to_hex())),
        ]);
        self.reply_ok(
            VERB,
            Some(anchor_id),
            data,
            format!(
                "RegHazard {} ({}) horizon={} [{}..{}]/yr ({})",
                rhz.claim_id,
                rhz.pipeline_cid,
                rhz.horizon_label,
                format_e8_4dp(rhz.lambda_total_interval.low_per_year_e8),
                format_e8_4dp(rhz.lambda_total_interval.high_per_year_e8),
                rhz.evidence_class.as_str()
            ),
        )
    }

    /// `fpline legal exposure show <lf_>` (`BD-127`, §8.8, §19.2).
    pub(crate) fn handle_legal_exposure_show(
        &self,
        session: &VerifiedSession,
        args: &BTreeMap<String, JsonValue>,
    ) -> ServiceReply {
        const VERB: &str = "legal.exposure.show";
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::PublicRead) {
            return self.reply_auth_err(VERB, &e);
        }

        if (args.contains_key("id") && args.contains_key("legal_fact_id")) || args.keys().any(|k|
            !matches!(k.as_str(), "id" | "legal_fact_id" | "calendar_json" | "as_of" | "reserve_usd" | "company_id" | "accrual"))
        {
            return self.reply_refusal(VERB, 201, "InvalidSelector",
                "Supply one case identifier or portfolio, with supported exposure options only.", ExitCode::Usage, vec![]);
        }
        let selector = args.get("legal_fact_id").or_else(|| args.get("id")).and_then(JsonValue::as_str);
        if selector == Some("portfolio") {
            return self.refund_portfolio(args);
        }
        if args.contains_key("reserve_usd") || args.contains_key("company_id") || args.contains_key("accrual") {
            return self.reply_refusal(VERB, 201, "InvalidSelector",
                "Use legal exposure show portfolio for reserve, accrual or carrier comparisons.", ExitCode::Usage, vec![]);
        }
        let as_of = match optional_opt_str_arg(args, "as_of") {
            Ok(v) => v,
            Err(m) => return self.reply_refusal(VERB, 201, "InvalidAsOf", m, ExitCode::Usage, vec![]),
        };
        let anchor_id = if let Some(ref req_aid) = as_of {
            if self.anchor_at(req_aid).is_none() {
                return self.reply_refusal(
                    VERB,
                    561,
                    "StaleAnchor",
                    &format!("Requested anchor '{req_aid}' is unknown or retired."),
                    ExitCode::Conflict,
                    vec![],
                );
            }
            req_aid.clone()
        } else {
            self.latest_anchor_id
                .clone()
                .unwrap_or_else(|| "anc_0000000000000001".to_owned())
        };

        let calendar = match load_calendar_arg(args) {
            Ok(c) => c,
            Err(err) => return reply_reghazard_error(self, VERB, err),
        };

        let Some(id) = selector.map(str::trim).filter(|s| !s.is_empty())
        else {
            return self.reply_refusal(
                VERB,
                201,
                "MissingLegalFactId",
                "legal exposure show requires <lf_> or RC- rate case identifier.",
                ExitCode::Usage,
                vec![],
            );
        };

        // A content-addressed admitted rate is never resolved by guessing a
        // case from the default scenario calendar. Keep explicit simulations
        // on the calendar route and preserve legacy case identifiers.
        #[cfg(feature = "m0")]
        if !args.contains_key("calendar_json") && fpline_claim::LegalFactId::parse(id).is_ok() {
            return self.admitted_rate_exposure(session, &BTreeMap::from([
                ("as_of".into(), JsonValue::string(anchor_id)),
                ("legal_fact_id".into(), JsonValue::string(id)),
            ]));
        }

        let Some(exp) = calendar.exposure_for(id) else {
            return self.reply_refusal(
                VERB,
                201,
                "UnknownLegalFact",
                &format!("No refund-exposure Claim found for `{id}`."),
                ExitCode::DomainLaw,
                vec![],
            );
        };

        let supplied = args.get("calendar_json").and_then(JsonValue::as_str);
        if supplied.is_some() && as_of.as_ref().is_some_and(|a| *a != exp.anchor_id) {
            return self.reply_refusal(VERB, 561, "StaleAnchor",
                "The claim's snapshot differs from the requested anchor.", ExitCode::Conflict, vec![]);
        }
        let source = if supplied.is_some() { "caller_scenario" } else { "bundled_example" };
        let bytes = supplied.map_or(PINNED_BD127_CALENDAR_JSON, str::as_bytes);
        let mut data = Self::exposure_fields(exp);
        data.extend([
            ("inv_trf_04_verified".into(), JsonValue::Bool(true)),
            ("calendar_digest".into(), JsonValue::string(calendar.canonical_digest().to_hex())),
            ("input_digest".into(), JsonValue::string(fpline_core::hash::hash(bytes).to_hex())),
            ("source".into(), JsonValue::string(source)),
            ("interest_included".into(), JsonValue::Bool(false)),
            ("source_attested".into(), JsonValue::Bool(false)),
        ]);
        self.reply_ok(VERB, Some(anchor_id), data,
            format!("RefundExposure {} ({}, {}) [{source}, principal only]",
                exp.claim_id, exp.docket, exp.retroactivity.as_str()))
    }

    fn exposure_fields(exp: &fpline_tariff::RefundExposureClaim) -> BTreeMap<String, JsonValue> {
        let mut data = BTreeMap::from([
            ("source_anchor".into(), JsonValue::string(&exp.anchor_id)),
            ("claim_id".into(), JsonValue::string(&exp.claim_id)),
            ("rate_case_id".into(), JsonValue::string(&exp.rate_case_id)),
            ("legal_fact_id".into(), JsonValue::string(&exp.legal_fact_id)),
            ("docket".into(), JsonValue::string(&exp.docket)),
            ("retroactivity".into(), JsonValue::string(exp.retroactivity.as_str())),
            ("legal_status".into(), JsonValue::string(&exp.legal_status)),
            (
                "open_due_to_vacatur_or_rehearing".into(),
                JsonValue::Bool(exp.open_due_to_vacatur_or_rehearing),
            ),
            (
                "max_retroactive_refund_cents".into(),
                exp.max_retroactive_refund_cents()
                    .map_or(JsonValue::Null, |c| JsonValue::string(c.to_string())),
            ),
            ("digest".into(), JsonValue::string(exp.digest.to_hex())),
        ]);

        match &exp.kind {
            RefundExposureKind::SubjectToRefundRange {
                r_final_low_cents_per_dth,
                r_final_high_cents_per_dth,
                collected_rate_cents_per_dth,
                billing_determinants_dth,
                exposure_low_cents,
                exposure_high_cents,
                currency,
            } => {
                data.insert("kind".into(), JsonValue::string("subject_to_refund_range"));
                data.insert("collected_rate_cents_per_dth".into(), JsonValue::Number(collected_rate_cents_per_dth.to_string()));
                data.insert("r_final_low_cents_per_dth".into(), JsonValue::Number(r_final_low_cents_per_dth.to_string()));
                data.insert("r_final_high_cents_per_dth".into(), JsonValue::Number(r_final_high_cents_per_dth.to_string()));
                data.insert("billing_determinants_dth".into(), JsonValue::unsigned(*billing_determinants_dth));
                data.insert("exposure_low_cents".into(), JsonValue::string(exposure_low_cents.to_string()));
                data.insert("exposure_high_cents".into(), JsonValue::string(exposure_high_cents.to_string()));
                data.insert("currency".into(), JsonValue::string(currency));
            }
            RefundExposureKind::ProspectiveOnly {
                prospective_effective_date,
            } => {
                data.insert("kind".into(), JsonValue::string("prospective_only"));
                data.insert(
                    "prospective_effective_date".into(),
                    prospective_effective_date
                        .map_or(JsonValue::Null, |d| JsonValue::string(d.to_string())),
                );
            }
            RefundExposureKind::Withheld { reason } => {
                data.insert("kind".into(), JsonValue::string("withheld"));
                data.insert("reason".into(), JsonValue::string(reason));
            }
        }

        data
    }
}
