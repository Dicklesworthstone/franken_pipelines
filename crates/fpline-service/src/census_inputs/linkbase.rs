//! Resolve Page 520 summation-item arcs within the pinned extended-link role.
//! URI strings are compared with the reviewed locators in the frozen snapshot.
//! No locator is followed and no remote taxonomy is loaded.
use std::collections::{BTreeMap, BTreeSet};
use fpline_formats::xml::{XmlLimits, XmlNode, parse_xml};

const LINK: &str = "http://www.xbrl.org/2003/linkbase";
const XLINK: &str = "http://www.w3.org/1999/xlink";
const SUMMATION_ITEM: &str = "http://www.xbrl.org/2003/arcrole/summation-item";

fn named(node: &XmlNode, local: &str) -> bool {
    node.name.namespace == LINK && node.name.local == local
}
fn attr<'a>(node: &'a XmlNode, namespace: &str, name: &str) -> Option<&'a str> {
    node.attribute(namespace, name).map(|value| value.value.as_str())
}
fn one(value: &str) -> bool {
    let decimal = value.strip_prefix('+').unwrap_or(value);
    let (int, fraction) = decimal.split_once('.').unwrap_or((decimal, ""));
    int.trim_start_matches('0') == "1" && fraction.bytes().all(|byte| byte == b'0')
}

pub(super) fn validate(bytes: &[u8], role: &str, hrefs: [&str; 4]) -> Result<(), ()> {
    if hrefs.iter().collect::<BTreeSet<_>>().len() != hrefs.len() { return Err(()); }
    let doc = parse_xml(bytes, XmlLimits::default()).map_err(|_| ())?;
    let root = doc.node(doc.root()).ok_or(())?;
    if !named(root, "linkbase") { return Err(()); }
    let mut scopes = root.children.iter().filter_map(|i| doc.node(*i))
        .filter(|node| named(node, "calculationLink") && attr(node, XLINK, "role") == Some(role));
    let scope = scopes.next().ok_or(())?;
    if scopes.next().is_some() || attr(scope, XLINK, "type") != Some("extended") { return Err(()); }
    // Resolve labels in this extended link only. Duplicate labels to different
    // resources would make an arc refer to more than one operand.
    let mut labels = BTreeMap::new();
    for locator in scope.children.iter().filter_map(|i| doc.node(*i)).filter(|node| named(node, "loc")) {
        if attr(locator, XLINK, "type") != Some("locator") { return Err(()); }
        let label = attr(locator, XLINK, "label").filter(|s| !s.is_empty()).ok_or(())?;
        let href = attr(locator, XLINK, "href").filter(|s| !s.is_empty()).ok_or(())?;
        if labels.insert(label, href).is_some_and(|old| old != href) { return Err(()); }
    }
    let linked: BTreeSet<_> = labels.values().copied().collect();
    if hrefs.iter().any(|href| !linked.contains(href)) { return Err(()); }
    let mut components = BTreeSet::new();
    for arc in scope.children.iter().filter_map(|i| doc.node(*i)).filter(|node| named(node, "calculationArc")) {
        if attr(arc, XLINK, "arcrole") != Some(SUMMATION_ITEM) { continue; }
        let from = labels.get(attr(arc, XLINK, "from").ok_or(())?).copied().ok_or(())?;
        if from != hrefs[3] { continue; }
        let to = labels.get(attr(arc, XLINK, "to").ok_or(())?).copied().ok_or(())?;
        if attr(arc, XLINK, "type") != Some("arc")
            || !matches!(attr(arc, "", "use"), None | Some("optional"))
            || !one(attr(arc, "", "weight").ok_or(())?)
            || !components.insert(to)
        { return Err(()); }
    }
    if components != BTreeSet::from([hrefs[1], hrefs[2]]) { return Err(()); }
    Ok(())
}
