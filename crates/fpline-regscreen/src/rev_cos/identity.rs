use super::{RevenueCosError, RevenueCosInputs, RevenueCosMapping, RevenueCosMappingSpec, RevenueFilingBinding};
use fpline_claim::{FilingDimensionValue, FilingLocator, FilingPeriod, FilingRespondent, FilingVintagePolicy, Label};
use fpline_units::{Digest, hash};

struct Encoder(Vec<u8>);
impl Encoder {
    fn new(domain: &[u8]) -> Self { Self(domain.to_vec()) }
    fn byte(&mut self, value: u8) { self.0.push(value); }
    fn u64(&mut self, value: u64) { self.0.extend_from_slice(&value.to_le_bytes()); }
    fn i64(&mut self, value: i64) { self.0.extend_from_slice(&value.to_le_bytes()); }
    fn digest(&mut self, value: Digest) { self.0.extend_from_slice(value.as_bytes()); }
    // Length plus content digest keeps canonical identity work bounded even for
    // the maximum admitted typed-axis and clause strings.
    fn bytes(&mut self, value: &[u8]) { self.u64(value.len() as u64); self.digest(hash(value)); }
    fn text(&mut self, value: &str) { self.bytes(value.as_bytes()); }
    fn filing(&mut self, value: &RevenueFilingBinding) {
        match &value.cell.respondent {
            FilingRespondent::Cid(cid) => { self.byte(0); self.text(cid.as_str()); },
            FilingRespondent::Opid(opid) => { self.byte(1); self.u64(u64::from(*opid)); },
        }
        self.byte(6); // Every accepted binding is explicitly Form 6.
        match value.cell.period {
            FilingPeriod::Instant(at) => { self.byte(0); self.i64(at.unix_seconds()); },
            FilingPeriod::Duration(span) => { self.byte(1); self.i64(span.start().unix_seconds()); self.i64(span.end().unix_seconds()); },
        }
        match &value.cell.locator {
            FilingLocator::PageLine { page, line, column } => {
                self.byte(0); self.text(page); self.text(line);
                match column { None => self.byte(0), Some(value) => { self.byte(1); self.text(value); } }
            },
            FilingLocator::Xbrl { element, context, dimensions }
            | FilingLocator::XbrlText { element, context, dimensions, .. } => {
                if let FilingLocator::XbrlText { language, .. } = &value.cell.locator {
                    self.byte(2); self.text(language);
                } else { self.byte(1); }
                self.text(&element.namespace); self.text(&element.local_name); self.text(context);
                self.u64(dimensions.len() as u64);
                for (axis, member) in dimensions {
                    self.text(&axis.namespace); self.text(&axis.local_name);
                    match member {
                        FilingDimensionValue::Explicit(name) => { self.byte(0); self.text(&name.namespace); self.text(&name.local_name); },
                        FilingDimensionValue::Typed(value) => { self.byte(1); self.text(value); },
                    }
                }
            },
        }
        self.text(value.extraction.parser.as_str()); self.text(value.extraction.parser_version.as_str());
        self.u64(value.source_sha256s.len() as u64);
        for source in &value.source_sha256s { self.0.extend_from_slice(source.as_bytes()); }
    }
}

pub(super) fn mapping(spec: &RevenueCosMappingSpec) -> Result<Digest, RevenueCosError> {
    let mut out = Encoder::new(b"fpline.regscreen.rev-cos-mapping/2\0");
    out.text(spec.id.as_str()); out.digest(spec.mapping_digest);
    out.bytes(&spec.scope.world.to_canonical_bytes()); out.text(spec.scope.context.as_str());
    out.text(spec.scope.principal.as_str()); out.digest(spec.scope.observation_policy);
    out.text(spec.cut.anchor().as_str()); out.u64(spec.cut.sequence()); out.i64(spec.cut.at().unix_seconds());
    out.text(spec.legal_cut.anchor().as_str()); out.u64(spec.legal_cut.sequence()); out.i64(spec.legal_cut.at().unix_seconds());
    match &spec.vintage_policy {
        FilingVintagePolicy::AsOriginallyFiled => out.byte(0),
        FilingVintagePolicy::LatestAsKnownAt(at) => { out.byte(1); out.i64(at.unix_seconds()); },
        FilingVintagePolicy::AsUsedBy(order) => { out.byte(2); out.digest(order.digest()); },
    }
    out.i64(i64::from(spec.calendar_year)); out.i64(i64::from(spec.reporting_utc_offset_seconds));
    out.filing(&spec.revenue); out.filing(&spec.filed_cos);
    out.u64(spec.basis.len() as u64);
    for binding in &spec.basis {
        out.text(binding.id.as_str()); out.digest(binding.handoff.fingerprint());
        out.u64(binding.clauses.len() as u64);
        for clause in &binding.clauses {
            out.text(clause.clause.as_str()); out.digest(clause.fact.digest()); out.text(&clause.locator);
            out.0.extend_from_slice(clause.text_sha256.as_bytes());
        }
        match &binding.revenue {
            None => out.byte(0), Some(value) => { out.byte(1); out.filing(value); },
        }
    }
    out.digest(spec.admission.fingerprint()?);
    Ok(hash(&out.0))
}

pub(super) fn calculation(mapping: &RevenueCosMapping, inputs: &RevenueCosInputs, sender: &Label) -> Digest {
    let mut out = Encoder::new(b"fpline.regscreen.rev-cos-calculation/1\0");
    out.digest(mapping.fingerprint()); out.bytes(&sender.canonical_bytes());
    for input in [&inputs.revenue, &inputs.filed_cos] {
        match input { None => out.byte(0), Some(value) => { out.byte(1); out.digest(value.selection_digest()); } }
    }
    out.u64(inputs.basis.len() as u64);
    for input in &inputs.basis {
        out.text(input.id.as_str()); out.u64(input.legal_sources.len() as u64);
        for source in &input.legal_sources { out.digest(source.fingerprint()); }
        match &input.revenue { None => out.byte(0), Some(value) => { out.byte(1); out.digest(value.selection_digest()); } }
    }
    for implementation in [include_bytes!("../rev_cos.rs").as_slice(), include_bytes!("mapping.rs").as_slice(),
        include_bytes!("basis.rs").as_slice(), include_bytes!("identity.rs").as_slice()] { out.digest(hash(implementation)); }
    hash(&out.0)
}
