//! Deterministic, gym-only XBRL serialization. Taxonomy validation belongs to
//! the caller layer: these bytes are a draft, never an admitted filing.

use std::collections::{BTreeMap, BTreeSet};

use fpline_core::{Digest, WorldId};
use fpline_core::hash::{hash, sha256_bytes};
use fpline_units::RoundingMode;

use crate::{Audience, ConceptEntry, ConceptMap, ConceptQName, Draft, DraftGap, StampError, DRAFT_WATERMARK};
use super::{Form2DraftEvidence, Form2LineEvidence, StationIdentity, StationMember};
use super::duration::{arithmetic, display_decimal};
use super::model::{bad, zero};

const INSTANCE: &str = "http://www.xbrl.org/2003/instance";
const LINK: &str = "http://www.xbrl.org/2003/linkbase";
const XLINK: &str = "http://www.w3.org/1999/xlink";
const DIMENSIONS: &str = "http://xbrl.org/2006/xbrldi";
const MAX_LINES: usize = 4_096;
const MAX_BYTES: usize = 32 * 1024 * 1024;

/// This marker is embedded in a standard XBRL footnote linked to every fact.
pub const GYM_XBRL_MARKER: &str = "GYM ONLY; simulated instance; no external filing or disclosure evidence";

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Form2XbrlFactBinding {
    pub fact_id: String,
    pub line_key: String,
}

/// Immutable draft bytes and the missing-value record that travels with them.
/// Construction performs no taxonomy discovery or validation; use the service
/// adapter for a local taxonomy check and decoder round trip.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Form2XbrlInstance {
    bytes: Vec<u8>,
    sha256: [u8; 32],
    draft_digest: Digest,
    gaps: Vec<DraftGap>,
    facts: Vec<Form2XbrlFactBinding>,
    contexts: usize,
    units: usize,
}

impl Form2XbrlInstance {
    pub fn as_bytes(&self) -> &[u8] { &self.bytes }
    pub const fn sha256(&self) -> [u8; 32] { self.sha256 }
    pub const fn draft_digest(&self) -> Digest { self.draft_digest }
    pub fn gaps(&self) -> &[DraftGap] { &self.gaps }
    pub fn facts(&self) -> &[Form2XbrlFactBinding] { &self.facts }
    pub const fn context_count(&self) -> usize { self.contexts }
    pub const fn unit_count(&self) -> usize { self.units }
}

type UnitKey = (Vec<ConceptQName>, Vec<ConceptQName>);
type ExportLine<'a> = (&'a Form2LineEvidence, &'a ConceptEntry);

