//! BD-094. Build the same comparison before submission, at commitment and
//! during private vault recovery. A preview never authenticates an input.
use std::collections::BTreeMap;
use fpline_core::Digest;
use fpline_envelope::{ExitCode, JsonValue as J, json};
use fpline_filing::vault_codec::{self, ParsedRlCard, ParsedRlHorizon};
use fpline_forecast::{ForecastRegistration, real_lane::{
    ArmOutcome, BaselineArmKind, CardKind, ComparatorRecipe, EstimandHorizon, HistoricalObservation,
    RealLaneError, RealLaneQuestion, validate_and_freeze_card, comparators::{
        ComparatorError as Error, Prepared, Prior, Snapshot, Support, VERSION, prepare,
    },
}};
use fpline_ratebase::comparators::{Index, t1_target};

type Fields = BTreeMap<String, J>;

pub(super) fn card(c: ParsedRlCard) -> Result<RealLaneQuestion, RealLaneError> {
    let kind = match c.kind.as_str() {
        "oil.page700.cos" => CardKind::OilPage700Cos,
        "oil.page700.revenue" => CardKind::OilPage700Revenue,
        "oil.page700.barrel_miles" => CardKind::OilPage700BarrelMiles,
        "gas.page520.fuel" => CardKind::GasPage520Fuel,
        "gas.page520.filed_lauf" => CardKind::GasPage520FiledLauf,
        _ => return Err(RealLaneError::InvalidInput("unsupported filing card")),
    };
    let horizon = match c.horizon {
        ParsedRlHorizon::AnnualUnconditioned { year } => EstimandHorizon::AnnualUnconditioned { year },
        ParsedRlHorizon::Q4Exact { year, ytd_q3_fact_id, ytd_q3_digest } =>
            EstimandHorizon::Q4Exact { year, ytd_q3_fact_id, ytd_q3_digest },
        ParsedRlHorizon::YtdConditioned { year, ytd_quarter, ytd_value_minor, ytd_fact_id, ytd_digest } =>
            EstimandHorizon::YtdConditioned { year, ytd_quarter, ytd_value_minor, ytd_fact_id, ytd_digest },
    };
    Ok(RealLaneQuestion {
        card_id: String::new(), card_key: c.card_key, kind, horizon,
        internal_respondent_name: c.internal_respondent_name, internal_cid: c.internal_cid,
        ytd_vintage_present: c.ytd_vintage_present, is_annual_labelled: c.is_annual_labelled,
        is_t1_nowcast: c.is_t1_nowcast, unit: c.unit, anchor_id: c.anchor_id,
        cutoff_unix_secs: c.cutoff_unix_secs, resolution_policy: c.resolution_policy,
        digest: Digest::from_bytes([0; 32]),
    })
}

fn invalid() -> Error {
    Error::Arm(RealLaneError::InvalidInput("incomplete or unsupported T-1 comparator inputs"))
}

fn exact(row: &J, fields: &[&str]) -> Result<(), Error> {
    match row {
        J::Object(values) if values.len() == fields.len() && fields.iter().all(|key| values.contains_key(*key)) => Ok(()),
        _ => Err(invalid()),
    }
}

fn text<'a>(row: &'a J, name: &str) -> Result<&'a str, Error> {
    row.get(name).and_then(J::as_str).ok_or_else(invalid)
}

fn integer<T: std::str::FromStr>(row: &J, key: &str) -> Result<T, Error> {
    let Some(J::Number(token)) = row.get(key) else { return Err(invalid()); };
    token.parse().map_err(|_| invalid())
}

pub(super) struct Comparison {
    pub(super) inputs: J,
    pub(super) prepared: Prepared,
    notice: Option<NoticePin>,
}

struct NoticePin {
    index: Index,
    declaration: Digest,
    available_at: i64,
    millionths: u64,
}

