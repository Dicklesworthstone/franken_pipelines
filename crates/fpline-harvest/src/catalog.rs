use crate::{
    AccessBarrier, AccessObservation, AcquisitionAction, CatalogPin, EndpointTarget, HarvestError,
    SourceOperation, SourcePolicy, SourcePolicySpec, SourceRefusal, SourceRequest,
    SourceRequestSpec, SourceRoute, SourceState, url::Url,
};
use fpline_claim::{
    ClaimError, DisclosureForm, DisclosurePolicy, DisclosureUse, DisclosureVenue, Label, Projected,
    Recipient, RightsGrant, RightsManifest, ScopeId, SourceRights, SourceUse, ViewContext,
    ViewerContext,
};
use fpline_core::{Digest, WorldId, hash::hash};
use fpline_registry::{AccessTerms, Registry, RegistryKind, Rows, SourceCard};
use fpline_time::{CivilDate, Instant, TimeInterval};
use std::collections::{BTreeMap, BTreeSet};

/// One endpoint disposition inside a dry-run `LinkCheckPlan` (`survey.source.check --link-check`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DryRunLinkEntry {
    pub target: &'static str,
    pub endpoint: String,
    pub attempt: bool,
    pub admission_fingerprint: Option<Digest>,
    pub refusal_code: Option<u16>,
    pub refusal_title: Option<String>,
}

/// Structured result of a zero-network `LinkCheckPlan` dry-run (`BD-049` / `fpline-harvest::link_plan`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DryRunLinkCheckResult {
    Planned {
        source_key: String,
        catalog_digest: Digest,
        terms_digest: Digest,
        plan_fingerprint: Digest,
        entries: Vec<DryRunLinkEntry>,
    },
    Refused {
        code: u16,
        title: String,
        exit_code: u8,
        detail: String,
        owner_ruling_refs: Vec<String>,
        catalog_digest: Digest,
    },
}

/// Structured result of a §47.3 dry-run source admission check (`survey.source.check`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DryRunCheckResult {
    Admitted {
        source_key: String,
        endpoint: String,
        catalog_digest: Digest,
        terms_digest: Digest,
        admission_fingerprint: Digest,
    },
    Refused {
        code: u16,
        title: String,
        exit_code: u8,
        detail: String,
        owner_ruling_refs: Vec<String>,
        catalog_digest: Digest,
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BoundSource {
    pub(crate) catalog: CatalogPin,
    pub(crate) source_key: String,
    pub(crate) artifact_scope: String,
    pub(crate) rights: SourceRights,
}
impl BoundSource {
    pub fn catalog(&self) -> CatalogPin { self.catalog }
    pub fn source_key(&self) -> &str { &self.source_key }
    pub fn artifact_scope(&self) -> &str { &self.artifact_scope }
    pub fn rights(&self) -> SourceRights { self.rights }
}

#[derive(Clone)]
pub(crate) struct Entry {
    pub card: SourceCard,
    pub terms: AccessTerms,
    pub terms_digest: Digest,
    pub origin: String,
    pub disallow: Vec<String>,
}

/// A typed view of the actual BD-017 SourceSchema registry. Its immutable pin
/// covers every original field, including fields not used in one predicate.
#[derive(Clone)]
pub struct SourceCatalog {
    pub(crate) pin: CatalogPin,
    pub(crate) sources: BTreeMap<String, Entry>,
}
impl std::fmt::Debug for SourceCatalog {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("SourceCatalog").field("pin", &self.pin)
            .field("source_count", &self.sources.len()).finish()
    }
}
/// Embedded canonical §46 `registries/sources.toml` catalog (`BD-049`).
pub const EMBEDDED_SOURCES_TOML: &str = include_str!("../../../registries/sources.toml");

// The BD-049 notice documents missing captures. Its digest must never back
// an active policy, even if a later registry asserts validity or grants.
const PENDING_NOTICE_SHA256: &str = "d3e53a655ff43b71f6de668f1a30f473a7f02a0979ce6047865bf5e919d0628a";

impl SourceCatalog {
    pub fn embedded() -> Result<Self, HarvestError> {
        Self::load(EMBEDDED_SOURCES_TOML)
    }