/// Serialize the values printed on a Form 2 draft. Exact upstream operands stay
/// in provenance footnotes; numeric facts carry the declared display scale.
/// Missing observations are omitted, never converted to reported nil or zero.
pub fn serialize_form2_gym_xbrl(
    draft: &Draft, map: &ConceptMap, audience: Audience,
) -> Result<Form2XbrlInstance, StampError> {
    let (evidence, lines) = validate(draft, map, audience)?;
    let (start, end) = period_lexical(draft)?;
    let present: Vec<_> = lines.iter().copied().filter(|(line, _)| line.source.is_some()).collect();
    let contexts: BTreeMap<_, _> = present.iter().map(|(line, _)| line.station.clone())
        .collect::<BTreeSet<_>>().into_iter().enumerate().map(|(i, key)| (key, format!("c_{i}"))).collect();
    let units: BTreeMap<UnitKey, String> = present.iter().filter(|(_, entry)| entry.transform == "decimal")
        .map(|(_, entry)| (entry.unit_measures.clone(), entry.unit_denominator.clone()))
        .collect::<BTreeSet<_>>().into_iter().enumerate().map(|(i, key)| (key, format!("u_{i}"))).collect();
    let namespaces = namespaces(&present)?;
    let mut xml = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<xbrli:xbrl");
    for (namespace, prefix) in &namespaces { xml.push_str(&format!(" xmlns:{prefix}=\"{}\"", escape(namespace)?)); }
    xml.push_str(">\n");
    xml.push_str(&format!("<link:schemaRef xlink:type=\"simple\" xlink:href=\"{}\"/>\n", escape(map.entrypoint())?));
    for (station, id) in &contexts {
        xml.push_str(&format!("<xbrli:context id=\"{id}\"><xbrli:entity><xbrli:identifier scheme=\"urn:franken-pipelines:gym:ferc-cid\">{}</xbrli:identifier>", escape(&draft.respondent_cid)?));
        dimensions(&mut xml, station.as_ref(), "segment", &namespaces)?;
        xml.push_str(&format!("</xbrli:entity><xbrli:period><xbrli:startDate>{start}</xbrli:startDate><xbrli:endDate>{end}</xbrli:endDate></xbrli:period>"));
        dimensions(&mut xml, station.as_ref(), "scenario", &namespaces)?;
        xml.push_str("</xbrli:context>\n");
        bound(&xml)?;
    }
    for ((numerator, denominator), id) in &units {
        xml.push_str(&format!("<xbrli:unit id=\"{id}\">"));
        if denominator.is_empty() { measures(&mut xml, numerator, &namespaces)?; }
        else {
            xml.push_str("<xbrli:divide><xbrli:unitNumerator>");
            measures(&mut xml, numerator, &namespaces)?;
            xml.push_str("</xbrli:unitNumerator><xbrli:unitDenominator>");
            measures(&mut xml, denominator, &namespaces)?;
            xml.push_str("</xbrli:unitDenominator></xbrli:divide>");
        }
        xml.push_str("</xbrli:unit>\n");
    }
    let mut facts = Vec::new();
    for (index, (line, entry)) in present.iter().enumerate() {
        let id = format!("f_{index}");
        let concept = qualified(&entry.concept, &namespaces)?;
        let context = &contexts[&line.station];
        xml.push_str(&format!("<{concept} id=\"{id}\" contextRef=\"{context}\""));
        if entry.transform == "decimal" {
            let unit = &units[&(entry.unit_measures.clone(), entry.unit_denominator.clone())];
            xml.push_str(&format!(" unitRef=\"{unit}\" decimals=\"{}\"", entry.scale));
        }
        xml.push_str(&format!(">{}</{concept}>\n", escape(&line.rendered_value)?));
        facts.push(Form2XbrlFactBinding { fact_id: id, line_key: line.line_key.clone() });
        bound(&xml)?;
    }
    xml.push_str("<link:footnoteLink xlink:type=\"extended\" xlink:role=\"http://www.xbrl.org/2003/role/link\">\n");
    footnote(&mut xml, "draft_notice", &notice(draft, evidence, map))?;
    for (index, (line, _)) in present.iter().enumerate() {
        let source = line.source.as_ref().ok_or_else(|| bad("missing exported source"))?;
        let value = line.exact_value.ok_or_else(|| bad("missing exported operand"))?;
        let detail = format!("{}\nline={}\nsource_record={}\nsource_digest={}\nanchor_digest={}\nvintage={}\nconcept={}\nunit={}\nbasis={}\nexact_operand={}/{}\nlocator={}",
            draft.watermark, line.line_key, source.record_id, source.digest.to_hex(), source.anchor_digest.to_hex(),
            source.vintage, source.concept.to_clark(), source.unit, source.basis.as_deref().unwrap_or("none"),
            value.numerator(), value.denominator(), source.locator);
        footnote(&mut xml, &format!("source_{index}"), &detail)?;
        xml.push_str(&format!("<link:loc xlink:type=\"locator\" xlink:href=\"#f_{index}\" xlink:label=\"fact_{index}\"/>\n"));
        for target in ["draft_notice".to_owned(), format!("source_{index}")] {
            xml.push_str(&format!("<link:footnoteArc xlink:type=\"arc\" xlink:arcrole=\"http://www.xbrl.org/2003/arcrole/fact-footnote\" xlink:from=\"fact_{index}\" xlink:to=\"{target}\"/>\n"));
        }
        bound(&xml)?;
    }
    xml.push_str("</link:footnoteLink>\n</xbrli:xbrl>\n");
    bound(&xml)?;
    let bytes = xml.into_bytes();
    Ok(Form2XbrlInstance { sha256: sha256_bytes(&bytes), bytes, draft_digest: draft.draft_digest,
        gaps: draft.gaps.clone(), facts, contexts: contexts.len(), units: units.len() })
}