impl Comparison {
    pub(super) fn read(args: &Fields) -> Result<Self, Error> {
        let (Some(cards @ J::Array(list)), Some(baseline)) = (args.get("cards"), args.get("baseline"))
            else { return Err(invalid()); };
        let [source] = list.as_slice() else { return Err(invalid()); };
        if source.get("resolution_policy").and_then(J::as_str) != Some("first_published") {
            return Err(Error::VintageUnspecified);
        }
        let mut keys = vec!["card_key", "kind", "internal_respondent_name", "internal_cid", "unit",
            "horizon_kind", "year", "is_t1_nowcast", "ytd_vintage_present", "is_annual_labelled",
            "anchor_id", "cutoff_unix_secs", "resolution_policy"];
        match text(source, "horizon_kind")? {
            "annual_unconditioned" => {}
            "q4_exact" => keys.extend(["ytd_q3_fact_id", "ytd_q3_digest"]),
            "ytd_conditioned" => keys.extend(["ytd_quarter", "ytd_value_minor", "ytd_fact_id", "ytd_digest"]),
            _ => return Err(Error::SupportMismatch),
        }
        exact(source, &keys)?;
        text(source, "anchor_id")?;
        for key in ["is_annual_labelled", "is_t1_nowcast", "ytd_vintage_present"] {
            if !matches!(source.get(key), Some(J::Bool(_))) { return Err(invalid()); }
        }
        integer::<u16>(source, "year")?;
        integer::<i64>(source, "cutoff_unix_secs")?;
        if source.get("ytd_value_minor").is_some() {
            integer::<u8>(source, "ytd_quarter")?;
            let y = text(source, "ytd_value_minor")?;
            if y.trim() != y { return Err(invalid()); }
        }
        for key in ["ytd_digest", "ytd_q3_digest"] {
            if source.get(key).is_some() {
                Digest::parse_hex(text(source, key)?).map_err(|_| invalid())?;
            }
        }
        exact(baseline, &["schema", "card_key", "recipe_id", "index_ref", "index_multiplier_millionths",
            "persistence_rule", "climatology_window_years", "min_clim_history_years", "history",
            "manifest_digest", "series_digest", "series_available_at", "ytd_available_at", "registry_epoch", "minor_scale"])?;
        if text(baseline, "schema")? != VERSION { return Err(invalid()); }
        let Some(J::Array(history)) = baseline.get("history") else { return Err(invalid()); };
        if history.len() > 10 { return Err(invalid()); }
        integer::<u16>(baseline, "climatology_window_years")?;
        integer::<u16>(baseline, "min_clim_history_years")?;
        if baseline.get("index_multiplier_millionths") != Some(&J::Null) {
            integer::<u64>(baseline, "index_multiplier_millionths")?;
        }
        let inputs = J::Object(BTreeMap::from([("cards".into(), cards.clone()), ("baseline".into(), baseline.clone())]));
        let bytes = json::encode(&inputs).map_err(|_| invalid())?;
        let mut parsed = vault_codec::decode_real_lane_request_json(&bytes, "").map_err(|_| invalid())?;
        let raw = parsed.cards.pop().ok_or_else(invalid)?;
        let target = t1_target(&raw.kind).ok_or(Error::SupportMismatch)?;
        let card = validate_and_freeze_card(card(raw).map_err(Error::Arm)?).map_err(Error::Arm)?;
        let bm = parsed.baseline.ok_or_else(invalid)?;
        let captured = bm.index_ref.strip_prefix("captured:");
        if card.card_key != bm.card_key || card.unit != target.unit
            || captured.unwrap_or(&bm.index_ref) != target.index.reference()
            || (captured.is_some() && target.index == Index::IdentityPhysical)
            || (target.index == Index::IdentityPhysical && bm.index_multiplier_millionths != Some(1_000_000)) {
            return Err(Error::SupportMismatch);
        }
        let captured = captured.is_some();
        let recipe = ComparatorRecipe {
            recipe_id: bm.recipe_id, index_ref: bm.index_ref, index_multiplier_millionths: bm.index_multiplier_millionths,
            persistence_rule: bm.persistence_rule, climatology_window_years: bm.climatology_window_years,
            min_clim_history_years: bm.min_clim_history_years, anchor_id: card.anchor_id.clone(),
            cutoff_unix_secs: card.cutoff_unix_secs,
        };
        let cut = Snapshot {
            manifest: Digest::parse_hex(text(baseline, "manifest_digest")?).map_err(|_| invalid())?,
            series: Digest::parse_hex(text(baseline, "series_digest")?).map_err(|_| invalid())?,
            registry_epoch: integer(baseline, "registry_epoch")?,
            minor_scale: integer(baseline, "minor_scale")?,
            series_available_at: integer(baseline, "series_available_at")?,
            ytd_available_at: match baseline.get("ytd_available_at") {
                Some(J::Null) => None, _ => Some(integer(baseline, "ytd_available_at")?),
            },
        };
        let mut priors = Vec::new();
        for (row, h) in history.iter().zip(bm.history) {
            let vintage = text(row, "vintage").map_err(|_| Error::VintageUnspecified)?;
            integer::<u16>(row, "year")?;
            integer::<i64>(row, "published_at_unix_secs")?;
            if text(row, "value_minor")? != h.value_minor.to_string()
                || text(row, "fact_digest")? != h.fact_digest.to_hex() { return Err(invalid()); }
            exact(row, &["year", "value_minor", "fact_id", "fact_digest", "published_at_unix_secs",
                "respondent_id", "kind", "unit", "support", "vintage"])?;
            let support = match text(row, "support")? {
                "annual" => Support::Annual,
                "jan_sep" => Support::JanSep,
                "q4" => Support::FourthQuarter,
                _ => return Err(Error::SupportMismatch),
            };
            priors.push(Prior {
                fact: HistoricalObservation { year: h.year, value_minor: h.value_minor,
                    fact_id: h.fact_id, fact_digest: h.fact_digest, published_at_unix_secs: h.published_at_unix_secs },
                respondent: text(row, "respondent_id")?.into(), unit: text(row, "unit")?.into(),
                kind: text(row, "kind")?.into(), support, vintage: vintage.into(),
            });
        }
        let prepared = prepare(&card, &recipe, cut, &priors)?;
        // Preserve the same order in private openings as in the hashed snapshot.
        let mut ordered: Vec<_> = priors.iter().zip(history).collect();
        ordered.sort_by_key(|(prior, _)| (prior.fact.year, prior.support));
        let Some(J::Object(mut canonical)) = inputs.get("baseline").cloned() else { return Err(invalid()); };
        canonical.insert("history".into(), J::Array(ordered.into_iter().map(|(_, row)| row.clone()).collect()));
        let inputs = J::Object(Fields::from([("cards".into(), cards.clone()), ("baseline".into(), J::Object(canonical))]));
        let notice = if captured {
            Some(NoticePin {
                index: target.index, declaration: cut.series, available_at: cut.series_available_at,
                millionths: recipe.index_multiplier_millionths.ok_or(Error::SupportMismatch)?,
            })
        } else { None };
        Ok(Self { inputs, prepared, notice })
    }