    pub fn load(text: &str) -> Result<Self, HarvestError> {
        Self::from_registry(Registry::load("sources", text)?)
    }

    pub fn from_registry(registry: Registry) -> Result<Self, HarvestError> {
        if registry.kind() != RegistryKind::SourceSchema {
            return Err(HarvestError::invalid("registry", "expected the source_schema registry"));
        }
        let Rows::SourceSchema { sources, access_terms } = registry.rows() else {
            return Err(HarvestError::invalid("registry", "missing source_schema rows"));
        };
        if sources.len() > crate::MAX_CATALOG_SOURCES || access_terms.len() > crate::MAX_CATALOG_SOURCES {
            return Err(HarvestError::invalid("registry", "bounded catalogue size exceeded"));
        }
        let terms: BTreeMap<_, _> = access_terms.iter().map(|row| (row.id.as_str(), row)).collect();
        let mut entries = BTreeMap::new();
        for card in sources {
            let row = terms.get(card.access_terms.as_str()).ok_or(SourceRefusal::TermsUnresolved)?;
            if let Some(dataset) = card.source_key.strip_prefix("ferc.data_api.") {
                // An otherwise well-formed registry can swap two siblings' terms
                // or point the card at the parent's parameterized route.
                if dataset.is_empty() || !dataset.bytes().all(|b| b.is_ascii_digit())
                    || (dataset.len() > 1 && dataset.starts_with('0'))
                    || card.url_template != format!("https://api.data.ferc.gov/v1/dataset/{dataset}/details")
                    || row.artifact_scope != format!("ferc/data_api/{dataset}")
                    || card.access != fpline_registry::SourceAccess::Keyed
                    || row.key_requirement != fpline_registry::KeyRequirement::Required
                    || row.access_method != fpline_registry::AccessMethod::AuthenticatedApi
                    || !row.owner_ruling_refs.iter().any(|id| id == "OPEN-008")
                {
                    return Err(SourceRefusal::TermsUnresolved.into());
                }
            }
            if matches!(card.source_key.as_str(),
                "phmsa.files.opid_list" | "phmsa.files.npms_county_mileage" | "eia.files.ngqs_176")
            {
                let route_ok = if card.source_key == "phmsa.files.opid_list" {
                    row.access_method == fpline_registry::AccessMethod::ManualImport
                        && row.automated_access == fpline_registry::AutomatedAccess::Prohibited
                } else {
                    matches!(row.access_method, fpline_registry::AccessMethod::HttpGet
                        | fpline_registry::AccessMethod::PublicDownload)
                };
                if !route_ok || row.artifact_scope != card.source_key.replace('.', "/")
                    || card.access != fpline_registry::SourceAccess::PublicKeyless
                    || row.key_requirement != fpline_registry::KeyRequirement::None
                    || !card.parser_ids.iter().any(|p| p == "fpline.identity-sources")
                {
                    return Err(SourceRefusal::TermsUnresolved.into());
                }
            }
            if (row.valid || !row.grants.is_empty())
                && [row.licence_sha256.as_str(), row.terms_sha256.as_str(), row.robots.sha256.as_str()]
                    .contains(&PENDING_NOTICE_SHA256)
            {
                return Err(SourceRefusal::TermsUnresolved.into());
            }
            let origin = crate::url::template_origin(&card.url_template)?;
            Url::parse(&row.terms_url)?;
            scope(&row.artifact_scope)?;
            if row.grants.len() > crate::MAX_PERMISSION_ROWS_PER_SOURCE
                || row.robots.disallow.len() > crate::MAX_ROBOTS_RULES
                || !crate::robots::client_valid(&row.robots.agent)
            {
                return Err(HarvestError::invalid("terms", "bounded grants, robots rules or product token invalid"));
            }
            for text in [&row.rights_holder, &row.id, &card.publisher, &card.content, &card.granularity, &card.tag] {
                crate::bounded(text, "catalogue")?;
            }
            if row.attribution.len() > 1_024 || row.attribution.chars().any(char::is_control) {
                return Err(HarvestError::invalid("attribution", "oversized or control-bearing attribution"));
            }
            for grant in &row.grants {
                scope(&grant.scope)?;
                if grant.conditions.len() > 64 { return Err(HarvestError::invalid("conditions", "too many conditions")); }
                for condition in &grant.conditions { crate::bounded(condition, "condition")?; }
                instant(grant.expires_at.as_str())?;
            }
            instant(row.robots.fetched_at.as_str())?;
            date(card.last_verified.as_str())?;
            let disallow = row.robots.disallow.iter().map(|rule| crate::robots::normalize_rule(rule))
                .collect::<Result<Vec<_>, _>>()?;
            let terms_digest = crate::identity::terms(row)?;
            entries.insert(card.source_key.clone(), Entry {
                card: card.clone(), terms: (**row).clone(), terms_digest, origin, disallow,
            });
        }
        Ok(Self { pin: CatalogPin { epoch: registry.epoch(), digest: registry.digest() }, sources: entries })
    }