fn validate<'a>(draft: &'a Draft, map: &'a ConceptMap, audience: Audience)
    -> Result<(&'a Form2DraftEvidence, Vec<ExportLine<'a>>), StampError>
{
    if audience != Audience::Internal { return Err(StampError::SocWall("Form 2 XBRL instances are internal gym artifacts")); }
    let evidence = draft.form2.as_ref().ok_or_else(|| bad("Form 2 evidence is required for XBRL export"))?;
    if !matches!(evidence.world, WorldId::Sim { .. }) {
        return Err(StampError::SocWall("XBRL instance creation requires a Gym world; other worlds retain review drafts"));
    }
    if draft.form != "2" || draft.concept_map_id != map.id() || draft.concept_map_version != map.taxonomy_version()
        || draft.concept_map_sha256_hex != map.sha256_hex()
    { return Err(StampError::TaxonomyUnmapped("XBRL draft and shared concept map disagree")); }
    map.require_covers_year(draft.form_year)?;
    if map.package_sha256().is_none_or(|pin| pin == [0; 32]) || map.entrypoint_sha256().is_none_or(|pin| pin == [0; 32]) {
        return Err(StampError::TaxonomyUnmapped("XBRL export requires explicit taxonomy manifest and entrypoint pins"));
    }
    if hash(&draft.canonical_bytes()) != draft.draft_digest || draft.id != format!("drf_{}", &draft.draft_digest.to_hex()[..16]) {
        return Err(bad("draft changed after its content digest was assigned"));
    }
    let watermark = if evidence.shadow_books.is_some() { format!("{DRAFT_WATERMARK}; uncertified books") } else { DRAFT_WATERMARK.into() };
    if draft.watermark != watermark || draft.pages.is_empty() || draft.pages.iter().any(|page| page.watermark != watermark)
        || zero(evidence.anchor_digest) || zero(evidence.snapshot_digest) || zero(evidence.rules_digest)
    { return Err(bad("XBRL export requires intact draft markers and source commitments")); }
    if evidence.lines.len() > MAX_LINES || draft.gaps.len() > MAX_LINES || draft.edit_checks.len() > 1_024 {
        return Err(bad("Form 2 XBRL export exceeds bounded line, gap or edit-check counts"));
    }
    let rounding = rounding(&evidence.rounding)?;
    let mut printed = BTreeMap::new();
    for page in &draft.pages {
        if !matches!(page.page_number, 508 | 509 | 520) { return Err(bad("unsupported Form 2 XBRL schedule")); }
        for line in &page.lines {
            if printed.insert(line.line.as_str(), line).is_some() { return Err(bad("duplicate printed Form 2 line")); }
        }
    }
    if printed.len() != evidence.lines.len() { return Err(bad("printed Form 2 line census differs from source evidence")); }
    let mut lines = Vec::new();
    let mut seen = BTreeSet::new();
    let mut aspects = BTreeSet::new();
    let mut sources = BTreeSet::new();
    for line in &evidence.lines {
        if !seen.insert(&line.line_key) { return Err(bad("duplicate Form 2 source line")); }
        let entry = map.entry_by_id(&line.concept_id).filter(|entry| entry.form == "2")
            .ok_or(StampError::TaxonomyUnmapped("export line has no Form 2 mapping"))?;
        if entry.period != "annual_duration" || entry.sign != "+" || entry.currency.is_some()
            || !matches!(entry.page.as_str(), "508" | "509" | "520")
            || !matches!(entry.transform.as_str(), "decimal" | "duration_hours")
            || (entry.transform == "decimal" && (entry.unit_measures.is_empty() || entry.basis.is_none()))
            || (entry.transform == "duration_hours" && (!entry.unit_measures.is_empty() || !entry.unit_denominator.is_empty()))
        { return Err(StampError::TaxonomyUnmapped("unsupported Form 2 export schedule, period, transform or unit")); }
        let suffix = line.station.as_ref().map_or(String::new(), |station| format!("/{}", station.digest().to_hex()));
        if line.line_key != format!("{}/{}/{}{suffix}", entry.page, entry.line, entry.column)
            || !super::render::matches_station(entry, line.station.as_ref())
            || (entry.page == "520") != line.station.is_none()
            || entry.declared_type.is_none()
            || !aspects.insert((entry.concept.clone(), line.station.clone()))
        { return Err(StampError::TaxonomyUnmapped("export concept, source context, datatype or fact aspect is ambiguous")); }
        let printed = printed.get(line.line_key.as_str()).ok_or_else(|| bad("source line is absent from printed draft"))?;
        if printed.concept != entry.concept.to_clark() || printed.unit != entry.unit_output || printed.scale != entry.scale
            || printed.raw_token.as_deref() != Some(line.rendered_value.as_str())
            || printed.source_fact_id.as_deref() != line.source.as_ref().map(|source| source.record_id.as_str())
        { return Err(bad("printed Form 2 line differs from export evidence")); }
        match (&line.source, line.exact_value) {
            (None, None) if line.rendered_value == "NotObservable"
                && draft.gaps.iter().any(|gap| gap.line == line.line_key && gap.concept == entry.concept.to_clark()) => {}
            (Some(source), Some(value)) => {
                if source.world != evidence.world || source.anchor_digest != evidence.anchor_digest || zero(source.digest)
                    || source.form != "2" || source.form_year != draft.form_year || source.respondent_cid != draft.respondent_cid
                    || source.period.start().unix_seconds() != draft.period_start_unix || source.period.end().unix_seconds() != draft.period_end_unix
                    || source.concept != entry.concept || source.unit != entry.unit_output || source.basis != entry.basis
                    || !sources.insert(&source.record_id) || draft.gaps.iter().any(|gap| gap.line == line.line_key)
                    || (line.station.is_some() && value.numerator() < 0)
                { return Err(bad("exported source coordinates differ from the draft or repeat")); }
                let expected = match entry.transform.as_str() {
                    "decimal" if !entry.unit_measures.is_empty() => display_decimal(value.round_scaled(entry.scale, rounding).map_err(arithmetic)?.value, entry.scale),
                    "duration_hours" if entry.unit_measures.is_empty() && entry.unit_denominator.is_empty() => super::format_operating_duration(value)?,
                    _ => return Err(StampError::TaxonomyUnmapped("unsupported XBRL source transform or unit binding")),
                };
                if expected != line.rendered_value { return Err(bad("XBRL value differs from the draft's exact operand and rounding")); }
            }
            _ => return Err(bad("missing XBRL observation must remain an explicit gap")),
        }
        lines.push((line, entry));
    }
    lines.sort_by(|(a, _), (b, _)| a.line_key.cmp(&b.line_key));
    Ok((evidence, lines))
}

