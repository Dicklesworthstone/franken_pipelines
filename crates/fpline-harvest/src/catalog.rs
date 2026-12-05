use crate::{CatalogPin, EndpointTarget, HarvestError, SourceRefusal, url::Url};
use fpline_claim::{ScopeId, SourceRights};
use fpline_core::{Digest, hash::hash};
use fpline_registry::{AccessTerms, Registry, RegistryKind, Rows, SourceCard};
use fpline_time::{CivilDate, Instant};
use std::collections::BTreeMap;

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
