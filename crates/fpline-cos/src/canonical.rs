//! Versioned canonical fingerprints. No Debug text or float formatting enters
//! an identity; rules retain every supplied coordinate and admission restriction.
use crate::{CosError, Page700Component, Page700Line, Page700Rules, Page700RulesSpec};
use fpline_claim::{FilingAdmission, FilingCell, FilingDimensionValue, FilingLocator,
    FilingPeriod, FilingRespondent, FilingVintagePolicy, Label, ScopeId};
use fpline_claim::filing_calculation::{AvailabilityTime, Digest, hash};
use fpline_money::Money;
use std::collections::BTreeMap;

struct Encoder(Vec<u8>);
impl Encoder {
    fn new(domain: &[u8]) -> Self { Self(domain.to_vec()) }
    fn tag(&mut self, value: u8) { self.0.push(value); }
    fn u64(&mut self, value: u64) { self.0.extend_from_slice(&value.to_le_bytes()); }
    fn i64(&mut self, value: i64) { self.0.extend_from_slice(&value.to_le_bytes()); }
    fn bytes(&mut self, value: &[u8]) {
        self.u64(u64::try_from(value.len()).expect("addressable canonical bytes"));
        self.0.extend_from_slice(value);
    }
    fn text(&mut self, value: &str) { self.bytes(value.as_bytes()); }
    fn scope(&mut self, value: &ScopeId) { self.text(value.as_str()); }
    fn digest(&mut self, value: Digest) { self.0.extend_from_slice(value.as_bytes()); }
    fn admission(&mut self, admission: &FilingAdmission) {
        self.u64(admission.sequence); self.u64(u64::from(admission.ordinal));
        match admission.available_to_decider {
            AvailabilityTime::Unknown => self.tag(0),
            AvailabilityTime::Supported(time) => {
                self.tag(1); self.i64(time.earliest().unix_seconds()); self.i64(time.latest().unix_seconds());
            }
        }
        self.digest(admission.witness);
        self.bytes(&admission.restrictions.label.canonical_bytes());
        self.bytes(&admission.restrictions.rights.canonical_bytes());
    }
    fn cell(&mut self, cell: &FilingCell) {
        match &cell.respondent {
            FilingRespondent::Cid(cid) => { self.tag(0); self.scope(cid); }
            FilingRespondent::Opid(opid) => { self.tag(1); self.u64(u64::from(*opid)); }
        }
        self.tag(6); // validated Form 6
        match cell.period {
            FilingPeriod::Instant(at) => { self.tag(0); self.i64(at.unix_seconds()); }
            FilingPeriod::Duration(period) => {
                self.tag(1); self.i64(period.start().unix_seconds()); self.i64(period.end().unix_seconds());
            }
        }
        match &cell.locator {
            FilingLocator::PageLine { page, line, column } => {
                self.tag(0); self.text(page); self.text(line);
                match column { None => self.tag(0), Some(column) => { self.tag(1); self.text(column); } }
            }
            FilingLocator::Xbrl { element, context, dimensions }
            | FilingLocator::XbrlText { element, context, dimensions, .. } => {
                if let FilingLocator::XbrlText { language, .. } = &cell.locator {
                    self.tag(2); self.text(language);
                } else { self.tag(1); } self.text(&element.namespace); self.text(&element.local_name); self.text(context);
                self.u64(u64::try_from(dimensions.len()).expect("bounded source dimensions"));
                for (axis, member) in dimensions {
                    self.text(&axis.namespace); self.text(&axis.local_name);
                    match member {
                        FilingDimensionValue::Explicit(name) => {
                            self.tag(0); self.text(&name.namespace); self.text(&name.local_name);
                        }
                        FilingDimensionValue::Typed(text) => { self.tag(1); self.text(text); }
                    }
                }
            }
        }
    }
}

pub(crate) fn rules(spec: &Page700RulesSpec) -> Digest {
    let mut out = Encoder::new(b"fpline.page700-rules/1\0");
    out.scope(&spec.rules_version); out.scope(&spec.construction); out.digest(spec.mapping_digest);
    out.bytes(&spec.scope.world.to_canonical_bytes());
    out.scope(&spec.scope.context); out.scope(&spec.scope.principal); out.digest(spec.scope.observation_policy);
    out.text(spec.cut.anchor().as_str()); out.u64(spec.cut.sequence()); out.i64(spec.cut.at().unix_seconds());
    match &spec.vintage_policy {
        FilingVintagePolicy::AsOriginallyFiled => out.tag(0),
        FilingVintagePolicy::LatestAsKnownAt(at) => { out.tag(1); out.i64(at.unix_seconds()); }
        FilingVintagePolicy::AsUsedBy(order) => { out.tag(2); out.digest(order.digest()); }
    }
    // The validated respondent and annual period also occur in every binding.
    // Encode the explicit request fields separately so no field can be ignored.
    match &spec.respondent {
        FilingRespondent::Cid(cid) => { out.tag(0); out.scope(cid); }
        FilingRespondent::Opid(opid) => { out.tag(1); out.u64(u64::from(*opid)); }
    }
    out.i64(i64::from(spec.calendar_year)); out.i64(i64::from(spec.reporting_utc_offset_seconds));
    out.admission(&spec.admission);
    out.u64(u64::try_from(spec.bindings.len()).expect("seven bindings"));
    for binding in &spec.bindings {
        out.tag(binding.line.tag()); out.cell(&binding.cell);
        out.scope(&binding.extraction.parser); out.scope(&binding.extraction.parser_version);
    }
    out.u64(u64::try_from(spec.blank_zero_rules.len()).expect("bounded blank rules"));
    for rule in &spec.blank_zero_rules {
        out.tag(rule.line.tag()); out.scope(&rule.rule); out.scope(&rule.nil_reason); out.admission(&rule.admission);
    }
    hash(&out.0)
}

pub(crate) fn calculation(
    rules: &Page700Rules, components: &BTreeMap<Page700Line, Page700Component>,
    total: Money, residual: Money, sender: &Label,
) -> Result<Digest, CosError> {
    let mut out = Encoder::new(b"fpline.page700-calculation/1\0");
    out.digest(rules.fingerprint()); out.bytes(&sender.canonical_bytes());
    for (line, component) in components {
        out.tag(line.tag()); out.digest(component.selection.selection_digest());
        out.text(component.selection.fact().id().as_str());
        out.digest(component.selection.fact().digest());
        out.bytes(&component.amount.encode()?);
        out.tag(u8::from(component.blank_rule.is_some()));
    }
    out.bytes(&total.encode()?); out.bytes(&residual.encode()?);
    out.text("screen-only"); out.text("production:not-evaluated"); out.text("row-oracle:not-evaluated");
    Ok(hash(&out.0))
}