fn rounding(value: &str) -> Result<RoundingMode, StampError> {
    Ok(match value {
        "Exact" => RoundingMode::Exact, "TowardZero" => RoundingMode::TowardZero,
        "AwayFromZero" => RoundingMode::AwayFromZero, "Floor" => RoundingMode::Floor,
        "Ceiling" => RoundingMode::Ceiling, "HalfUp" => RoundingMode::HalfUp,
        "HalfDown" => RoundingMode::HalfDown, "HalfEven" => RoundingMode::HalfEven,
        "HalfAwayFromZero" => RoundingMode::HalfAwayFromZero, "HalfTowardZero" => RoundingMode::HalfTowardZero,
        _ => return Err(bad("unknown Form 2 rounding rule")),
    })
}

/// Explicit dateTime boundaries preserve the half-open reporting interval; a
/// date-only December 31 must not be confused with its start of day.
fn period_lexical(draft: &Draft) -> Result<(String, String), StampError> {
    let utc = fpline_cos::annual_period(draft.form_year, 0).map_err(StampError::Cos)?;
    let offset = utc.start().unix_seconds().checked_sub(draft.period_start_unix)
        .and_then(|value| i32::try_from(value).ok()).ok_or_else(|| bad("invalid XBRL reporting offset"))?;
    let period = fpline_cos::annual_period(draft.form_year, offset).map_err(StampError::Cos)?;
    if period.end().unix_seconds() != draft.period_end_unix { return Err(bad("XBRL period is not the draft's exact annual calendar")); }
    let magnitude = offset.unsigned_abs();
    let zone = if offset == 0 { "Z".into() } else { format!("{}{:02}:{:02}", if offset < 0 { '-' } else { '+' }, magnitude / 3600, magnitude % 3600 / 60) };
    Ok((format!("{:04}-01-01T00:00:00{zone}", draft.form_year), format!("{:04}-01-01T00:00:00{zone}", draft.form_year + 1)))
}

