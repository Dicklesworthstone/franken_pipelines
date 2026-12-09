//! Recover period evidence from an instance that was admitted previously.
//! This reads original contexts without reinterpreting fact values, inferring
//! a taxonomy or producing a new admission.
use super::*;

/// Return the one native entrypoint of a retained instance. An owner mapping
/// naming one entrypoint cannot vouch for an ambiguous multi-entrypoint DTS.
/// Use the same XLink validation and inherited xml:base rules as admission.
pub fn retained_schema_ref(xml: &XmlDocument<'_>) -> Result<String, XbrlError> {
    let root = &xml.nodes()[xml.root()];
    if !is_name(root, INSTANCE, "xbrl") || !element_only(root) {
        return Err(error(root, XbrlErrorKind::InvalidStructure, "expected an XBRL instance"));
    }
    let Some((&first, rest)) = root.children.split_first() else {
        return Err(error(root, XbrlErrorKind::MissingSchemaRef, "missing retained schemaRef"));
    };
    if !is_name(&xml.nodes()[first], LINKBASE, "schemaRef") {
        return Err(error(root, XbrlErrorKind::MissingSchemaRef, "expected a leading schemaRef"));
    }
    if rest.iter().any(|&i| is_name(&xml.nodes()[i], LINKBASE, "schemaRef")) {
        return Err(error(root, XbrlErrorKind::InvalidStructure, "expected a single retained entrypoint"));
    }
    let mut remaining = XbrlLimits::default().max_canonical_bytes;
    schema_reference(xml, first, &mut remaining).map(|(_, resolved)| resolved)
}

/// Decode entity, period and dimensions of the original instance contexts.
/// This uses the instance decoder's own lexical rules without reopening the
/// taxonomy or reinterpreting any fact value.
pub fn retained_instance_contexts<'a>(xml: &XmlDocument<'a>) -> Result<BTreeMap<String, XbrlContext<'a>>, XbrlError> {
    let root = &xml.nodes()[xml.root()];
    let limits = XbrlLimits::default();
    if !is_name(root, INSTANCE, "xbrl") || !element_only(root) {
        return Err(error(root, XbrlErrorKind::InvalidStructure, "expected an XBRL instance"));
    }
    let mut remaining = limits.max_canonical_bytes;
    preflight_semantic_bytes(xml, &mut remaining)?;
    let digest = sha256_bytes(xml.source().as_bytes());
    let mut dimensions = 0;
    let mut contexts = BTreeMap::new();
    for &index in &root.children {
        let node = &xml.nodes()[index];
        if !is_name(node, INSTANCE, "context") { continue; }
        check_count(contexts.len() + 1, limits.max_contexts, XbrlResource::Contexts, node)?;
        let context = decode_context(xml, index, digest, &mut dimensions, limits)?;
        if contexts.insert(context.id.clone(), context).is_some() {
            return Err(error(node, XbrlErrorKind::DuplicateId, "duplicate source context id"));
        }
    }
    Ok(contexts)
}

pub struct RetainedPeriods<'a> {
    xml: XmlDocument<'a>,
    source: [u8; 32],
    periods: BTreeMap<String, XbrlPeriod>,
}

impl<'a> RetainedPeriods<'a> {
    pub fn read(bytes: &'a [u8], source: [u8; 32]) -> Result<Self, XbrlError> {
        let limits = XbrlLimits::default();
        if bytes.len() > limits.xml.max_input_bytes || sha256_bytes(bytes) != source {
            return Err(XbrlError { kind: XbrlErrorKind::InvalidStructure, offset: 0,
                detail: "retained instance size or SHA-256 mismatch" });
        }
        let xml = parse_xml(bytes, limits.xml)?;
        let root = &xml.nodes()[xml.root()];
        if !is_name(root, INSTANCE, "xbrl") || !element_only(root) {
            return Err(error(root, XbrlErrorKind::InvalidStructure, "expected an XBRL instance"));
        }
        let mut periods = BTreeMap::new();
        for &index in &root.children {
            let node = &xml.nodes()[index];
            if !is_name(node, INSTANCE, "context") { continue; }
            if periods.len() >= limits.max_contexts {
                return Err(error(node, XbrlErrorKind::ResourceLimit(XbrlResource::Contexts), "context limit"));
            }
            let id = trim_xml(required(node, "", "id", XbrlErrorKind::InvalidContext)?);
            let mut period_nodes = node.children.iter().copied()
                .filter(|&index| is_name(&xml.nodes()[index], INSTANCE, "period"));
            let period_index = period_nodes.next().ok_or_else(||
                error(node, XbrlErrorKind::InvalidContext, "missing source context period"))?;
            if period_nodes.next().is_some() {
                return Err(error(node, XbrlErrorKind::InvalidContext, "duplicate source context periods"));
            }
            let period = decode_period(&xml, period_index)?;
            if periods.insert(id.to_owned(), period).is_some() {
                return Err(error(node, XbrlErrorKind::DuplicateId, "duplicate source context id"));
            }
        }
        Ok(Self { xml, source, periods })
    }