    pub fn pin(&self) -> CatalogPin { self.pin }
    pub fn cards(&self) -> impl Iterator<Item = &SourceCard> { self.sources.values().map(|entry| &entry.card) }
    pub fn source(&self, key: &str) -> Option<&SourceCard> { self.sources.get(key).map(|entry| &entry.card) }
    pub fn terms(&self, key: &str) -> Option<&AccessTerms> { self.sources.get(key).map(|entry| &entry.terms) }
    pub fn terms_digest(&self, key: &str) -> Option<Digest> { self.sources.get(key).map(|entry| entry.terms_digest) }

    /// Execute a zero-network §47.3 dry-run admission check for `source_key` against this
    /// pinned catalogue under an honest fail-closed `SourcePolicy` (zero forged grants or rulings).
    pub fn dry_run_check(
        &self,
        world: &WorldId,
        source_key: &str,
        parameters: &BTreeMap<String, String>,
        at: Instant,
    ) -> Result<DryRunCheckResult, HarvestError> {
        let Some(entry) = self.sources.get(source_key) else {
            return Ok(DryRunCheckResult::Refused {
                code: SourceRefusal::NoSourceCard.number(),
                title: SourceRefusal::NoSourceCard.title().to_owned(),
                exit_code: SourceRefusal::NoSourceCard.exit_code(),
                detail: format!("no SourceCard for `{source_key}` in registries/sources.toml"),
                owner_ruling_refs: Vec::new(),
                catalog_digest: self.pin.digest,
            });
        };
        let owner_refs = entry.terms.owner_ruling_refs.clone();
        // Validate URL template expansion first so missing placeholders report a crisp usage error.
        let expanded = match crate::url::expand(&entry.card.url_template, parameters) {
            Ok(u) => u,
            Err(err) => {
                return Ok(DryRunCheckResult::Refused {
                    code: 201,
                    title: "InvalidTemplateParameter".to_owned(),
                    exit_code: 2,
                    detail: err.to_string(),
                    owner_ruling_refs: owner_refs,
                    catalog_digest: self.pin.digest,
                });
            }
        };
        if let Err(detail) = check_pudl_pin_params(source_key, parameters, expanded.text.as_str()) {
            return Ok(DryRunCheckResult::Refused {
                code: 201,
                title: "UnpinnedRelease".to_owned(),
                exit_code: 2,
                detail,
                owner_ruling_refs: owner_refs,
                catalog_digest: self.pin.digest,
            });
        }
        let sid = |s: &str| ScopeId::parse(s).map_err(HarvestError::from);
        let mut states = Vec::with_capacity(self.sources.len());
        for card in self.cards() {
            let route = if card.source_key == "ebb.ioc" {
                SourceRoute::CustomerIndex {
                    operator: sid("operator")?,
                    dataset: sid("ioc")?,
                }
            } else if card.source_key.starts_with("ebb.") {
                SourceRoute::EbbArchive {
                    operator: sid("operator")?,
                    dataset: sid("archive")?,
                }
            } else if card.source_key == "sec.edgar" {
                SourceRoute::SecEdgar
            } else {
                SourceRoute::Standard
            };
            states.push(SourceState {
                source_key: card.source_key.clone(),
                route,
                label: Label::public(),
                reading: None,
                current: None,
                access: AccessObservation {
                    state: AccessBarrier::NoneObserved,
                    observed_at: at,
                    receipt: hash(card.source_key.as_bytes()),
                },
                cease: None,
                key: None,
                contact: None,
            });
        }
        let policy = SourcePolicy::from_admitted(
            self,
            SourcePolicySpec {
                epoch: self.pin.epoch,
                catalog: self.pin,
                states,
                permissions: Vec::new(),
                owner_decisions: Vec::new(),
            },
        )?;
        let disclosure = DisclosurePolicy::new(1, vec![(world.clone(), Label::public())], vec![], vec![])?;
        let viewer = ViewerContext::from_resolved(
            world.clone(),
            Recipient::Principal(sid("harvester")?),
            sid("analysis")?,
            at,
        );
        let bound = self.bind_source(source_key, &entry.terms.artifact_scope, hash(source_key.as_bytes()))?;
        let rights = RightsManifest::new([bound.rights()])?;
        let usage = DisclosureUse {
            venue: DisclosureVenue::Internal(sid("research")?),
            form: DisclosureForm::Artifact,
            sources: BTreeMap::from([(
                bound.rights(),
                SourceUse {
                    fields: BTreeSet::from([sid("raw")?]),
                    byte_objects: BTreeSet::from([bound.rights().source]),
                    reconstruction_inputs: BTreeSet::from([hash(b"dry_run_check")]),
                    conditions: BTreeMap::new(),
                },
            )]),
        };
        let req = SourceRequest::new(SourceRequestSpec {
            world: world.clone(),
            primary: bound,
            inputs: Vec::new(),
            material_rights: rights,
            sender: Label::public(),
            operation: SourceOperation::Acquire,
            action: Some(AcquisitionAction::Fetch),
            target: EndpointTarget::Data,
            parameters: parameters.clone(),
            credential: None,
            output_licence: None,
        })?;
        let ctx = ViewContext { policy: &disclosure, viewer: &viewer, usage: &usage };
        match self.admit(&req, &policy, &ctx) {
            Ok(Projected::Visible(Ok(admitted))) => Ok(DryRunCheckResult::Admitted {
                source_key: source_key.to_owned(),
                endpoint: admitted.view_ref().data.endpoint.clone(),
                catalog_digest: self.pin.digest,
                terms_digest: entry.terms_digest,
                admission_fingerprint: admitted.view_ref().fingerprint,
            }),
            Ok(Projected::Visible(Err(HarvestError::Refused(r)))) => Ok(DryRunCheckResult::Refused {
                code: r.number(),
                title: r.title().to_owned(),
                exit_code: r.exit_code(),
                detail: format!(
                    "dry-run admission refused for `{source_key}` (valid={}, grants={}): {}",
                    entry.terms.valid,
                    entry.terms.grants.len(),
                    r.title()
                ),
                owner_ruling_refs: owner_refs,
                catalog_digest: self.pin.digest,
            }),
            Ok(Projected::Visible(Err(other))) => Ok(DryRunCheckResult::Refused {
                code: other.refusal_code().unwrap_or(201),
                title: "AdmissionInvalid".to_owned(),
                exit_code: 2,
                detail: other.to_string(),
                owner_ruling_refs: owner_refs,
                catalog_digest: self.pin.digest,
            }),
            Err(ClaimError::Refused(r)) => Ok(DryRunCheckResult::Refused {
                code: r.code.number(),
                title: r.code.title().to_owned(),
                exit_code: 7,
                detail: format!(
                    "dry-run admission refused by {} for `{source_key}` (valid={}, grants={}): {}",
                    r.rule,
                    entry.terms.valid,
                    entry.terms.grants.len(),
                    r.reason
                ),
                owner_ruling_refs: owner_refs,
                catalog_digest: self.pin.digest,
            }),
            Err(other) => Err(HarvestError::Claim(other)),
            Ok(Projected::NotFound | Projected::Redacted { .. }) => Ok(DryRunCheckResult::Refused {
                code: SourceRefusal::TermsUnresolved.number(),
                title: SourceRefusal::TermsUnresolved.title().to_owned(),
                exit_code: SourceRefusal::TermsUnresolved.exit_code(),
                detail: format!("source `{source_key}` unresolvable or redacted under fail-closed policy"),
                owner_ruling_refs: owner_refs,
                catalog_digest: self.pin.digest,
            }),
        }
    }