    /// Check the declaration, source access and annual arithmetic together.
    /// Repeat on reads and retries, including after reopening the private vault.
    pub(super) fn verify_series(&self, node: &crate::ServiceNode, session: &crate::VerifiedSession, verb: &str)
        -> Result<(), Box<crate::ServiceReply>> {
        use fpline_claim::Projected;
        use fpline_units::RoundingMode;
        let Some(pin) = &self.notice else { return Ok(()); };
        let verified = node.with_filing_read_context(session, verb, |registry, reader, context, _, _| {
            let anchor = node.anchor_at(&self.prepared.card().anchor_id)?;
            if anchor.record_time.supported().latest().unix_seconds() != pin.available_at { return None; }
            let mut matching = node.filing_reads.as_ref()?.notice_inputs().iter().filter(|input|
                input.spec.scope == reader.scope && input.spec.index_year == 2026
                    && input.fingerprint().ok() == Some(pin.declaration));
            let input = matching.next()?;
            if matching.next().is_some() { return None; }
            let Projected::Visible(resolved) = crate::notice_inputs::resolve_notice_from_stores(
                &node.ledger, &node.cas, input, &reader.scope, anchor, registry, context).ok()? else { return None; };
            let reconstruction = &resolved.reconstruction;
            if resolved.view.index_year != 2026 || !crate::notice_known_answer_wire::benchmark(&resolved).0
                || reconstruction.prior().year() != 2024 || reconstruction.recent().year() != 2025 {
                return None;
            }
            let published = reconstruction.matched_published_millionths().ok()?;
            let actual = match pin.index {
                Index::OilNotice => published,
                // COS uses the published annual PPI ratio without the oil adjustment.
                Index::PpiFinishedGoods => reconstruction.recent().applied_annual_value()
                    .checked_div(reconstruction.prior().applied_annual_value()).ok()?
                    .round_scaled(6, RoundingMode::HalfEven).ok()?.value,
                Index::IdentityPhysical => return None,
            };
            (i128::from(pin.millionths) == actual).then_some(())
        })?;
        verified.ok_or_else(|| Box::new(node.reply_refusal_for(Some(session), Some("CELL-FIL"), verb,
            270, "IndependentReceiptRequired", "No matching, accessible notice reconstruction at the frozen cut.",
            ExitCode::DomainLaw, vec![])))
    }

    pub(super) fn bind(&self, registration: ForecastRegistration) -> Result<ForecastRegistration, Error> {
        let card = self.prepared.card();
        if !registration.is_nowcast_at_issue { return Err(Error::NowcastRequired); }
        if registration.anchor_id != card.anchor_id { return Err(Error::Lookahead); }
        registration.with_t1_comparators(&self.prepared).map_err(|error| match error.refusal_code() {
            617 => Error::Arm(RealLaneError::ImproperScoringClaim("T-1 arms require a CRPS forecast law")),
            _ => Error::SupportMismatch,
        })
    }

