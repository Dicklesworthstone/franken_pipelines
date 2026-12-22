use super::*;
use fpline_core::hash::sha256_bytes;
use fpline_time::CivilDate;
use fpline_formats::xml::{XmlDocument, XmlErrorKind, XmlLimits, XmlNode, parse_xml};

const FERC_FIELDS: &[&str] = &[
    "FilingID", "CID", "CpaCertRequired", "CpaCertUploaded", "FormName",
    "Period", "PrivilegedAccessionNumber", "Status", "SubmittedOn", "Year",
];

impl FeedSnapshot {
    /// Parse the complete XML document atomically; malformed individual items
    /// become explicit gaps while other well-formed items remain inventoried.
    /// The parser never follows a URL or extracts links from HTML descriptions.
    #[doc = "fpline-fuzz-entry: ferc_rss"]
    pub fn parse(bytes: &[u8], capture: FeedCapture) -> Result<Self, FeedError> {
        if bytes.is_empty() || bytes.len() > MAX_FEED_BYTES { return Err(FeedError::Limit); }
        if sha256_bytes(bytes) != *capture.source_sha256.as_bytes() { return Err(FeedError::DigestMismatch); }
        let admission = capture.admission.fingerprint()?;
        let rights = capture.admission.restrictions.rights.sources();
        if !rights.iter().any(|right| right.source.as_bytes() == capture.source_sha256.as_bytes())
            || rights.iter().any(|right| right.source.as_bytes().iter().all(|byte| *byte == 0)
                || right.terms.as_bytes().iter().all(|byte| *byte == 0))
        { return Err(FeedError::InvalidCapture); }
        if capture.decision.observation_policy.as_bytes().iter().all(|byte| *byte == 0)
            || matches!(capture.feed_scope, FeedScope::Month { year, month }
                if !(1900..=9999).contains(&year) || !(1..=12).contains(&month))
        { return Err(FeedError::InvalidCapture); }
        let limits = XmlLimits {
            max_input_bytes: MAX_FEED_BYTES,
            max_depth: 32,
            max_nodes: MAX_FEED_ITEMS * 64,
            max_attributes: MAX_FEED_ITEMS * 256,
            max_attributes_per_element: 64,
            max_content_nodes: MAX_FEED_ITEMS * 128,
            max_text_bytes: MAX_FEED_BYTES * 2,
            max_owned_bytes: MAX_FEED_BYTES * 8,
            max_name_bytes: 256,
            max_namespace_entries: MAX_FEED_ITEMS * 128,
        };
        let doc = parse_xml(bytes, limits).map_err(|error| match error.kind {
            XmlErrorKind::ResourceLimit(_) => FeedError::Limit,
            _ => FeedError::InvalidXml,
        })?;
        let root = doc.node(doc.root()).ok_or(FeedError::InvalidXml)?;
        if !root.name.namespace.is_empty() || root.name.local != "rss"
            || root.attribute("", "version").is_none_or(|attribute| attribute.value != "2.0")
            || root.children.len() != 1
        { return Err(FeedError::SchemaDrift); }
        let channel_index = root.children[0];
        let channel = doc.node(channel_index).ok_or(FeedError::InvalidXml)?;
        if !channel.name.namespace.is_empty() || channel.name.local != "channel" { return Err(FeedError::SchemaDrift); }
        let mut item_nodes = Vec::new();
        for &child in &channel.children {
            let node = doc.node(child).ok_or(FeedError::InvalidXml)?;
            if node.name.namespace.is_empty() && node.name.local == "item" { item_nodes.push(child); }
            else if !channel_metadata(node) { return Err(FeedError::SchemaDrift); }
        }
        if item_nodes.len() > MAX_FEED_ITEMS { return Err(FeedError::Limit); }
        let mut items = Vec::new();
        let mut gaps = Vec::new();
        let mut source_order = Vec::new();
        for (index, node) in item_nodes.into_iter().enumerate() {
            let record = index as u64 + 1;
            let location = locator(&doc, node, record).map_err(|_| FeedError::InvalidXml)?;
            let retrieved_at = capture.retrieved_at;
            let parsed = item(&doc, node, record).and_then(|item| {
                if item.publication.instant > retrieved_at || item.updated.instant > retrieved_at {
                    return Err(FeedGapReason::DatedAfterCapture);
                }
                Ok(item)
            });
            match parsed {
                Ok(item) => {
                    source_order.push(FeedOrderEntry::Item {
                        filing_id: item.filing_id.clone(), status: item.status.clone(), record,
                    });
                    items.push(item);
                }
                Err(reason) => {
                    let raw = doc.raw(&location.bytes).ok_or(FeedError::InvalidXml)?;
                    gaps.push(FeedGap { locator: location, reason, raw_digest: hash(raw.as_bytes()) });
                    source_order.push(FeedOrderEntry::Gap { record });
                }
            }
        }
        let item_pins: BTreeSet<_> = items.iter().map(FeedItem::inventory_fingerprint).collect();
        let gap_pins: BTreeSet<_> = gaps.iter().map(FeedGap::inventory_fingerprint).collect();
        let mut inventory = b"fpline.ecollection-inventory/1\0".to_vec();
        inventory.extend_from_slice(&(item_pins.len() as u64).to_le_bytes());
        for pin in item_pins { inventory.extend_from_slice(pin.as_bytes()); }
        inventory.extend_from_slice(&(gap_pins.len() as u64).to_le_bytes());
        for pin in gap_pins { inventory.extend_from_slice(pin.as_bytes()); }
        let inventory_digest = hash(&inventory);
        let mut out = b"fpline.ecollection-capture/1\0".to_vec();
        put_text(&mut out, ECOLLECTION_PARSER_ID);
        out.extend_from_slice(parser_fingerprint().as_bytes());
        out.extend_from_slice(capture.source_sha256.as_bytes());
        out.extend_from_slice(&capture.retrieved_at.unix_seconds().to_le_bytes());
        match capture.feed_scope {
            FeedScope::Current => out.push(0),
            FeedScope::Month { year, month } => {
                out.push(1); out.extend_from_slice(&year.to_le_bytes()); out.push(month);
            }
        }
        put_blob(&mut out, &capture.decision.world.to_canonical_bytes());
        put_text(&mut out, capture.decision.context.as_str());
        put_text(&mut out, capture.decision.principal.as_str());
        out.extend_from_slice(capture.decision.observation_policy.as_bytes());
        out.extend_from_slice(admission.as_bytes());
        out.extend_from_slice(inventory_digest.as_bytes());
        Ok(Self { capture, items, gaps, source_order, inventory_digest, digest: hash(&out) })
    }
}