    /// Execute a zero-network `SourceCatalog::link_check_plan` + `LinkCheckPlan::project`
    /// check over `[Data, Terms, Robots]` under an honest fail-closed `SourcePolicy`.
    pub fn dry_run_link_check(
        &self,
        world: &WorldId,
        source_key: &str,
        parameters: &BTreeMap<String, String>,
        at: Instant,
    ) -> Result<DryRunLinkCheckResult, HarvestError> {
        let Some(entry) = self.sources.get(source_key) else {
            return Ok(DryRunLinkCheckResult::Refused {
                code: SourceRefusal::NoSourceCard.number(),
                title: SourceRefusal::NoSourceCard.title().to_owned(),
                exit_code: SourceRefusal::NoSourceCard.exit_code(),
                detail: format!("no SourceCard for `{source_key}` in registries/sources.toml"),
                owner_ruling_refs: Vec::new(),
                catalog_digest: self.pin.digest,
            });
        };
        let owner_refs = entry.terms.owner_ruling_refs.clone();
        let expanded = match crate::url::expand(&entry.card.url_template, parameters) {
            Ok(u) => u,
            Err(err) => {
                return Ok(DryRunLinkCheckResult::Refused {
                    code: 201,
                    title: "InvalidTemplateParameter".to_owned(),
                    exit_code: 2,
                    detail: err.to_string(),
                    owner_ruling_refs: owner_refs,
                    catalog_digest: self.pin.digest,
                });
            }
        };
        if let Err(detail) = check_pudl_pin_params(source_key, parameters, expanded.text.as_str()) {
            return Ok(DryRunLinkCheckResult::Refused {
                code: 201,
                title: "UnpinnedRelease".to_owned(),
                exit_code: 2,
                detail,
                owner_ruling_refs: owner_refs,
                catalog_digest: self.pin.digest,
            });
        }
        let sid = |s: &str| ScopeId::parse(s).map_err(HarvestError::from);
        let mut states = Vec::with_capacity(self.sources.len());
        for card in self.cards() {
            let route = if card.source_key == "ebb.ioc" {
                SourceRoute::CustomerIndex { operator: sid("operator")?, dataset: sid("ioc")? }
            } else if card.source_key.starts_with("ebb.") {
                SourceRoute::EbbArchive { operator: sid("operator")?, dataset: sid("archive")? }
            } else if card.source_key == "sec.edgar" {
                SourceRoute::SecEdgar
            } else {
                SourceRoute::Standard
            };
            states.push(SourceState {
                source_key: card.source_key.clone(),
                route,
                label: Label::public(),
                reading: None,
                current: None,
                access: AccessObservation {
                    state: AccessBarrier::NoneObserved,
                    observed_at: at,
                    receipt: hash(card.source_key.as_bytes()),
                },
                cease: None,
                key: None,
                contact: None,
            });
        }
        let policy = SourcePolicy::from_admitted(
            self,
            SourcePolicySpec {
                epoch: self.pin.epoch,
                catalog: self.pin,
                states,
                permissions: Vec::new(),
                owner_decisions: Vec::new(),
            },
        )?;
        let viewer = ViewerContext::from_resolved(
            world.clone(),
            Recipient::Principal(sid("harvester")?),
            sid("analysis")?,
            at,
        );
        let bound = self.bind_source(source_key, &entry.terms.artifact_scope, hash(source_key.as_bytes()))?;
        let rights = RightsManifest::new([bound.rights()])?;
        let validity = TimeInterval::new(
            at.checked_add_seconds(-60).map_err(|_| HarvestError::invalid("link_check_window", "timestamp underflow"))?,
            at.checked_add_seconds(60).map_err(|_| HarvestError::invalid("link_check_window", "timestamp overflow"))?,
        ).map_err(|_| HarvestError::invalid("link_check_window", "invalid validity interval"))?;
        // Grant internal dry-run plan-inspection rights to the `harvester` viewer ONLY so
        // `link_check_plan` executes its fail-closed `SourcePolicy` evaluation over [Data, Terms, Robots].
        // `SourcePolicy` itself carries zero permissions/readings, so uncaptured sources remain refused.
        let plan_view_grant = RightsGrant {
            id: sid("dryrun.linkcheck.plan")?,
            source: bound.rights(),
            world: world.clone(),
            recipients: BTreeSet::from([Recipient::Principal(sid("harvester")?)]),
            purposes: BTreeSet::from([sid("analysis")?]),
            venues: BTreeSet::from([DisclosureVenue::Internal(sid("research")?)]),
            forms: BTreeSet::from([DisclosureForm::Artifact]),
            fields: BTreeSet::from([sid("raw")?]),
            byte_objects: BTreeSet::from([bound.rights().source]),
            reconstruction_inputs: BTreeSet::from([hash(b"dry_run_link_check")]),
            required_conditions: BTreeSet::new(),
            validity,
        };
        let disclosure = DisclosurePolicy::new(
            1,
            vec![(world.clone(), Label::public())],
            vec![],
            vec![plan_view_grant],
        )?;
        let usage = DisclosureUse {
            venue: DisclosureVenue::Internal(sid("research")?),
            form: DisclosureForm::Artifact,
            sources: BTreeMap::from([(
                bound.rights(),
                SourceUse {
                    fields: BTreeSet::from([sid("raw")?]),
                    byte_objects: BTreeSet::from([bound.rights().source]),
                    reconstruction_inputs: BTreeSet::from([hash(b"dry_run_link_check")]),
                    conditions: BTreeMap::new(),
                },
            )]),
        };
        let req = SourceRequest::new(SourceRequestSpec {
            world: world.clone(),
            primary: bound,
            inputs: Vec::new(),
            material_rights: rights,
            sender: Label::public(),
            operation: SourceOperation::Acquire,
            action: Some(AcquisitionAction::LinkCheck),
            target: EndpointTarget::Data,
            parameters: parameters.clone(),
            credential: None,
            output_licence: None,
        })?;
        let ctx = ViewContext { policy: &disclosure, viewer: &viewer, usage: &usage };
        let plan = match self.link_check_plan(&req, &policy, &ctx) {
            Ok(Projected::Visible(Ok(p))) => p,
            Ok(Projected::Visible(Err(HarvestError::Refused(r)))) => {
                return Ok(DryRunLinkCheckResult::Refused {
                    code: r.number(),
                    title: r.title().to_owned(),
                    exit_code: r.exit_code(),
                    detail: format!("link_check_plan refused for `{source_key}`: {}", r.title()),
                    owner_ruling_refs: owner_refs,
                    catalog_digest: self.pin.digest,
                });
            }
            Ok(Projected::Visible(Err(other))) => {
                return Ok(DryRunLinkCheckResult::Refused {
                    code: other.refusal_code().unwrap_or(201),
                    title: "LinkPlanInvalid".to_owned(),
                    exit_code: 2,
                    detail: other.to_string(),
                    owner_ruling_refs: owner_refs,
                    catalog_digest: self.pin.digest,
                });
            }
            Err(ClaimError::Refused(r)) => {
                return Ok(DryRunLinkCheckResult::Refused {
                    code: r.code.number(),
                    title: r.code.title().to_owned(),
                    exit_code: 7,
                    detail: r.reason,
                    owner_ruling_refs: owner_refs,
                    catalog_digest: self.pin.digest,
                });
            }
            Err(other) => return Err(HarvestError::Claim(other)),
            Ok(Projected::NotFound | Projected::Redacted { .. }) => {
                return Ok(DryRunLinkCheckResult::Refused {
                    code: SourceRefusal::TermsUnresolved.number(),
                    title: SourceRefusal::TermsUnresolved.title().to_owned(),
                    exit_code: SourceRefusal::TermsUnresolved.exit_code(),
                    detail: format!("source `{source_key}` unresolvable or redacted for link_check_plan"),
                    owner_ruling_refs: owner_refs,
                    catalog_digest: self.pin.digest,
                });
            }
        };
        let view = match plan.project(self, &policy, &ctx) {
            Ok(Projected::Visible(Ok(v))) => v,
            Ok(Projected::Visible(Err(HarvestError::Refused(r)))) => {
                return Ok(DryRunLinkCheckResult::Refused {
                    code: r.number(),
                    title: r.title().to_owned(),
                    exit_code: r.exit_code(),
                    detail: format!("link_check_plan project refused: {}", r.title()),
                    owner_ruling_refs: owner_refs,
                    catalog_digest: self.pin.digest,
                });
            }
            Ok(Projected::Visible(Err(other))) => return Err(other),
            Err(other) => return Err(HarvestError::Claim(other)),
            Ok(Projected::NotFound | Projected::Redacted { .. }) => {
                return Ok(DryRunLinkCheckResult::Refused {
                    code: SourceRefusal::TermsUnresolved.number(),
                    title: SourceRefusal::TermsUnresolved.title().to_owned(),
                    exit_code: SourceRefusal::TermsUnresolved.exit_code(),
                    detail: format!("link_check_plan projection redacted for `{source_key}`"),
                    owner_ruling_refs: owner_refs,
                    catalog_digest: self.pin.digest,
                });
            }
        };
        let entries = view
            .entries
            .into_iter()
            .map(|e| {
                let target = match e.target {
                    EndpointTarget::Data => "data",
                    EndpointTarget::Terms => "terms",
                    EndpointTarget::Robots => "robots",
                };
                match e.disposition {
                    crate::LinkDisposition::Attempt { admission } => DryRunLinkEntry {
                        target,
                        endpoint: e.endpoint,
                        attempt: true,
                        admission_fingerprint: Some(admission.fingerprint),
                        refusal_code: None,
                        refusal_title: None,
                    },
                    crate::LinkDisposition::Unattempted { refusal } => DryRunLinkEntry {
                        target,
                        endpoint: e.endpoint,
                        attempt: false,
                        admission_fingerprint: None,
                        refusal_code: Some(refusal.number()),
                        refusal_title: Some(refusal.title().to_owned()),
                    },
                }
            })
            .collect();
        Ok(DryRunLinkCheckResult::Planned {
            source_key: source_key.to_owned(),
            catalog_digest: self.pin.digest,
            terms_digest: entry.terms_digest,
            plan_fingerprint: view.fingerprint,
            entries,
        })
    }