    /// Resolve the exact source fact before returning its context period. A
    /// context ID alone does not authenticate the selected occurrence.
    pub fn for_fact(&self, locator: &SourceLocator, context: &str,
        namespace: &str, local: &str) -> Option<&XbrlPeriod> {
        let node = self.xml.node(locator.node_index)?;
        if locator.document_sha256 != self.source || node.range != locator.byte_range
            || self.xml.element_path(locator.node_index)? != locator.element_path
            || !is_name(node, namespace, local)
            || trim_xml(&node.attribute("", "contextRef")?.value) != context {
            return None;
        }
        self.periods.get(context)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RAW: &[u8] = br#"<x:xbrl xmlns:x="http://www.xbrl.org/2003/instance" xmlns:t="urn:filing"><x:context id="a"><x:entity><x:identifier scheme="urn:cid">C01</x:identifier></x:entity><x:period><x:instant>2025-12-31Z</x:instant></x:period></x:context><t:Stock contextRef="a">15</t:Stock></x:xbrl>"#;

    #[test]
    fn a_retained_entrypoint_uses_admissions_xml_base_and_rejects_ambiguity() {
        let reference = r#"<l:schemaRef xml:base="2025/" k:type="simple" k:href="form2.xsd"/>"#;
        let document = |children: &str| format!(
            r#"<x:xbrl xmlns:x="http://www.xbrl.org/2003/instance" xmlns:l="http://www.xbrl.org/2003/linkbase" xmlns:k="http://www.w3.org/1999/xlink" xml:base="https://example.test/tax/">{children}</x:xbrl>"#,
        );
        let read = |body: &str| retained_schema_ref(&parse_xml(body.as_bytes(), XmlLimits::default()).unwrap());
        assert_eq!(read(&document(reference)).unwrap(), "https://example.test/tax/2025/form2.xsd");
        assert!(read(&document(&reference.repeat(2))).is_err());
        assert!(read(&document(&reference.replace("simple", "locator"))).is_err());
        assert!(read(&document(&format!("<x:context/>{reference}"))).is_err());
    }

    #[test]
    fn missing_or_substituted_source_coordinate_never_resolves_a_period() {
        let digest = sha256_bytes(RAW);
        let index = RetainedPeriods::read(RAW, digest).unwrap();
        let fact = *index.xml.nodes()[index.xml.root()].children.last().unwrap();
        let source = locator(&index.xml, fact, digest);
        let expected = XbrlPeriod::Instant(PeriodDate { lexical: "2025-12-31Z".into(), kind: PeriodDateKind::Date });
        assert_eq!(index.for_fact(&source, "a", "urn:filing", "Stock"), Some(&expected));
        for (context, namespace, local) in [("other", "urn:filing", "Stock"), ("a", "elsewhere", "Stock"), ("a", "urn:filing", "Other")] {
            assert!(index.for_fact(&source, context, namespace, local).is_none());
        }
        for mutation in 0..4 {
            let mut wrong = source.clone();
            match mutation {
                0 => wrong.node_index = index.xml.root(),
                1 => wrong.element_path.push_str("/1"),
                2 => wrong.byte_range.start += 1,
                _ => wrong.document_sha256 = [0; 32],
            }
            assert!(index.for_fact(&wrong, "a", "urn:filing", "Stock").is_none());
        }
        assert!(RetainedPeriods::read(RAW, [0; 32]).is_err());
    }
}