fn channel_metadata(node: &XmlNode) -> bool {
    if node.name.namespace == ATOM_NAMESPACE && node.name.local == "link" { return true; }
    node.name.namespace.is_empty() && matches!(node.name.local.as_str(),
        "title" | "link" | "description" | "language" | "copyright" | "managingEditor"
        | "webMaster" | "pubDate" | "lastBuildDate" | "category" | "generator" | "docs"
        | "ttl" | "image" | "rating" | "textInput" | "skipHours" | "skipDays")
}

fn item(doc: &XmlDocument<'_>, index: usize, record: u64) -> Result<FeedItem, FeedGapReason> {
    let node = xml_node(doc, index)?;
    for &child in &node.children {
        let child = xml_node(doc, child)?;
        let recognized = (child.name.namespace.is_empty() && matches!(child.name.local.as_str(),
            "guid" | "link" | "title" | "description" | "pubDate" | "category" | "author"
            | "comments" | "enclosure" | "source"))
            || (child.name.namespace == ATOM_NAMESPACE && child.name.local == "updated")
            || (child.name.namespace == FERC_NAMESPACE && child.name.local == "xbrlFiling");
        if !recognized { return Err(FeedGapReason::UnexpectedField); }
    }
    let guid = child_text(doc, index, "", "guid")?;
    if guid.is_empty() || guid.len() > 256 || guid.chars().any(char::is_control) {
        return Err(FeedGapReason::InvalidIdentifier);
    }
    let title = child_text(doc, index, "", "title")?;
    if title.is_empty() { return Err(FeedGapReason::MissingField("title")); }
    let pub_index = one_child(doc, index, "", "pubDate")?;
    let pub_raw = simple_text(doc, pub_index)?;
    let publication = FeedTimestamp { instant: rss_time(&pub_raw)?, raw: pub_raw, locator: locator(doc, pub_index, record)? };
    let updated_index = one_child(doc, index, ATOM_NAMESPACE, "updated")?;
    let updated_raw = simple_text(doc, updated_index)?;
    let updated = FeedTimestamp { instant: atom_time(&updated_raw)?, raw: updated_raw, locator: locator(doc, updated_index, record)? };
    let filing_index = one_child(doc, index, FERC_NAMESPACE, "xbrlFiling")?;
    let filing = xml_node(doc, filing_index)?;
    let mut metadata = BTreeMap::new();
    let mut files = Vec::new();
    for &child in &filing.children {
        let field = xml_node(doc, child)?;
        if field.name.namespace != FERC_NAMESPACE { return Err(FeedGapReason::UnexpectedField); }
        if field.name.local == "xbrlFile" {
            if files.len() >= MAX_FEED_FILES { return Err(FeedGapReason::Limit); }
            files.push(file(doc, child, record)?);
        } else {
            let Some(&name) = FERC_FIELDS.iter().find(|name| **name == field.name.local.as_str()) else {
                return Err(FeedGapReason::UnexpectedField);
            };
            if metadata.insert(name.to_owned(), simple_text(doc, child)?).is_some() {
                return Err(FeedGapReason::DuplicateField(name));
            }
        }
    }
    // Keep even empty optional source fields in metadata; only coordinates
    // used as identifiers or times require nonempty values below.
    let value = |name: &'static str| metadata.get(name).cloned().ok_or(FeedGapReason::MissingField(name));
    let filing_id = value("FilingID")?;
    let cid = value("CID")?;
    if !positive_id(&filing_id) || cid.len() != 7 || !cid.starts_with('C')
        || !cid.as_bytes()[1..].iter().all(u8::is_ascii_digit) {
        return Err(FeedGapReason::InvalidIdentifier);
    }
    let form_name = value("FormName")?;
    let form = form(&form_name)?;
    let year_raw = value("Year")?;
    if year_raw.len() != 4 || !year_raw.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(FeedGapReason::InvalidPeriod);
    }
    let year = year_raw.parse::<i32>().map_err(|_| FeedGapReason::InvalidPeriod)?;
    if !(1900..=9999).contains(&year) { return Err(FeedGapReason::InvalidPeriod); }
    let period_name = value("Period")?;
    let period = match period_name.as_str() {
        "Q1" => FeedPeriod::Quarter(1), "Q2" => FeedPeriod::Quarter(2),
        "Q3" => FeedPeriod::Quarter(3), "Q4" => FeedPeriod::Quarter(4),
        "Annual" => FeedPeriod::Annual,
        _ => return Err(FeedGapReason::InvalidPeriod),
    };
    let status = value("Status")?;
    let submitted_on = value("SubmittedOn")?;
    if status.is_empty() || status.len() > 128 || submitted_on.is_empty() {
        return Err(FeedGapReason::MissingField("Status/SubmittedOn"));
    }
    if !files.iter().any(|file| file.kind == FeedFileKind::XbrlInstance) {
        return Err(FeedGapReason::MissingField("XBRL_INSTANCE_FILE"));
    }
    if form.downloads_in_scope() && !files.iter().any(|file| file.kind == FeedFileKind::HtmlRendering) {
        return Err(FeedGapReason::MissingField("HTML_RENDERING"));
    }
    let location = locator(doc, index, record)?;
    let raw_xml = doc.raw(&location.bytes).ok_or(FeedGapReason::UnexpectedField)?.to_owned();
    Ok(FeedItem { filing_id, guid, title, cid, form, form_name, year, period, period_name,
        status, source_class: FeedSourceClass::Unknown, publication, updated, submitted_on,
        metadata, files, locator: location, raw_xml })
}

