#![allow(dead_code)]
// All decision scopes, rights, admissions and generated filings below are
// synthetic test inputs. They do not authenticate a source or execute a harvest.
use fpline_claim::*;
use fpline_core::{
    Digest, WorldId,
    hash::{hash, sha256_bytes},
};
use fpline_harvest::ecollection::*;
use fpline_time::{AvailabilityTime, Instant, TimeInterval};
use fpline_units::RuntimeId;
use std::collections::{BTreeMap, BTreeSet};

pub fn id(value: &str) -> ScopeId {
    ScopeId::parse(value).unwrap()
}

pub fn sha(bytes: &[u8]) -> SourceSha256 {
    SourceSha256::parse_hex(&Digest::from_bytes(sha256_bytes(bytes)).to_hex()).unwrap()
}

pub fn at(n: i64) -> Instant {
    Instant::from_unix_seconds(1_800_000_000 + n)
}

pub fn world() -> WorldId {
    WorldId::parse("shp.ecollectionfixture").unwrap()
}

pub fn cut(sequence: u64, n: i64) -> QueryCut {
    QueryCut::new(RuntimeId::parse("anc_ecollection_test").unwrap(), sequence, at(n)).unwrap()
}

pub fn right(source: SourceSha256) -> SourceRights {
    SourceRights {
        source: Digest::from_bytes(*source.as_bytes()),
        terms: hash(b"synthetic eCollection fixture terms"),
    }
}

pub fn capture(bytes: &[u8], sequence: u64, n: i64, feed_scope: FeedScope) -> FeedCapture {
    let source_sha256 = sha(bytes);
    FeedCapture {
        source_sha256,
        retrieved_at: at(n),
        feed_scope,
        decision: FilingDecisionScope {
            world: world(),
            context: id("ecollection-authority"),
            principal: id("decider"),
            observation_policy: hash(b"synthetic eCollection observation policy"),
        },
        admission: FilingAdmission {
            sequence,
            ordinal: 0,
            available_to_decider: AvailabilityTime::at(at(n)),
            witness: hash(format!("synthetic eCollection witness {sequence}/{n}").as_bytes()),
            restrictions: SourceRestrictions {
                label: Label::public(),
                rights: RightsManifest::new([right(source_sha256)]).unwrap(),
            },
        },
    }
}

/// An invented Form 6-Q item in the actual official RSS layout, with matching
/// RFC-822 and Atom publication instants. November 1, 2026 was a Sunday.
pub fn item(filing_id: &str, published_day: u8, status: &str) -> String {
    assert!((1..=30).contains(&published_day));
    assert!(!filing_id.is_empty() && filing_id.bytes().all(|b| b.is_ascii_digit()));
    let weekday = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"]
        [usize::from(published_day - 1) % 7];
    format!(
        "<item><guid isPermaLink=\"false\">00000000-0000-0000-0000-{filing_id:0>12}</guid>\
<link>https://ferc.gov/</link><title>Synthetic eCollection fixture</title>\
<description>Synthetic item; machine links are in official descriptors.</description>\
<pubDate>{weekday}, {published_day:02} Nov 2026 12:00:00 +0000</pubDate>\
<a10:updated>2026-11-{published_day:02}T12:00:00Z</a10:updated>\
<ferc:xbrlFiling xmlns:ferc=\"https://ferc.gov\">\
<ferc:FilingID>{filing_id}</ferc:FilingID><ferc:CID>C000001</ferc:CID>\
<ferc:CpaCertRequired>False</ferc:CpaCertRequired>\
<ferc:CpaCertUploaded>False</ferc:CpaCertUploaded>\
<ferc:FormName>Form 6Q</ferc:FormName><ferc:Period>Q3</ferc:Period>\
<ferc:PrivilegedAccessionNumber></ferc:PrivilegedAccessionNumber>\
<ferc:Status>{status}</ferc:Status><ferc:SubmittedOn>11/{published_day}/2026 12:00:00 PM</ferc:SubmittedOn>\
<ferc:Year>2026</ferc:Year>\
<ferc:xbrlFile file=\"{filing_id}-C000001-Form_6Q-2026-Q3.xbrl\" type=\"XBRL_INSTANCE_FILE\" \
url=\"https://ecollection.ferc.gov/api/DownloadDocument/{filing_id}/1?filename={filing_id}-C000001-Form_6Q-2026-Q3.xbrl\" availability=\"Public\" />\
<ferc:xbrlFile file=\"{filing_id}-C000001-Form_6Q-2026-Q3.html\" type=\"HTML_RENDERING\" \
url=\"https://ecollection.ferc.gov/api/DownloadDocument/{filing_id}/3?filename={filing_id}-C000001-Form_6Q-2026-Q3.html\" availability=\"Public\" />\
</ferc:xbrlFiling></item>"
    )
}

