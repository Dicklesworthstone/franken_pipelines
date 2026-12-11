//! An exact independent roster, not a list supplied by the requesting caller.
use std::collections::{BTreeMap, BTreeSet};

use fpline_claim::{LegalFactId, ScopeId};
use fpline_core::Digest;
use fpline_envelope::JsonValue;
use fpline_units::{RuntimeId, rational::parse_rational_str};

use crate::fuel_inputs::codec::atoms;

pub(super) const SCHEMA: &str = "fpline.notice-history/1";
pub(super) const MAX_BYTES: u64 = 128 * 1024;
pub(super) const CASE_COUNT: usize = 14;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) enum Regime { Operative, Lower }

impl Regime {
    pub(super) fn as_str(self) -> &'static str {
        match self { Self::Operative => "operative_or_reinstated", Self::Lower => "lower_regime" }
    }
}

pub(super) struct Case {
    pub(super) year: i32,
    pub(super) regime: Regime,
    pub(super) declaration_id: ScopeId,
    pub(super) declaration_fingerprint: Digest,
    pub(super) anchor: String,
    pub(super) anchor_digest: Digest,
    pub(super) expected: JsonValue,
}

pub(super) struct Manifest { pub(super) cases: Vec<Case> }

fn digest(value: &JsonValue) -> Option<Digest> {
    let parsed = atoms::digest(value).ok()?;
    (value.as_str()? == parsed.to_hex()).then_some(parsed)
}

fn token(value: &JsonValue) -> Option<&str> {
    atoms::string(value).ok().filter(|value| value.len() <= 256
        && value.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"_.:/+-".contains(&byte)))
}

fn ratio(value: &JsonValue) -> Option<()> {
    let text = value.as_str()?;
    let value = parse_rational_str(text).ok()?;
    (text == format!("{}/{}", value.numerator(), value.denominator())).then_some(())
}

impl Manifest {
    pub(super) fn parse(value: &JsonValue) -> Option<Self> {
        atoms::fields(value, &["schema", "cases"]).ok()?;
        if atoms::field(value, "schema").ok()? != SCHEMA { return None; }
        let rows = atoms::array(value.get("cases")?, CASE_COUNT).ok()?;
        if rows.len() != CASE_COUNT { return None; }
        let mut cases = BTreeMap::new();
        let mut versions = BTreeSet::new();
        for row in rows {
            atoms::fields(row, &["index_year", "regime", "declaration_id", "declaration_fingerprint",
                "replay_anchor", "replay_anchor_digest", "selected_fact", "accession", "version",
                "notice_sha256", "prior_monthly_sha256", "recent_monthly_sha256",
                "prior_release_vintage", "recent_release_vintage", "series_id", "annual_precision",
                "decimal_places", "prior_annual_exact", "recent_annual_exact", "signed_adjustment_exact",
                "expected_millionths", "effective_interval"]).ok()?;
            let year = atoms::i32_value(row.get("index_year")?).ok()?;
            let regime = match atoms::field(row, "regime").ok()? {
                "operative_or_reinstated" if (2017..=2026).contains(&year) => Regime::Operative,
                "lower_regime" if (2021..=2024).contains(&year) => Regime::Lower,
                _ => return None,
            };
            let declaration_id = atoms::id(row.get("declaration_id")?).ok()?;
            let declaration_fingerprint = digest(row.get("declaration_fingerprint")?)?;
            let anchor = atoms::field(row, "replay_anchor").ok()?;
            if !anchor.starts_with("anc_") { return None; }
            RuntimeId::parse(anchor).ok()?;
            let anchor_digest = digest(row.get("replay_anchor_digest")?)?;
            let fact = LegalFactId::parse(atoms::field(row, "selected_fact").ok()?).ok()?;
            let version = token(row.get("version")?)?;
            token(row.get("accession")?)?;
            token(row.get("prior_release_vintage")?)?;
            token(row.get("recent_release_vintage")?)?;
            token(row.get("series_id")?)?;
            for field in ["notice_sha256", "prior_monthly_sha256", "recent_monthly_sha256"] {
                digest(row.get(field)?)?;
            }
            match atoms::field(row, "annual_precision").ok()? {
                "published_figures" | "rounded_monthly_mean" => (), _ => return None,
            }
            if atoms::unsigned(row.get("decimal_places")?).ok()? > 12 { return None; }
            for field in ["prior_annual_exact", "recent_annual_exact", "signed_adjustment_exact"] {
                ratio(row.get(field)?)?;
            }
            let multiplier = atoms::field(row, "expected_millionths").ok()?;
            let parsed = multiplier.parse::<i128>().ok()?;
            if !(1..=1_000_000_000).contains(&parsed) || multiplier != parsed.to_string() { return None; }
            let effective = atoms::read_interval(row.get("effective_interval")?).ok()?;
            if effective.start() >= effective.end() { return None; }
            if !versions.insert((year, fact, version.to_owned())) { return None; }
            let case = Case { year, regime, declaration_id, declaration_fingerprint,
                anchor: anchor.into(), anchor_digest, expected: row.clone() };
            if cases.insert((year, regime), case).is_some() { return None; }
        }
        if (2017..=2026).any(|year| !cases.contains_key(&(year, Regime::Operative)))
            || (2021..=2024).any(|year| !cases.contains_key(&(year, Regime::Lower))) { return None; }
        Some(Self { cases: cases.into_values().collect() })
    }
}