fn xml_node<'a, 's>(doc: &'a XmlDocument<'s>, index: usize) -> Result<&'a XmlNode, FeedGapReason> {
    doc.node(index).ok_or(FeedGapReason::UnexpectedField)
}
fn one_child(doc: &XmlDocument<'_>, index: usize, namespace: &str, local: &'static str) -> Result<usize, FeedGapReason> {
    let mut found = None;
    for &child in &xml_node(doc, index)?.children {
        let item = xml_node(doc, child)?;
        if item.name.namespace == namespace
            && item.name.local == local
            && found.replace(child).is_some()
        {
            return Err(FeedGapReason::DuplicateField(local));
        }
    }
    found.ok_or(FeedGapReason::MissingField(local))
}
fn child_text(doc: &XmlDocument<'_>, index: usize, namespace: &str, local: &'static str) -> Result<String, FeedGapReason> {
    simple_text(doc, one_child(doc, index, namespace, local)?)
}
fn simple_text(doc: &XmlDocument<'_>, index: usize) -> Result<String, FeedGapReason> {
    if !xml_node(doc, index)?.children.is_empty() { return Err(FeedGapReason::UnexpectedField); }
    let text = doc.text_content(index).map_err(|_| FeedGapReason::Limit)?;
    if text.len() > MAX_FEED_FIELD_BYTES { return Err(FeedGapReason::Limit); }
    Ok(text)
}
fn locator(doc: &XmlDocument<'_>, index: usize, record: u64) -> Result<FeedLocator, FeedGapReason> {
    Ok(FeedLocator { record, bytes: xml_node(doc, index)?.range.clone(),
        path: doc.element_path(index).ok_or(FeedGapReason::UnexpectedField)? })
}

