//! Explicit owner configuration for source-extracted filing reads.
//!
//! This is a startup configuration boundary, not an RPC input or an admission
//! receipt. The owner supplies the current disclosure policy, declared physical
//! bases and authenticated-principal bindings. Loading it creates no source
//! permission, filing, mapping, credential, clock evidence or qualification.
//! Every read still evaluates the complete current policy at the service clock.

mod policy;
mod units;
mod forecast;
mod wngsr;

use std::{collections::{BTreeMap, BTreeSet}, fmt};

use fpline_claim::{FilingDecisionScope, ScopeId};
use fpline_core::{Digest, WorldId, hash::hash};
use fpline_envelope::{JsonValue, json};
use fpline_ledger::{ContextId, ContextRef};

use crate::{FilingReadConfig, FilingReader, Page700MappingSelector, ReturnPopulationSelector};
use crate::fuel_inputs::decode_cross_schedule_input;
use crate::keystone_inputs::decode_keystone_input;
use crate::pct_inputs::decode_pct_input;
use crate::rev_cos_inputs::decode_rev_cos_input;
use crate::ceiling_inputs::decode_ceiling_input;
use crate::notice_inputs::decode_notice_input;

pub const MAX_FILING_CONFIG_BYTES: usize = json::MAX_BYTES;
const MAX_ROWS: usize = 4096;
const MAX_READERS: usize = 1024;

/// A bounded diagnostic. Untrusted configuration values are never echoed into
/// daemon logs, including when a credential was mistakenly placed in the file.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FilingConfigError(&'static str);

impl fmt::Display for FilingConfigError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result { out.write_str(self.0) }
}
impl std::error::Error for FilingConfigError {}

type Result<T> = std::result::Result<T, FilingConfigError>;

/// The parsed owner bundle. Installation and the durable epoch fence belong to
/// the service owner; parsing alone cannot authorize a request.
pub struct FilingDeploymentConfig {
    world: WorldId,
    policy_epoch: u64,
    policy_digest: Digest,
    authorization_digest: Digest,
    bases_epoch: u64,
    bases_digest: Digest,
    registry_digest: Digest,
    reads: FilingReadConfig,
}

