#![allow(dead_code)]
//! Synthetic examples of the official report/manifest wire profiles. These
//! deliberately invented observations are neither live captures nor oracles.
use fpline_claim::SourceSha256;
use fpline_core::{Digest, hash::sha256_bytes};

pub fn sha(bytes: &[u8]) -> SourceSha256 {
    SourceSha256::parse_hex(&Digest::from_bytes(sha256_bytes(bytes)).to_hex()).unwrap()
}
pub fn report() -> Vec<Vec<String>> {
    let mut rows = vec![
        vec!["Energy Information Administration".to_owned()],
        vec!["Working Gas in Underground Storage, Lower 48".to_owned()],
        vec!["Released: December 3, 2026 at 10:30 a.m. (eastern time) for the Week Ending November 27, 2026".to_owned()],
        vec!["Next Release: December 10, 2026".to_owned()],
    ];
    let mut header = vec![String::new(); 14];
    header[0] = "Region".into();
    header[1] = "Stocks in billion (Bcf)".into();
    header[13] = "Historical Comparisons".into();
    rows.push(header);
    let mut header = vec![String::new(); 20];
    header[13] = "Year Ago (11/27/25)".into();
    header[19] = "5-Year (2021-25) Average".into();
    rows.push(header);
    let mut header = vec![String::new(); 23];
    for (index, value) in [(1, "27-Nov-26"), (4, "20-Nov-26"), (7, "net change (Bcf)"),
        (10, "implied flow (Bcf)"), (13, "stocks (Bcf)"), (16, "% change"),
        (19, "stocks (Bcf)"), (22, "% change")] {
        header[index] = value.to_owned();
    }
    rows.push(header);
    for (region, current, previous) in [
        ("East", "1,234.50", "1,200.25"), ("Midwest", "200", "205"),
        ("Mountain", "300", "305"), ("Pacific", "400", "405"),
        ("South Central", "500", "505"), ("   Salt", "200", "205"),
        ("   Nonsalt", "300", "300"), ("Total", "2,634.50", "2,620.25"),
    ] {
        let mut row = vec![String::new(); 26];
        row[0] = region.into(); row[1] = current.into(); row[4] = previous.into();
        for (index, value) in [(7, "34.25"), (10, "33.25"), (13, "1,000"),
            (16, "23.45"), (19, "1,100"), (22, "12.23")] {
            row[index] = value.into();
        }
        rows.push(row);
    }
    rows.push(vec!["Note: Synthetic parser fixture; these numbers are invented.".into()]);
    rows.push(vec!["No publication evidence or official observation is supplied.".into()]);
    rows
}
pub fn csv(rows: &[Vec<String>]) -> Vec<u8> {
    let mut out = String::new();
    for row in rows {
        for (index, field) in row.iter().enumerate() {
            if index != 0 { out.push(','); }
            if field.contains([',', '"', '\r', '\n']) {
                out.push('"'); out.push_str(&field.replace('"', "\"\"")); out.push('"');
            } else { out.push_str(field); }
        }
        out.push_str("\r\n");
    }
    out.into_bytes()
}
pub fn dataset(id: &str) -> String {
    format!(r#""{id}":{{"last_updated":"2026-12-03T16:13:51-05:00","category_id":"123","name":"Synthetic {id}","data_set":"{id}","identifier":"{id}","title":"Synthetic {id}","publisher":"Synthetic test publisher","accessLevel":"public","accessLevelComment":"Independent source admission still required","accessURL":"https://www.eia.gov/opendata/bulk/{id}.zip","modified":"2026-12-03T21:13:51Z","x-extra":{{"retained":"yes"}}}}"#)
}
pub fn manifest(ids: &[&str]) -> Vec<u8> {
    format!("{{\"dataset\":{{{}}}}}", ids.iter().map(|id| dataset(id)).collect::<Vec<_>>().join(",")).into_bytes()
}

/// Synthetic admission witnesses and rights for history tests only.
pub mod history {
    use super::sha;
    use fpline_claim::*;
    use fpline_core::{Digest, WorldId, hash::hash};
    use fpline_harvest::eia::*;
    use fpline_time::{AvailabilityTime, CivilDate, Instant, TimeInterval};
    use fpline_units::RuntimeId;
    use std::collections::{BTreeMap, BTreeSet};

    pub fn id(value: &str) -> ScopeId { ScopeId::parse(value).unwrap() }
    pub fn at(n: i64) -> Instant { Instant::from_unix_seconds(1_800_000_000 + n) }
    pub fn world() -> WorldId { WorldId::parse("shp.eiafixture").unwrap() }
    pub fn date(month: u8, day: u8) -> CivilDate { CivilDate::new(2026, month, day).unwrap() }
    pub fn cut(sequence: u64, n: i64) -> QueryCut {
        QueryCut::new(RuntimeId::parse("anc_eia_test").unwrap(), sequence, at(n)).unwrap()
    }
    pub fn right(source: SourceSha256) -> SourceRights {
        SourceRights { source: Digest::from_bytes(*source.as_bytes()), terms: hash(b"synthetic EIA terms") }
    }
    pub fn capture(bytes: &[u8], revision: u64, n: i64) -> WngsrCapture {
        let source_sha256 = sha(bytes);
        let revision_source = sha(b"synthetic EIA issuer-order evidence");
        let publication_source = sha(b"synthetic EIA publication evidence");
        WngsrCapture {
            source_sha256, revision, revision_source,
            publication: AvailabilityTime::at(at(n)), publication_source, retrieved_at: at(n),
            scope: FilingDecisionScope {
                world: world(), context: id("eia-authority"), principal: id("decider"),
                observation_policy: hash(b"synthetic EIA observation policy"),
            },
            admission: FilingAdmission {
                sequence: revision, ordinal: 0, available_to_decider: AvailabilityTime::at(at(n)),
                witness: hash(format!("synthetic EIA witness {revision}/{n}").as_bytes()),
                restrictions: SourceRestrictions {
                    label: Label::public(),
                    rights: RightsManifest::new([source_sha256, revision_source, publication_source].map(right)).unwrap(),
                },
            },
        }
    }
    pub fn snapshot(bytes: &[u8], revision: u64, n: i64) -> WngsrSnapshot {
        WngsrSnapshot::parse(bytes, capture(bytes, revision, n)).unwrap()
    }
    pub fn next_report() -> Vec<Vec<String>> {
        let mut rows = super::report();
        rows[2][0] = "Released: December 10, 2026 at 10:30 a.m. (eastern time) for the Week Ending December 4, 2026".into();
        rows[3][0] = "Next Release: December 17, 2026".into();
        rows[5][13] = "Year Ago (12/04/25)".into();
        rows[6][1] = "4-Dec-26".into(); rows[6][4] = "27-Nov-26".into();
        rows[7][1] = "1,300".into(); rows[7][4] = "1,250".into();
        rows
    }
    pub struct Disclosure {
        pub policy: DisclosurePolicy,
        pub viewer: ViewerContext,
        pub usage: DisclosureUse,
        pub grants: Vec<RightsGrant>,
    }
    impl Disclosure {
        pub fn new(snapshots: &[WngsrSnapshot]) -> Self {
            let rights: BTreeSet<_> = snapshots.iter().flat_map(|snapshot| {
                snapshot.capture().admission.restrictions.rights.sources().iter().copied()
            }).collect();
            let recipient = Recipient::Principal(id("reader"));
            let purpose = id("analysis");
            let venue = DisclosureVenue::Internal(id("fixture"));
            let fields = BTreeSet::from([id(WNGSR_SERIES_FIELD)]);
            let grants: Vec<_> = rights.iter().enumerate().map(|(index, source)| RightsGrant {
                id: id(&format!("eia-grant-{index}")), source: *source, world: world(),
                recipients: BTreeSet::from([recipient.clone()]), purposes: BTreeSet::from([purpose.clone()]),
                venues: BTreeSet::from([venue.clone()]),
                forms: BTreeSet::from([DisclosureForm::TypedValue, DisclosureForm::FreeText]),
                fields: fields.clone(), byte_objects: BTreeSet::new(), reconstruction_inputs: BTreeSet::new(),
                required_conditions: BTreeSet::new(), validity: TimeInterval::new(at(-1000), at(10000)).unwrap(),
            }).collect();
            let sources = rights.into_iter().map(|source| {
                (source, SourceUse { fields: fields.clone(), ..SourceUse::default() })
            }).collect::<BTreeMap<_, _>>();
            Self {
                policy: DisclosurePolicy::new(1, vec![(world(), Label::public())], vec![], grants.clone()).unwrap(),
                viewer: ViewerContext::from_resolved(world(), recipient, purpose, at(100)),
                usage: DisclosureUse { venue, form: DisclosureForm::TypedValue, sources }, grants,
            }
        }
        pub fn context(&self) -> ViewContext<'_> {
            ViewContext { viewer: &self.viewer, policy: &self.policy, usage: &self.usage }
        }
        pub fn replace_grants(&mut self) {
            self.policy = DisclosurePolicy::new(self.policy.epoch() + 1,
                vec![(world(), Label::public())], vec![], self.grants.clone()).unwrap();
        }
    }
    pub fn visible(value: Projected<Result<WngsrSeriesView, WngsrHistoryError>>) -> WngsrSeriesView {
        match value {
            Projected::Visible(Ok(value)) => value,
            other => panic!("expected WNGSR series, got {other:?}"),
        }
    }
}