fn form(raw: &str) -> Result<FeedForm, FeedGapReason> {
    Ok(match raw {
        "Form 1" => FeedForm::Form1,
        "Form 1F" | "Form 1-F" => FeedForm::Form1F,
        "Form 2" => FeedForm::Form2,
        "Form 2A" | "Form 2-A" => FeedForm::Form2A,
        "Form 3Q Gas" | "Form 3-Q Gas" => FeedForm::Form3QGas,
        "Form 3Q Electric" | "Form 3-Q Electric" => FeedForm::Form3QElectric,
        "Form 6" => FeedForm::Form6,
        "Form 6Q" | "Form 6-Q" => FeedForm::Form6Q,
        "Form 60" => FeedForm::Form60,
        "Form 714" => FeedForm::Form714,
        _ => return Err(FeedGapReason::UnknownForm),
    })
}
fn positive_id(value: &str) -> bool {
    !value.is_empty() && value.len() <= 20 && !value.starts_with('0')
        && value.bytes().all(|byte| byte.is_ascii_digit()) && value.parse::<u64>().is_ok()
}
fn file(doc: &XmlDocument<'_>, index: usize, record: u64) -> Result<FeedFile, FeedGapReason> {
    let node = xml_node(doc, index)?;
    if !node.children.is_empty() || node.attributes.iter().any(|attribute|
        !attribute.name.namespace.is_empty() || !matches!(attribute.name.local.as_str(), "file" | "type" | "url" | "availability")) {
        return Err(FeedGapReason::InvalidDescriptor);
    }
    let attribute = |name| node.attribute("", name).map(|attribute| attribute.value.clone())
        .filter(|value| !value.is_empty() && value.len() <= MAX_FEED_FIELD_BYTES)
        .ok_or(FeedGapReason::InvalidDescriptor);
    let name = attribute("file")?;
    let kind = match attribute("type")?.as_str() {
        "XBRL_INSTANCE_FILE" => FeedFileKind::XbrlInstance,
        "HTML_RENDERING" => FeedFileKind::HtmlRendering,
        other => FeedFileKind::Other(other.to_owned()),
    };
    let url = attribute("url")?;
    if !safe_download(&url, &name, &kind) { return Err(FeedGapReason::UnsafeDownloadUrl); }
    Ok(FeedFile { name, kind, url, availability: attribute("availability")?, locator: locator(doc, index, record)? })
}

/// Bounded official endpoint profile. It authorizes no request and never
/// resolves redirects. Userinfo, ports, encoded paths, path traversal, fragment
/// or extra query parameters, and a mismatched descriptor filename all refuse.
fn safe_download(url: &str, name: &str, kind: &FeedFileKind) -> bool {
    if !safe_filename(name) || !url.is_ascii() || url.len() > MAX_FEED_FIELD_BYTES { return false; }
    let Some(rest) = url.strip_prefix("https://") else { return false; };
    let Some((host, path_query)) = rest.split_once('/') else { return false; };
    if !host.eq_ignore_ascii_case("ecollection.ferc.gov") { return false; }
    let Some((path, query)) = path_query.split_once('?') else { return false; };
    let parts: Vec<_> = path.split('/').collect();
    if parts.len() != 4 || parts[0] != "api" || parts[1] != "DownloadDocument"
        || !positive_id(parts[2]) || !positive_id(parts[3]) { return false; }
    match kind {
        FeedFileKind::XbrlInstance if parts[3] != "1" => return false,
        FeedFileKind::HtmlRendering if parts[3] != "3" => return false,
        _ => {},
    }
    let Some(encoded) = query.strip_prefix("filename=") else { return false; };
    if encoded.contains(['&', '#', '?', '+']) { return false; }
    let Some(decoded) = decode_filename(encoded) else { return false; };
    decoded == name && safe_filename(&decoded)
}
fn safe_filename(value: &str) -> bool {
    !value.is_empty() && value.len() <= 1024 && !value.contains("..")
        && value.bytes().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.' | b' ' | b'(' | b')'))
}
fn decode_filename(value: &str) -> Option<String> {
    let bytes = value.as_bytes();
    let mut result = Vec::new();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' {
            let high = hex(*bytes.get(index + 1)?)?;
            let low = hex(*bytes.get(index + 2)?)?;
            result.push(high * 16 + low); index += 3;
        } else { result.push(bytes[index]); index += 1; }
    }
    String::from_utf8(result).ok()
}
fn hex(byte: u8) -> Option<u8> {
    match byte { b'0'..=b'9' => Some(byte - b'0'), b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10), _ => None }
}