fn namespaces(lines: &[ExportLine<'_>]) -> Result<BTreeMap<String, String>, StampError> {
    let mut names = BTreeSet::new();
    for (line, entry) in lines {
        names.insert(entry.concept.namespace.clone());
        for measure in entry.unit_measures.iter().chain(&entry.unit_denominator) { names.insert(measure.namespace.clone()); }
        if let Some(station) = &line.station {
            for dimension in station.dimensions() {
                names.insert(dimension.axis.namespace.clone());
                names.insert(match &dimension.member { StationMember::Explicit(member) => &member.namespace,
                    StationMember::Typed { domain, .. } => &domain.namespace }.clone());
            }
        }
    }
    if names.len() > 128 { return Err(bad("too many Form 2 XBRL namespaces")); }
    let mut result: BTreeMap<_, _> = [(INSTANCE, "xbrli"), (LINK, "link"), (XLINK, "xlink"), (DIMENSIONS, "xbrldi")]
        .into_iter().map(|(namespace, prefix)| (namespace.to_owned(), prefix.to_owned())).collect();
    for (index, namespace) in names.into_iter().filter(|name| ![INSTANCE, LINK, XLINK, DIMENSIONS].contains(&name.as_str())).enumerate() {
        result.insert(namespace, format!("n{index}"));
    }
    Ok(result)
}

fn qualified(name: &ConceptQName, namespaces: &BTreeMap<String, String>) -> Result<String, StampError> {
    ConceptQName::parse(&name.to_clark())?;
    let prefix = namespaces.get(&name.namespace).ok_or_else(|| bad("missing XBRL namespace binding"))?;
    Ok(format!("{prefix}:{}", name.local_name))
}

fn dimensions(xml: &mut String, station: Option<&StationIdentity>, container: &str, namespaces: &BTreeMap<String, String>) -> Result<(), StampError> {
    let Some(station) = station else { return Ok(()); };
    let selected: Vec<_> = station.dimensions().iter().filter(|dimension| dimension.container == container).collect();
    if selected.is_empty() { return Ok(()); }
    xml.push_str(&format!("<xbrli:{container}>"));
    for dimension in selected {
        let axis = qualified(&dimension.axis, namespaces)?;
        match &dimension.member {
            StationMember::Explicit(member) => xml.push_str(&format!("<xbrldi:explicitMember dimension=\"{axis}\">{}</xbrldi:explicitMember>", qualified(member, namespaces)?)),
            StationMember::Typed { domain, text } => {
                let domain = qualified(domain, namespaces)?;
                xml.push_str(&format!("<xbrldi:typedMember dimension=\"{axis}\"><{domain}>{}</{domain}></xbrldi:typedMember>", escape(text)?));
            }
        }
    }
    xml.push_str(&format!("</xbrli:{container}>"));
    Ok(())
}

fn measures(xml: &mut String, names: &[ConceptQName], namespaces: &BTreeMap<String, String>) -> Result<(), StampError> {
    for name in names { xml.push_str(&format!("<xbrli:measure>{}</xbrli:measure>", qualified(name, namespaces)?)); }
    Ok(())
}

fn notice(draft: &Draft, evidence: &Form2DraftEvidence, map: &ConceptMap) -> String {
    let mut text = format!("{}\n{GYM_XBRL_MARKER}\nscreen-only; local decoding is not official filing validation\ndraft={}\ndraft_digest={}\nworld={}\nanchor={}\nanchor_digest={}\nsnapshot_digest={}\nrules_digest={}\nconcept_map={}\nconcept_map_sha256={}\nrounding={}\n",
        draft.watermark, draft.id, draft.draft_digest.to_hex(), evidence.world, evidence.anchor_id, evidence.anchor_digest.to_hex(),
        evidence.snapshot_digest.to_hex(), evidence.rules_digest.to_hex(), map.id(), map.sha256_hex(), evidence.rounding);
    text.push_str(&format!("filing_spec={}\nrule_citation={}\nedition_date={}\nform_year={}\ntaxonomy_package={}\npackage_manifest_sha256={}\nentrypoint_sha256={}\n",
        draft.filing_spec_id, draft.rule_citation, draft.edition_date, draft.form_year, map.package_id(),
        map.package_sha256().map(crate::concept_map::hex32).unwrap_or_default(),
        map.entrypoint_sha256().map(crate::concept_map::hex32).unwrap_or_default()));
    for (name, flag) in draft.flags.entries() { text.push_str(&format!("{name}={}\n", flag.value())); }
    for page in &draft.pages {
        text.push_str(&format!("page={}; {}\n", page.page_number, page.watermark));
        for note in &page.rendered_notes { text.push_str(&format!("note={note}\n")); }
    }
    for gap in &draft.gaps { text.push_str(&format!("gap={}; concept={}; {}; evidence_needed={}\n", gap.line, gap.concept, gap.reason, gap.evidence_needed)); }
    for check in &draft.edit_checks { text.push_str(&format!("edit_check={}; outcome={}; source={}; {}\n", check.id, check.outcome.as_str(), check.rule_source, check.detail)); }
    text
}

fn footnote(xml: &mut String, label: &str, text: &str) -> Result<(), StampError> {
    xml.push_str(&format!("<link:footnote xlink:type=\"resource\" xlink:label=\"{label}\" xlink:role=\"http://www.xbrl.org/2003/role/footnote\" xml:lang=\"en\">{}</link:footnote>\n", escape(text)?));
    bound(xml)
}

fn escape(text: &str) -> Result<String, StampError> {
    let mut out = String::new();
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"), '<' => out.push_str("&lt;"), '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"), '\'' => out.push_str("&apos;"), '\r' => out.push_str("&#13;"),
            '\n' => out.push_str("&#10;"), '\t' => out.push_str("&#9;"),
            ch if ch < '\u{20}' || matches!(ch, '\u{FFFE}' | '\u{FFFF}') => return Err(bad("invalid XML 1.0 character in Form 2 draft")),
            ch => out.push(ch),
        }
        if out.len() > MAX_BYTES { return Err(bad("Form 2 XBRL text exceeds byte bound")); }
    }
    Ok(out)
}

fn bound(xml: &str) -> Result<(), StampError> {
    if xml.len() > MAX_BYTES { return Err(bad("Form 2 XBRL instance exceeds byte bound")); }
    Ok(())
}