impl FilingDeploymentConfig {
    /// Parse fpline.filing-deployment/1 through /17. Version 2 additionally requires
    /// return_mappings, selecting retained complete annual populations. Version
    /// 3 also requires canonical cross_schedule_inputs owner declarations, and
    /// version 4 requires keystone_inputs for captured monthly reconciliations.
    /// Version 5 requires pct_inputs for source-backed legal-rate diagnostics.
    /// Version 6 adds the independently captured Page 520 panels. Version 7
    /// requires rev_cos_inputs for captured known-basis revenue/COS diagnostics.
    /// Version 8 requires ceiling_inputs for source-backed movement ceilings.
    /// Version 9 adds fixed RM26-6 workpaper captures and independent comparisons.
    /// Version 10 adds standalone captured annual notice/BLS comparisons.
    /// Version 11 adds captured annual movement/PCT comparison cohorts while
    /// retaining the standalone annual notice declarations.
    /// Version 12 adds the independently captured fourteen-version historical
    /// notice roster and its exact retained replay cuts.
    /// Version 13 adds source-only selectors for original Page 700 forecast
    /// outcome verification using independently enrolled transparency logs.
    /// Version 14 adds explicit measure, physical basis and dimension selectors
    /// for original oil revenue/barrel-mile and gas fuel/LAUF observations.
    /// An explicit null observation preserves an existing version-13 COS policy.
    /// Version 15 adds explicit first-quarter and annual targets. A null
    /// target preserves version 13/14 selectors and their policy digests.
    /// Version 16 adds per-reader governed capture interpretations (M1).
    /// Version 17 adds source-only weekly natural-gas storage forecast
    /// selectors. Its tariff_captures must be empty in a build without M1.
    /// All fields are required, unknown fields and duplicate identities are
    /// rejected, and every nested world must equal the deployment world. Grant
    /// validity is half-open; no field can select the current disclosure time.
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        let value = json::parse(bytes).map_err(|_| bad("configuration must be bounded valid JSON"))?;
        let schema = text(get(&value, "schema")?)?;
        // The exact schema match below rejects aliases and unknown versions.
        let version = schema.strip_prefix("fpline.filing-deployment/")
            .and_then(|suffix| suffix.parse::<u8>().ok()).ok_or_else(|| bad("unsupported filing deployment schema"))?;
        let has_census_panels = version >= 6;
        let has_ceiling_inputs = version >= 8;
        let has_workpaper_inputs = version >= 9;
        let has_notice_inputs = version >= 10;
        let has_index_known_answers = version >= 11;
        let has_notice_history = version >= 12;
        let has_forecast_sources = version >= 13;
        let has_wngsr_sources = version >= 17;
        let (has_return_mappings, has_cross_schedule_inputs, has_keystone_inputs, has_pct_inputs, has_rev_cos_inputs) = match schema {
            "fpline.filing-deployment/1" => {
                keys(&value, &["schema", "world", "registry", "policy", "readers", "page700_mappings"])?;
                (false, false, false, false, false)
            },
            "fpline.filing-deployment/2" => {
                keys(&value, &["schema", "world", "registry", "policy", "readers", "page700_mappings", "return_mappings"])?;
                (true, false, false, false, false)
            },
            "fpline.filing-deployment/3" => {
                keys(&value, &["schema", "world", "registry", "policy", "readers", "page700_mappings", "return_mappings", "cross_schedule_inputs"])?;
                (true, true, false, false, false)
            },
            "fpline.filing-deployment/4" => {
                keys(&value, &["schema", "world", "registry", "policy", "readers", "page700_mappings", "return_mappings", "cross_schedule_inputs", "keystone_inputs"])?;
                (true, true, true, false, false)
            },
            "fpline.filing-deployment/5" => {
                keys(&value, &["schema", "world", "registry", "policy", "readers", "page700_mappings", "return_mappings", "cross_schedule_inputs", "keystone_inputs", "pct_inputs"])?;
                (true, true, true, true, false)
            },
            "fpline.filing-deployment/6" => {
                keys(&value, &["schema", "world", "registry", "policy", "readers", "page700_mappings", "return_mappings", "cross_schedule_inputs", "keystone_inputs", "pct_inputs", "page520_panels"])?;
                (true, true, true, true, false)
            },
            "fpline.filing-deployment/7" => {
                keys(&value, &["schema", "world", "registry", "policy", "readers", "page700_mappings", "return_mappings", "cross_schedule_inputs", "keystone_inputs", "pct_inputs", "page520_panels", "rev_cos_inputs"])?;
                (true, true, true, true, true)
            },
            "fpline.filing-deployment/8" => {
                keys(&value, &["schema", "world", "registry", "policy", "readers", "page700_mappings", "return_mappings", "cross_schedule_inputs", "keystone_inputs", "pct_inputs", "page520_panels", "rev_cos_inputs", "ceiling_inputs"])?;
                (true, true, true, true, true)
            },
            "fpline.filing-deployment/9" => {
                keys(&value, &["schema", "world", "registry", "policy", "readers", "page700_mappings", "return_mappings", "cross_schedule_inputs", "keystone_inputs", "pct_inputs", "page520_panels", "rev_cos_inputs", "ceiling_inputs", "workpaper_inputs"])?;
                (true, true, true, true, true)
            },
            "fpline.filing-deployment/10" => {
                keys(&value, &["schema", "world", "registry", "policy", "readers", "page700_mappings", "return_mappings", "cross_schedule_inputs", "keystone_inputs", "pct_inputs", "page520_panels", "rev_cos_inputs", "ceiling_inputs", "workpaper_inputs", "notice_inputs"])?;
                (true, true, true, true, true)
            },
            "fpline.filing-deployment/11" => {
                keys(&value, &["schema", "world", "registry", "policy", "readers", "page700_mappings", "return_mappings", "cross_schedule_inputs", "keystone_inputs", "pct_inputs", "page520_panels", "rev_cos_inputs", "ceiling_inputs", "workpaper_inputs", "notice_inputs", "index_known_answers"])?;
                (true, true, true, true, true)
            },
            "fpline.filing-deployment/12" => {
                keys(&value, &["schema", "world", "registry", "policy", "readers", "page700_mappings", "return_mappings", "cross_schedule_inputs", "keystone_inputs", "pct_inputs", "page520_panels", "rev_cos_inputs", "ceiling_inputs", "workpaper_inputs", "notice_inputs", "index_known_answers", "notice_history_known_answers"])?;
                (true, true, true, true, true)
            },
            "fpline.filing-deployment/13" | "fpline.filing-deployment/14" | "fpline.filing-deployment/15" => {
                keys(&value, &["schema", "world", "registry", "policy", "readers", "page700_mappings", "return_mappings", "cross_schedule_inputs", "keystone_inputs", "pct_inputs", "page520_panels", "rev_cos_inputs", "ceiling_inputs", "workpaper_inputs", "notice_inputs", "index_known_answers", "notice_history_known_answers", "forecast_filing_sources"])?;
                (true, true, true, true, true)
            },
            #[cfg(feature = "m1")]
            "fpline.filing-deployment/16" => {
                keys(&value, &["schema", "world", "registry", "policy", "readers", "page700_mappings", "return_mappings", "cross_schedule_inputs", "keystone_inputs", "pct_inputs", "page520_panels", "rev_cos_inputs", "ceiling_inputs", "workpaper_inputs", "notice_inputs", "index_known_answers", "notice_history_known_answers", "forecast_filing_sources", "tariff_captures"])?;
                (true, true, true, true, true)
            },
            "fpline.filing-deployment/17" => {
                keys(&value, &["schema", "world", "registry", "policy", "readers", "page700_mappings", "return_mappings", "cross_schedule_inputs", "keystone_inputs", "pct_inputs", "page520_panels", "rev_cos_inputs", "ceiling_inputs", "workpaper_inputs", "notice_inputs", "index_known_answers", "notice_history_known_answers", "forecast_filing_sources", "tariff_captures", "forecast_wngsr_sources"])?;
                (true, true, true, true, true)
            },
            _ => return Err(bad("unsupported filing deployment schema")),
        };
        let world = world(get(&value, "world")?)?;
        let registry = units::load(get(&value, "registry")?)?;
        let policy = policy::load(get(&value, "policy")?, &world)?;
        let mut readers = BTreeMap::new();
        for value in array(get(&value, "readers")?, MAX_READERS)? {
            keys(value, &["principal", "scope", "purpose", "usage"])?;
            let principal = id(get(value, "principal")?)?;
            let reader = FilingReader {
                scope: scope(get(value, "scope")?, &world)?,
                purpose: id(get(value, "purpose")?)?,
                usage: policy::usage(get(value, "usage")?)?,
            };
            if readers.insert(principal, reader).is_some() {
                return Err(bad("duplicate filing reader principal"));
            }
        }
        let mut mappings = Vec::new();
        for value in array(get(&value, "page700_mappings")?, MAX_READERS)? {
            keys(value, &["reader", "company_id", "calendar_year", "mapping", "sender_taint"])?;
            let reader = readers.get(&id(get(value, "reader")?)?)
                .ok_or_else(|| bad("Page 700 selector references an unconfigured reader"))?;
            let reference = get(value, "mapping")?;
            keys(reference, &["context", "seq", "digest"])?;
            if text(get(reference, "context")?)? != ContextId::CellFil.as_str() {
                return Err(bad("Page 700 mapping must reference CELL-FIL"));
            }
            mappings.push(Page700MappingSelector {
                scope: reader.scope.clone(),
                company_id: id(get(value, "company_id")?)?,
                calendar_year: i32::try_from(integer(get(value, "calendar_year")?)?)
                    .map_err(|_| bad("invalid Page 700 calendar year"))?,
                mapping: ContextRef {
                    context: ContextId::CellFil,
                    seq: unsigned(get(reference, "seq")?)?,
                    digest: digest(get(reference, "digest")?)?,
                },
                sender_taint: policy::label(get(value, "sender_taint")?)?,
            });
        }
        let mut return_mappings = Vec::new();
        if has_return_mappings {
            for value in array(get(&value, "return_mappings")?, 64)? {
                keys(value, &["reader", "calendar_year", "mapping", "sender_taint"])?;
                let reader = readers.get(&id(get(value, "reader")?)?)
                    .ok_or_else(|| bad("return population selector references an unconfigured reader"))?;
                let reference = get(value, "mapping")?;
                keys(reference, &["context", "seq", "digest"])?;
                if text(get(reference, "context")?)? != ContextId::CellFil.as_str() {
                    return Err(bad("return population mapping must reference CELL-FIL"));
                }
                return_mappings.push(ReturnPopulationSelector {
                    scope: reader.scope.clone(),
                    calendar_year: i32::try_from(integer(get(value, "calendar_year")?)?)
                        .map_err(|_| bad("invalid return population calendar year"))?,
                    mapping: ContextRef {
                        context: ContextId::CellFil,
                        seq: unsigned(get(reference, "seq")?)?,
                        digest: digest(get(reference, "digest")?)?,
                    },
                    sender_taint: policy::label(get(value, "sender_taint")?)?,
                });
            }
        }
        let mut cross_schedule_inputs = Vec::new();
        if has_cross_schedule_inputs {
            for declaration in array(get(&value, "cross_schedule_inputs")?, 64)? {
                // Decode the complete canonical owner declaration, including
                // private retained capture handles. Neither this decoder nor
                // configuration installation opens CAS or grants source rights.
                // Runtime resolution verifies every capture and resolves every
                // filing operand again at the retained cut under current policy.
                let bytes = json::encode(declaration)
                    .map_err(|_| bad("cross-schedule declaration exceeds its encoding bound"))?;
                cross_schedule_inputs.push(decode_cross_schedule_input(&bytes)
                    .map_err(|_| bad("invalid canonical cross-schedule declaration"))?);
            }
        }
        let mut keystone_inputs = Vec::new();
        if has_keystone_inputs {
            for declaration in array(get(&value, "keystone_inputs")?, 64)? {
                let bytes = json::encode(declaration)
                    .map_err(|_| bad("Keystone declaration exceeds its encoding bound"))?;
                keystone_inputs.push(decode_keystone_input(&bytes)
                    .map_err(|_| bad("invalid canonical Keystone declaration"))?);
            }
        }
        let mut pct_inputs = Vec::new();
        if has_pct_inputs {
            for declaration in array(get(&value, "pct_inputs")?, 256)? {
                let bytes = json::encode(declaration)
                    .map_err(|_| bad("PCT declaration exceeds its encoding bound"))?;
                pct_inputs.push(decode_pct_input(&bytes)
                    .map_err(|_| bad("invalid canonical PCT declaration"))?);
            }
        }
        #[cfg(feature = "m1")]
        let mut tariff_captures = BTreeMap::new();
        #[cfg(feature = "m1")]
        if version >= 16 {
            for row in array(get(&value, "tariff_captures")?, MAX_ROWS)? {
                keys(row, &["reader", "term", "expected_fact", "mapping"])?;
                let principal = id(get(row, "reader")?)?;
                let term = id(get(row, "term")?)?;
                let expected = fpline_claim::LegalFactId::parse(text(get(row, "expected_fact")?)?)
                    .map_err(|_| bad("invalid tariff capture authority"))?;
                let mapping = crate::harvest_store::decode_source_input(get(row, "mapping")?)
                    .map_err(|_| bad("invalid tariff capture mapping"))?;
                if !readers.contains_key(&principal) || mapping.world != world
                    || tariff_captures.insert((principal, term), crate::tariff_capture::Input { expected, mapping }).is_some()
                { return Err(bad("duplicate or unbound tariff capture")); }
            }
        }
        #[cfg(not(feature = "m1"))]
        if version >= 17 && !array(get(&value, "tariff_captures")?, MAX_ROWS)?.is_empty() {
            return Err(bad("tariff captures require an M1 build"));
        }
        let mut census_panels = Vec::new();
        if has_census_panels {
            for row in array(get(&value, "page520_panels")?, 64)? {
                keys(row, &["reader", "captures"])?;
                let reader = readers.get(&id(get(row, "reader")?)?)
                    .ok_or_else(|| bad("Page 520 panel references an unconfigured reader"))?;
                census_panels.push(crate::census_capture::Page520KnownAnswer::from_handles(
                    reader.scope.clone(), get(row, "captures")?,
                ).map_err(|_| bad("invalid Page 520 panel capture handles"))?);
            }
        }
        let mut rev_cos_inputs = Vec::new();
        if has_rev_cos_inputs {
            for declaration in array(get(&value, "rev_cos_inputs")?, 256)? {
                let bytes = json::encode(declaration)
                    .map_err(|_| bad("revenue/COS declaration exceeds its encoding bound"))?;
                rev_cos_inputs.push(decode_rev_cos_input(&bytes)
                    .map_err(|_| bad("invalid canonical revenue/COS declaration"))?);
            }
        }
        let mut ceiling_inputs = Vec::new();
        if has_ceiling_inputs {
            for declaration in array(get(&value, "ceiling_inputs")?, 256)? {
                let bytes = json::encode(declaration)
                    .map_err(|_| bad("ceiling declaration exceeds its encoding bound"))?;
                ceiling_inputs.push(decode_ceiling_input(&bytes)
                    .map_err(|_| bad("invalid canonical ceiling declaration"))?);
            }
        }
        let mut workpaper_inputs = Vec::new();
        if has_workpaper_inputs {
            for row in array(get(&value, "workpaper_inputs")?, 128)? {
                keys(row, &["reader", "oracle", "captures"])?;
                let reader = readers.get(&id(get(row, "reader")?)?)
                    .ok_or_else(|| bad("RM26-6 workpaper references an unconfigured reader"))?;
                let review = match text(get(row, "oracle")?)? {
                    "nopr" => fpline_ratebase::comparison::Workpaper::Nopr,
                    "final" => fpline_ratebase::comparison::Workpaper::Final,
                    _ => return Err(bad("RM26-6 oracle must select nopr or final")),
                };
                workpaper_inputs.push(crate::workpaper_capture::WorkpaperKnownAnswer::from_handles(
                    reader.scope.clone(), review, get(row, "captures")?,
                ).map_err(|_| bad("invalid RM26-6 workpaper capture handles"))?);
            }
        }
        let mut notice_inputs = Vec::new();
        if has_notice_inputs {
            for declaration in array(get(&value, "notice_inputs")?, MAX_READERS)? {
                let bytes = json::encode(declaration)
                    .map_err(|_| bad("notice declaration exceeds its encoding bound"))?;
                notice_inputs.push(decode_notice_input(&bytes)
                    .map_err(|_| bad("invalid canonical notice declaration"))?);
            }
        }
        let mut index_known_answers = Vec::new();
        if has_index_known_answers {
            for row in array(get(&value, "index_known_answers")?, 128)? {
                keys(row, &["reader", "index_year", "captures"])?;
                let reader = readers.get(&id(get(row, "reader")?)?)
                    .ok_or_else(|| bad("annual index comparison references an unconfigured reader"))?;
                let index_year = i32::try_from(integer(get(row, "index_year")?)?)
                    .map_err(|_| bad("invalid annual index comparison year"))?;
                index_known_answers.push(crate::index_capture::IndexKnownAnswer::from_handles(
                    reader.scope.clone(), index_year, get(row, "captures")?,
                ).map_err(|_| bad("invalid annual index comparison capture handles"))?);
            }
        }
        let mut notice_history_known_answers = Vec::new();
        if has_notice_history {
            for row in array(get(&value, "notice_history_known_answers")?, 128)? {
                keys(row, &["reader", "captures"])?;
                let reader = readers.get(&id(get(row, "reader")?)?)
                    .ok_or_else(|| bad("historical notice comparison references an unconfigured reader"))?;
                notice_history_known_answers.push(crate::notice_history_capture::NoticeHistoryKnownAnswer::from_handles(
                    reader.scope.clone(), get(row, "captures")?,
                ).map_err(|_| bad("invalid historical notice comparison capture handles"))?);
            }
        }
        let forecast_filing_sources = if has_forecast_sources {
            forecast::load(get(&value, "forecast_filing_sources")?, &readers, &registry.registry,
                version)?
        } else {
            Vec::new()
        };
        let forecast_wngsr_sources = if has_wngsr_sources {
            wngsr::load(get(&value, "forecast_wngsr_sources")?, &readers)?
        } else {
            Vec::new()
        };
        let policy_epoch = policy.epoch();
        let policy_digest = policy.digest();
        // Bind the full owner authority selection, including which authenticated
        // reader may act in an original-decider scope and which retained mapping
        // it may use. Object order and whitespace are immaterial; array order is
        // explicit. Bases have their own epoch/digest fence.
        let authorization = JsonValue::Object(["schema", "world", "policy", "readers", "page700_mappings"]
            .into_iter().chain(has_return_mappings.then_some("return_mappings"))
            .chain(has_cross_schedule_inputs.then_some("cross_schedule_inputs"))
            .chain(has_keystone_inputs.then_some("keystone_inputs"))
            .chain(has_pct_inputs.then_some("pct_inputs"))
            .chain(has_census_panels.then_some("page520_panels"))
            .chain(has_rev_cos_inputs.then_some("rev_cos_inputs"))
            .chain(has_ceiling_inputs.then_some("ceiling_inputs"))
            .chain(has_workpaper_inputs.then_some("workpaper_inputs"))
            .chain(has_notice_inputs.then_some("notice_inputs"))
            .chain(has_index_known_answers.then_some("index_known_answers"))
            .chain(has_notice_history.then_some("notice_history_known_answers"))
            .chain(has_forecast_sources.then_some("forecast_filing_sources"))
            .chain((version >= 16).then_some("tariff_captures"))
            .chain(has_wngsr_sources.then_some("forecast_wngsr_sources"))
            .map(|key| Ok((key.to_owned(), get(&value, key)?.clone())))
            .collect::<Result<BTreeMap<_, _>>>()?);
        let authorization_digest = hash(&json::encode(&authorization)
            .map_err(|_| bad("authorization configuration exceeds its encoding bound"))?);
        let reads = FilingReadConfig::new(registry.registry, policy, readers)
            .map_err(bad)?.with_page700_mappings(mappings).map_err(bad)?
            .with_return_mappings(return_mappings).map_err(bad)?
            .with_cross_schedule_inputs(cross_schedule_inputs).map_err(bad)?
            .with_keystone_inputs(keystone_inputs).map_err(bad)?
            .with_pct_inputs(pct_inputs).map_err(bad)?
            .with_page520_panels(census_panels).map_err(bad)?
            .with_rev_cos_inputs(rev_cos_inputs).map_err(bad)?
            .with_ceiling_inputs(ceiling_inputs).map_err(bad)?
            .with_workpaper_inputs(workpaper_inputs).map_err(bad)?
            .with_notice_inputs(notice_inputs).map_err(bad)?
            .with_index_known_answers(index_known_answers).map_err(bad)?
            .with_notice_history_known_answers(notice_history_known_answers).map_err(bad)?
            .with_forecast_filing_sources(forecast_filing_sources).map_err(bad)?
            .with_forecast_wngsr_sources(forecast_wngsr_sources).map_err(bad)?;
        #[cfg(feature = "m1")]
        let reads = {
            let mut reads = reads;
            reads.tariff_captures = tariff_captures;
            reads
        };
        Ok(Self { world, policy_epoch, policy_digest, authorization_digest,
            bases_epoch: registry.epoch, bases_digest: registry.bases_digest,
            registry_digest: registry.digest, reads })
    }

    pub fn world(&self) -> &WorldId { &self.world }
    pub const fn policy_epoch(&self) -> u64 { self.policy_epoch }
    pub const fn policy_digest(&self) -> Digest { self.policy_digest }
    /// Complete authority binding for same-policy-epoch restart fencing. This
    /// also binds reader scopes, source uses, durable mapping selectors and
    /// complete cross-schedule, Keystone, PCT, census, revenue/COS, ceiling and
    /// fixed workpaper and annual notice declarations, plus annual movement/PCT
    /// comparison captures and historical notice rosters, including original
    /// cuts and source pins, plus frozen forecast source selectors.
    pub const fn authorization_digest(&self) -> Digest { self.authorization_digest }
    pub const fn bases_epoch(&self) -> u64 { self.bases_epoch }
    pub const fn bases_digest(&self) -> Digest { self.bases_digest }
    /// Binds both the canonical bases artifact and explicit unit assignments.
    /// A quantity's persisted kind/basis alone does not identify its unit.
    pub const fn registry_digest(&self) -> Digest { self.registry_digest }
    /// Exact declared quantity bases, including their complete source citation.
    /// Owners constructing cross-schedule declarations must use these rows:
    /// a shared basis name alone cannot establish an identical interpretation.
    /// Reading this registry grants no source rights or filing authority.
    pub fn quantity_registry(&self) -> &fpline_units::Registry { self.reads.registry() }

    /// Source policy coordinates the owner can freeze before outcome publication.
    /// This is a local configuration manifest. It opens no source bytes, installs
    /// no authority and supplies neither a timing receipt nor a verified outcome.
    pub fn forecast_filing_manifest(&self) -> JsonValue {
        let selectors = self.reads.forecast_filing_sources();
        let extended = selectors.iter().any(|source| source.target.is_some());
        let mut sources: Vec<JsonValue> = selectors.iter().map(|source| {
            let mut row = BTreeMap::from([
                ("question_id".into(), JsonValue::string(&source.question_id)),
                ("respondent_id".into(), JsonValue::string(source.respondent_id.as_str())),
                ("target_start_unix_secs".into(), JsonValue::Number(source.target_start_unix_secs.to_string())),
                ("target_end_unix_secs".into(), JsonValue::Number(source.target_end_unix_secs.to_string())),
                ("source_locator".into(), JsonValue::string(&source.source_locator)),
                ("source_policy".into(), JsonValue::string(source.source_policy_digest().to_hex())),
                ("first_disclosure_search".into(), JsonValue::string(crate::forecast_filing::FILING_FORECAST_DISCLOSURE_SEARCH)),
                ("vintage".into(), JsonValue::string("first_published")),
                ("quantity".into(), JsonValue::string(source.measure().quantity())),
                ("unit".into(), JsonValue::string(source.measure().unit())),
            ]);
            if extended {
                row.insert("target".into(), source.calendar_card().unwrap_or(JsonValue::Null));
                // The private manifest can be passed to forecast register
                // without retyping or inferring any policy coordinates.
                let policy = source.target.as_ref().map(|target| {
                    let rule = source.resolution_rule(target.information_cutoff_unix_secs, target.time_policy);
                    crate::domain_verbs::forecast_policy::resolution_view(&rule)
                });
                row.insert("resolution_policy".into(), policy.unwrap_or(JsonValue::Null));
            }
            JsonValue::Object(row)
        }).collect();
        for source in self.reads.forecast_wngsr_sources() {
            let mut row = BTreeMap::from([
                ("question_id".into(), JsonValue::string(&source.question_id)),
                ("respondent_id".into(), JsonValue::string(source.respondent_id())),
                ("target_start_unix_secs".into(), JsonValue::Number(source.target_start_unix_secs.to_string())),
                ("target_end_unix_secs".into(), JsonValue::Number(source.target_end_unix_secs.to_string())),
                ("source_locator".into(), JsonValue::string(&source.source_locator)),
                ("source_policy".into(), JsonValue::string(source.source_policy_digest().to_hex())),
                ("first_disclosure_search".into(), JsonValue::string(crate::forecast_wngsr::WNGSR_FORECAST_DISCLOSURE_SEARCH)),
                ("vintage".into(), JsonValue::string("first_published")),
                ("quantity".into(), JsonValue::string(crate::forecast_wngsr::WNGSR_FORECAST_QUANTITY)),
                ("unit".into(), JsonValue::string(crate::forecast_wngsr::WNGSR_FORECAST_UNIT)),
                ("region".into(), JsonValue::string(crate::forecast_wngsr::wngsr_region_name(source.region))),
                ("previous_week_ending".into(), JsonValue::string(source.previous_week_ending.to_string())),
                ("week_ending".into(), JsonValue::string(source.week_ending.to_string())),
                ("parser".into(), JsonValue::string(source.parser.to_hex())),
                ("calendar_policy".into(), JsonValue::string(source.calendar_policy.to_hex())),
                ("disclosure_policy".into(), JsonValue::string(source.disclosure_policy.to_hex())),
            ]);
            if extended {
                // Weekly rows have no filing calendar card. Keep one row shape.
                row.insert("target".into(), JsonValue::Null);
                row.insert("resolution_policy".into(), JsonValue::Null);
            }
            sources.push(JsonValue::Object(row));
        }
        // Filing-only deployments retain their exact manifest shape. The
        // generic name is emitted only when a weekly source is configured.
        let schema = match (self.reads.forecast_wngsr_sources().is_empty(), extended) {
            (true, false) => "fpline.filing-forecast-policies/1",
            (true, true) => "fpline.filing-forecast-policies/2",
            (false, false) => "fpline.forecast-source-policies/1",
            (false, true) => "fpline.forecast-source-policies/2",
        };
        JsonValue::Object(BTreeMap::from([
            ("schema".into(), JsonValue::string(schema)),
            ("world".into(), JsonValue::string(self.world.to_string())),
            ("authorization_digest".into(), JsonValue::string(self.authorization_digest.to_hex())),
            ("sources".into(), JsonValue::Array(sources)),
        ]))
    }

    pub fn into_read_config(self) -> FilingReadConfig { self.reads }
}