fn rss_time(raw: &str) -> Result<Instant, FeedGapReason> {
    if !raw.is_ascii() || raw.len() > 128 { return Err(FeedGapReason::InvalidTimestamp); }
    let fields: Vec<_> = raw.split_ascii_whitespace().collect();
    let (weekday, fields) = match fields.len() {
        6 => (Some(fields[0]), &fields[1..]),
        5 => (None, fields.as_slice()),
        _ => return Err(FeedGapReason::InvalidTimestamp),
    };
    let day = number(fields[0])?;
    let month = match fields[1] {
        "Jan" => 1, "Feb" => 2, "Mar" => 3, "Apr" => 4, "May" => 5, "Jun" => 6,
        "Jul" => 7, "Aug" => 8, "Sep" => 9, "Oct" => 10, "Nov" => 11, "Dec" => 12,
        _ => return Err(FeedGapReason::InvalidTimestamp),
    };
    if fields[2].len() != 4 { return Err(FeedGapReason::InvalidTimestamp); }
    let year = fields[2].parse::<i32>().map_err(|_| FeedGapReason::InvalidTimestamp)?;
    let date = CivilDate::new(year, month, day).map_err(|_| FeedGapReason::InvalidTimestamp)?;
    if let Some(weekday) = weekday {
        let expected = ["Thu,", "Fri,", "Sat,", "Sun,", "Mon,", "Tue,", "Wed,"][date.unix_days().rem_euclid(7) as usize];
        if weekday != expected { return Err(FeedGapReason::InvalidTimestamp); }
    }
    let (hour, minute, second) = clock(fields[3])?;
    let offset = match fields[4] {
        "GMT" | "UTC" | "UT" | "Z" => 0,
        value => offset(value, false)?,
    };
    utc(date, hour, minute, second, offset)
}
fn atom_time(raw: &str) -> Result<Instant, FeedGapReason> {
    if !raw.is_ascii() || !matches!(raw.len(), 20 | 25)
        || raw.as_bytes()[4] != b'-' || raw.as_bytes()[7] != b'-'
        || raw.as_bytes()[10] != b'T' { return Err(FeedGapReason::InvalidTimestamp); }
    let year = raw[..4].parse::<i32>().map_err(|_| FeedGapReason::InvalidTimestamp)?;
    let date = CivilDate::new(year, number(&raw[5..7])?, number(&raw[8..10])?)
        .map_err(|_| FeedGapReason::InvalidTimestamp)?;
    let (hour, minute, second) = clock(&raw[11..19])?;
    let offset = if &raw[19..] == "Z" { 0 } else { offset(&raw[19..], true)? };
    utc(date, hour, minute, second, offset)
}
fn number(raw: &str) -> Result<u8, FeedGapReason> {
    if raw.is_empty() || !raw.bytes().all(|byte| byte.is_ascii_digit()) { return Err(FeedGapReason::InvalidTimestamp); }
    raw.parse().map_err(|_| FeedGapReason::InvalidTimestamp)
}
fn clock(raw: &str) -> Result<(u8, u8, u8), FeedGapReason> {
    if raw.len() != 8 || raw.as_bytes()[2] != b':' || raw.as_bytes()[5] != b':' {
        return Err(FeedGapReason::InvalidTimestamp);
    }
    Ok((number(&raw[..2])?, number(&raw[3..5])?, number(&raw[6..8])?))
}
fn offset(raw: &str, colon: bool) -> Result<i64, FeedGapReason> {
    let required = if colon { 6 } else { 5 };
    if raw.len() != required || !matches!(raw.as_bytes()[0], b'+' | b'-')
        || (colon && raw.as_bytes()[3] != b':') { return Err(FeedGapReason::InvalidTimestamp); }
    let hour = number(&raw[1..3])?;
    let minute = number(if colon { &raw[4..6] } else { &raw[3..5] })?;
    if hour > 23 || minute > 59 || (hour == 0 && minute == 0 && raw.starts_with('-')) {
        return Err(FeedGapReason::InvalidTimestamp);
    }
    let seconds = i64::from(hour) * 3600 + i64::from(minute) * 60;
    Ok(if raw.starts_with('-') { -seconds } else { seconds })
}
fn utc(date: CivilDate, hour: u8, minute: u8, second: u8, offset: i64) -> Result<Instant, FeedGapReason> {
    Instant::from_utc(date, hour, minute, second).and_then(|instant| instant.checked_add_seconds(-offset))
        .map_err(|_| FeedGapReason::InvalidTimestamp)
}