    /// Bind an already admitted material-source identity (or a declared
    /// acquisition artifact identity) to this exact source and terms version.
    /// This establishes no source authentication, capture, grant or owner act.
    pub fn bind_source(
        &self, key: &str, artifact_scope: &str, source: Digest,
    ) -> Result<BoundSource, HarvestError> {
        let entry = self.sources.get(key).ok_or(SourceRefusal::NoSourceCard)?;
        scope(artifact_scope)?;
        if !crate::nonzero(source) || !within(artifact_scope, &entry.terms.artifact_scope) {
            return Err(HarvestError::invalid("source", "nonzero identity and exact declared artifact scope are required"));
        }
        Ok(BoundSource { catalog: self.pin, source_key: key.to_owned(), artifact_scope: artifact_scope.to_owned(),
            rights: SourceRights { source, terms: entry.terms_digest } })
    }

    /// Exact condition identifiers used by the common RightsGrant/SourceUse
    /// boundary. The service supplies evidence of satisfaction; ids alone do
    /// not discharge attribution, notices or other duties.
    pub fn required_conditions(&self, key: &str, grant: usize) -> Result<BTreeMap<ScopeId, String>, HarvestError> {
        let entry = self.sources.get(key).ok_or(SourceRefusal::NoSourceCard)?;
        conditions(entry, grant)
    }

