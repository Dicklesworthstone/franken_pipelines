//! Recover period evidence from an instance that was admitted previously.
//! This reads original contexts without reinterpreting fact values, inferring
//! a taxonomy or producing a new admission.
use super::*;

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