pub fn feed(items: &[String]) -> Vec<u8> {
    format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\
<rss xmlns:a10=\"http://www.w3.org/2005/Atom\" version=\"2.0\"><channel>\
<title>Synthetic feed</title><link>https://ferc.gov/</link>\
<description>Synthetic eCollection test fixture</description>\
<category>XBRL Filings</category>{}</channel></rss>",
        items.concat()
    ).into_bytes()
}

pub fn snapshot(items: &[String], sequence: u64, n: i64, scope: FeedScope) -> FeedSnapshot {
    let bytes = feed(items);
    FeedSnapshot::parse(&bytes, capture(&bytes, sequence, n, scope)).unwrap()
}

pub struct Disclosure {
    pub policy: DisclosurePolicy,
    pub viewer: ViewerContext,
    pub usage: DisclosureUse,
    pub grants: Vec<RightsGrant>,
}

impl Disclosure {
    pub fn new(snapshots: &[FeedSnapshot]) -> Self {
        Self::from_rights(snapshots.iter().flat_map(|snapshot| {
            snapshot.capture().admission.restrictions.rights.sources().iter().copied()
        }))
    }

    pub fn from_rights(rights: impl IntoIterator<Item = SourceRights>) -> Self {
        let rights: BTreeSet<_> = rights.into_iter().collect();
        let recipient = Recipient::Principal(id("reader"));
        let purpose = id("analysis");
        let venue = DisclosureVenue::Internal(id("fixture"));
        let fields = BTreeSet::from([id(ECOLLECTION_INVENTORY_FIELD)]);
        let grants: Vec<_> = rights.iter().enumerate().map(|(index, source)| RightsGrant {
            id: id(&format!("ecollection-grant-{index}")),
            source: *source,
            world: world(),
            recipients: BTreeSet::from([recipient.clone()]),
            purposes: BTreeSet::from([purpose.clone()]),
            venues: BTreeSet::from([venue.clone()]),
            forms: BTreeSet::from([DisclosureForm::TypedValue, DisclosureForm::FreeText]),
            fields: fields.clone(),
            byte_objects: BTreeSet::new(),
            reconstruction_inputs: BTreeSet::new(),
            required_conditions: BTreeSet::new(),
            validity: TimeInterval::new(at(-1000), at(10000)).unwrap(),
        }).collect();
        let sources = rights.into_iter().map(|source| (source, SourceUse {
            fields: fields.clone(),
            ..SourceUse::default()
        })).collect::<BTreeMap<_, _>>();
        Self {
            policy: DisclosurePolicy::new(
                1, vec![(world(), Label::public())], vec![], grants.clone()
            ).unwrap(),
            viewer: ViewerContext::from_resolved(world(), recipient, purpose, at(100)),
            usage: DisclosureUse { venue, form: DisclosureForm::TypedValue, sources },
            grants,
        }
    }

    pub fn context(&self) -> ViewContext<'_> {
        ViewContext { viewer: &self.viewer, policy: &self.policy, usage: &self.usage }
    }

    pub fn replace_grants(&mut self) {
        self.policy = DisclosurePolicy::new(
            2, vec![(world(), Label::public())], vec![], self.grants.clone()
        ).unwrap();
    }
}