    pub(crate) fn bound_entry(&self, source: &BoundSource) -> Result<&Entry, HarvestError> {
        let entry = self.sources.get(&source.source_key).ok_or(SourceRefusal::NoSourceCard)?;
        if source.catalog != self.pin || source.rights.terms != entry.terms_digest
            || !within(&source.artifact_scope, &entry.terms.artifact_scope)
        { return Err(SourceRefusal::TermsUnresolved.into()); }
        Ok(entry)
    }

    pub(crate) fn endpoint(
        &self, source: &BoundSource, target: EndpointTarget, parameters: &BTreeMap<String, String>,
    ) -> Result<Url, HarvestError> {
        let entry = self.bound_entry(source)?;
        // Expand even for policy endpoints so an invalid data template or
        // undeclared parameter cannot acquire a different route via link-check.
        let data = crate::url::expand(&entry.card.url_template, parameters)?;
        match target {
            EndpointTarget::Data => Ok(data),
            EndpointTarget::Terms => Url::parse(&entry.terms.terms_url),
            EndpointTarget::Robots => Url::parse(&data.robots_url()),
        }
    }
}

fn check_pudl_pin_params(
    source_key: &str,
    parameters: &BTreeMap<String, String>,
    expanded_url: &str,
) -> Result<(), String> {
    if source_key != "ferc.pudl" {
        return Ok(());
    }
    let rel = parameters
        .get("release")
        .map(String::as_str)
        .ok_or_else(|| "ferc.pudl requires a pinned versioned `release` parameter".to_owned())?;
    crate::pudl::validate_release_tag(rel).map_err(|e| e.to_string())?;
    crate::pudl::validate_pinned_artifact_url(expanded_url, rel).map_err(|e| e.to_string())?;
    Ok(())
}