fn bad(message: &'static str) -> FilingConfigError { FilingConfigError(message) }
fn keys(value: &JsonValue, expected: &[&str]) -> Result<()> {
    let JsonValue::Object(values) = value else { return Err(bad("configuration field must be an object")); };
    if values.len() != expected.len() || !expected.iter().all(|key| values.contains_key(*key)) {
        return Err(bad("configuration object has missing or unknown fields"));
    }
    Ok(())
}
fn get<'a>(value: &'a JsonValue, key: &str) -> Result<&'a JsonValue> {
    value.get(key).ok_or_else(|| bad("missing configuration field"))
}
fn text(value: &JsonValue) -> Result<&str> {
    value.as_str().filter(|value| value.len() <= 8192)
        .ok_or_else(|| bad("configuration field must be bounded text"))
}
fn array(value: &JsonValue, maximum: usize) -> Result<&[JsonValue]> {
    match value {
        JsonValue::Array(values) if values.len() <= maximum => Ok(values),
        _ => Err(bad("configuration field must be a bounded array")),
    }
}
fn unsigned(value: &JsonValue) -> Result<u64> {
    let JsonValue::Number(raw) = value else { return Err(bad("configuration field must be an unsigned integer")); };
    let parsed = raw.parse::<u64>().map_err(|_| bad("invalid unsigned configuration integer"))?;
    if parsed.to_string() != *raw { return Err(bad("noncanonical unsigned configuration integer")); }
    Ok(parsed)
}
fn integer(value: &JsonValue) -> Result<i64> {
    let JsonValue::Number(raw) = value else { return Err(bad("configuration field must be an integer")); };
    let parsed = raw.parse::<i64>().map_err(|_| bad("invalid configuration integer"))?;
    if parsed.to_string() != *raw { return Err(bad("noncanonical configuration integer")); }
    Ok(parsed)
}
fn id(value: &JsonValue) -> Result<ScopeId> {
    ScopeId::parse(text(value)?).map_err(|_| bad("invalid configuration scope identity"))
}
fn digest(value: &JsonValue) -> Result<Digest> {
    let parsed = Digest::parse_hex(text(value)?).map_err(|_| bad("invalid configuration digest"))?;
    if parsed == Digest::from_bytes([0; 32]) { return Err(bad("configuration digest must be nonzero")); }
    Ok(parsed)
}
fn world(value: &JsonValue) -> Result<WorldId> {
    WorldId::parse(text(value)?).map_err(|_| bad("invalid configuration world"))
}
fn matching_world(value: &JsonValue, expected: &WorldId) -> Result<WorldId> {
    let parsed = world(value)?;
    if &parsed != expected { return Err(bad("configuration contains a foreign world")); }
    Ok(parsed)
}
fn set<T: Ord>(value: &JsonValue, maximum: usize, decode: impl Fn(&JsonValue) -> Result<T>) -> Result<BTreeSet<T>> {
    let mut set = BTreeSet::new();
    for item in array(value, maximum)? {
        if !set.insert(decode(item)?) { return Err(bad("configuration set contains a duplicate")); }
    }
    Ok(set)
}
fn scope(value: &JsonValue, world: &WorldId) -> Result<FilingDecisionScope> {
    keys(value, &["world", "context", "principal", "observation_policy"])?;
    Ok(FilingDecisionScope {
        world: matching_world(get(value, "world")?, world)?,
        context: id(get(value, "context")?)?,
        principal: id(get(value, "principal")?)?,
        observation_policy: digest(get(value, "observation_policy")?)?,
    })
}