    pub(super) fn view(&self, key: Option<&[u8; 32]>) -> J {
        let prepared = &self.prepared;
        let bundle = prepared.bundle();
        let mut arms = Fields::new();
        for (kind, arm) in &bundle.arms {
            let mut fields = Fields::from([
                ("representation".into(), J::string("cdf_closed_form")),
                ("elicited_object".into(), J::string("full_distribution")),
                ("score_rule".into(), J::string("crps")),
                ("law".into(), J::string(if *kind == BaselineArmKind::NClim { "empirical" } else { "point_mass" })),
            ]);
            match arm {
                ArmOutcome::Forecast { value_minor, empirical_values_minor, source_years, source_fact_ids, source_digests } => {
                    fields.insert("status".into(), J::string("forecast"));
                    fields.insert("value_minor".into(), J::string(value_minor.to_string()));
                    fields.insert("empirical_values_minor".into(), J::Array(empirical_values_minor.iter()
                        .map(|v| J::string(v.to_string())).collect()));
                    fields.insert("source_years".into(), J::Array(source_years.iter()
                        .map(|year| J::unsigned(u64::from(*year))).collect()));
                    if key.is_none() {
                        fields.insert("source_fact_ids".into(), J::Array(source_fact_ids.iter().map(J::string).collect()));
                        fields.insert("source_digests".into(), J::Array(source_digests.iter().map(|d| J::string(d.to_hex())).collect()));
                    }
                }
                ArmOutcome::InsufficientHistory { observed_periods, required_periods } => {
                    fields.insert("status".into(), J::string("insufficient_history"));
                    fields.insert("observed_periods".into(), J::unsigned(*observed_periods as u64));
                    fields.insert("required_periods".into(), J::unsigned(*required_periods as u64));
                }
                ArmOutcome::MissingIndex { observed_periods } => {
                    fields.insert("status".into(), J::string("missing_index"));
                    fields.insert("observed_periods".into(), J::unsigned(*observed_periods as u64));
                }
            }
            arms.insert(kind.as_str().into(), J::Object(fields));
        }
        let mut result = Fields::from([
            ("schema".into(), J::string(VERSION)),
            ("history_provenance".into(), J::string("caller_declared")),
            ("series_provenance".into(), J::string(if self.notice.is_some() {
                "captured_notice"
            } else { "caller_declared" })),
            ("arms".into(), J::Object(arms)),
            ("anchor_id".into(), J::string(&bundle.anchor_id)),
            ("cutoff_unix_secs".into(), J::Number(bundle.cutoff_unix_secs.to_string())),
            ("recipe_digest".into(), J::string(bundle.recipe_digest.to_hex())),
            ("counted_eligible".into(), J::Bool(false)),
            ("is_nowcast_at_issue".into(), J::Bool(true)),
        ]);
        if let Some(baseline) = self.inputs.get("baseline") {
            for k in ["registry_epoch", "minor_scale", "manifest_digest", "series_digest"] {
                if key.is_some() && k.ends_with("_digest") { continue; }
                if let Some(v) = baseline.get(k) { result.insert(k.into(), v.clone()); }
            }
        }
        if let Some(key) = key {
            let mut h = fpline_core::hash::Hasher::new_keyed(key);
            h.update(b"fpline.t1.blinded-preview.v1\0");
            h.update(prepared.digest().as_bytes());
            result.insert("preview_digest".into(), J::string(h.finalize().to_hex()));
        } else {
            result.insert("card_id".into(), J::string(&bundle.card_id));
            result.insert("card_digest".into(), J::string(bundle.card_digest.to_hex()));
            result.insert("bundle_digest".into(), J::string(prepared.digest().to_hex()));
            result.insert("arms_digest".into(), J::string(bundle.bundle_digest.to_hex()));
            result.insert("inputs".into(), self.inputs.clone());
        }
        J::Object(result)
    }
}

impl crate::ServiceNode {
    pub(super) fn comparator_refusal(&self, verb: &str, error: Error) -> crate::ServiceReply {
        let code = error.refusal_code();
        let (title, detail, exit) = match code {
            103 => ("SupportMismatch", "T-1 scope, recipe, period, unit or support mismatch.", ExitCode::DomainLaw),
            208 => ("AvailabilityLookahead", "Baseline evidence must be available on the frozen cut.", ExitCode::DomainLaw),
            221 => ("VintageUnspecified", "Specify the as-of history vintage and original resolution vintage.", ExitCode::DomainLaw),
            505 => ("Indeterminate", "Exact comparator arithmetic overflow.", ExitCode::Indeterminate),
            608 => ("ForecastAfterResolution", "T-1 is an explicitly uncounted nowcast.", ExitCode::Authorization),
            617 => ("ImproperScoringRule", "T-1 comparators require a full distribution scored by CRPS.", ExitCode::Authorization),
            _ => ("InvalidComparator", "Supply one complete T-1 card and frozen comparator recipe.", ExitCode::DomainLaw),
        };
        self.reply_refusal(verb, code, title, detail, exit, vec![])
    }
}