pub(crate) fn conditions(entry: &Entry, grant: usize) -> Result<BTreeMap<ScopeId, String>, HarvestError> {
    let grant = entry.terms.grants.get(grant)
        .ok_or_else(|| HarvestError::invalid("grant", "unknown registry grant index"))?;
    let mut conditions = BTreeMap::new();
    for condition in &grant.conditions {
        conditions.insert(duty_id(entry.terms_digest, "condition", condition)?, condition.clone());
    }
    if !entry.terms.attribution.is_empty() {
        conditions.insert(duty_id(entry.terms_digest, "attribution", &entry.terms.attribution)?, entry.terms.attribution.clone());
    }
    Ok(conditions)
}
fn duty_id(terms: Digest, kind: &str, text: &str) -> Result<ScopeId, HarvestError> {
    let mut bytes = b"fpline.source-duty/1\0".to_vec();
    bytes.extend_from_slice(terms.as_bytes());
    bytes.extend_from_slice(kind.as_bytes());
    bytes.push(0);
    bytes.extend_from_slice(text.as_bytes());
    Ok(ScopeId::parse(&format!("duty.{}", hash(&bytes).to_hex()))?)
}

pub(crate) fn scope(value: &str) -> Result<(), HarvestError> {
    if value.is_empty() || value.len() > 1_024 || value.split('/').any(|part| {
        part.is_empty() || matches!(part, "." | "..")
            || !part.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
    }) { return Err(HarvestError::invalid("scope", "expected canonical nonempty artifact path")); }
    Ok(())
}
pub(crate) fn within(child: &str, parent: &str) -> bool {
    child == parent || child.strip_prefix(parent).is_some_and(|suffix| suffix.starts_with('/'))
}

pub(crate) fn date(value: &str) -> Result<CivilDate, HarvestError> {
    let bad = || HarvestError::invalid("date", "unsupported canonical Gregorian date");
    if !value.is_ascii() || value.len() != 10 || value.as_bytes()[4] != b'-' || value.as_bytes()[7] != b'-' { return Err(bad()); }
    CivilDate::new(value[..4].parse().map_err(|_| bad())?, value[5..7].parse().map_err(|_| bad())?,
        value[8..10].parse().map_err(|_| bad())?).map_err(|_| bad())
}
pub(crate) fn instant(value: &str) -> Result<Instant, HarvestError> {
    let bad = || HarvestError::invalid("time", "unsupported canonical UTC instant");
    if !value.is_ascii() || value.len() != 20 || value.as_bytes()[10] != b'T'
        || value.as_bytes()[13] != b':' || value.as_bytes()[16] != b':' || value.as_bytes()[19] != b'Z'
    { return Err(bad()); }
    Instant::from_utc(date(&value[..10])?, value[11..13].parse().map_err(|_| bad())?,
        value[14..16].parse().map_err(|_| bad())?, value[17..19].parse().map_err(|_| bad())?).map_err(|_| bad())
}
