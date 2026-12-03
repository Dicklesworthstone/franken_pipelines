#![allow(dead_code)]
// All authority, schema evidence, grants and publication times here are
// synthetic. Tests never qualify the real source excerpts as official captures.
use fpline_claim::*;
use fpline_core::{
    Digest, WorldId,
    hash::{hash, sha256_bytes},
};
use fpline_harvest::cer::*;
use fpline_time::{AvailabilityTime, CivilDate, Instant, TimeInterval};
use fpline_units::RuntimeId;
use std::collections::{BTreeMap, BTreeSet};

pub const HEADER: &str = "Date,Day,Month,Year,Company,Pipeline,Key Point,Latitude,Longitude,Direction Of Flow,Trade Type,Capacity (1000 m3/d),Throughput (1000 m3/d),Throughput (GJ/d)\r\n";
pub fn id(value: &str) -> ScopeId {
    ScopeId::parse(value).unwrap()
}
pub fn sha(bytes: &[u8]) -> SourceSha256 {
    SourceSha256::parse_hex(&Digest::from_bytes(sha256_bytes(bytes)).to_hex()).unwrap()
}
pub fn at(n: i64) -> Instant {
    Instant::from_unix_seconds(1_800_000_000 + n)
}
pub fn date(day: u8) -> CivilDate {
    CivilDate::new(2026, 1, day).unwrap()
}
pub fn cut(sequence: u64, n: i64) -> QueryCut {
    QueryCut::new(RuntimeId::parse("anc_cer_test").unwrap(), sequence, at(n)).unwrap()
}
pub fn world() -> WorldId {
    WorldId::parse("shp.cerfixture").unwrap()
}
pub fn row(day: u8, volume: &str, energy: &str) -> String {
    format!(
        "2026-01-{day:02},{day},1,2026,Synthetic CER fixture company,Synthetic pipeline,Fixture Border,49,-100,South,Export,100,{volume},{energy}\r\n"
    )
}
pub fn csv(rows: &[String]) -> Vec<u8> {
    format!("{HEADER}{}", rows.concat()).into_bytes()
}
pub fn capture(bytes: &[u8], revision: u64, n: i64) -> CerCapture {
    let raw = sha(bytes);
    let schema = sha(b"synthetic CER schema evidence");
    let revision_source = sha(b"synthetic revision evidence");
    let publication_source = sha(b"synthetic publication evidence");
    let rights =
        RightsManifest::new([raw, schema, revision_source, publication_source].map(right)).unwrap();
    CerCapture {
        source_key: "cer.throughput.synthetic".into(),
        source_sha256: raw,
        revision,
        revision_source,
        publication: AvailabilityTime::at(at(n)),
        publication_source,
        retrieved_at: at(n),
        scope: FilingDecisionScope {
            world: world(),
            context: id("cer-authority"),
            principal: id("decider"),
            observation_policy: hash(b"synthetic policy"),
        },
        admission: FilingAdmission {
            sequence: revision,
            ordinal: 0,
            available_to_decider: AvailabilityTime::at(at(n)),
            witness: hash(format!("synthetic witness {revision}/{n}").as_bytes()),
            restrictions: SourceRestrictions {
                label: Label::public(),
                rights,
            },
        },
    }
}
pub fn schema() -> CerGasSchema {
    CerGasSchema::published_gas_v1(sha(b"synthetic CER schema evidence")).unwrap()
}
pub fn snapshot(bytes: &[u8], revision: u64, n: i64) -> CerGasSnapshot {
    CerGasSnapshot::parse(bytes, schema(), capture(bytes, revision, n)).unwrap()
}
pub fn right(source: SourceSha256) -> SourceRights {
    SourceRights {
        source: Digest::from_bytes(*source.as_bytes()),
        terms: hash(b"synthetic fixture terms"),
    }
}
pub struct Disclosure {
    pub policy: DisclosurePolicy,
    pub viewer: ViewerContext,
    pub usage: DisclosureUse,
    pub grants: Vec<RightsGrant>,
}
impl Disclosure {
    pub fn new(snapshots: &[CerGasSnapshot]) -> Self {
        let rights: BTreeSet<_> = snapshots
            .iter()
            .flat_map(|s| {
                s.capture()
                    .admission
                    .restrictions
                    .rights
                    .sources()
                    .iter()
                    .copied()
            })
            .collect();
        let recipient = Recipient::Principal(id("reader"));
        let purpose = id("analysis");
        let venue = DisclosureVenue::Internal(id("fixture"));
        let fields = BTreeSet::from([id(CER_GAS_SERIES_FIELD)]);
        let grants: Vec<_> = rights
            .iter()
            .enumerate()
            .map(|(index, source)| RightsGrant {
                id: id(&format!("cer-grant-{index}")),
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
            })
            .collect();
        let sources = rights
            .into_iter()
            .map(|source| {
                (
                    source,
                    SourceUse {
                        fields: fields.clone(),
                        ..SourceUse::default()
                    },
                )
            })
            .collect::<BTreeMap<_, _>>();
        Self {
            policy: DisclosurePolicy::new(
                1,
                vec![(world(), Label::public())],
                vec![],
                grants.clone(),
            )
            .unwrap(),
            viewer: ViewerContext::from_resolved(world(), recipient, purpose, at(100)),
            usage: DisclosureUse {
                venue,
                form: DisclosureForm::TypedValue,
                sources,
            },
            grants,
        }
    }
    pub fn context(&self) -> ViewContext<'_> {
        ViewContext {
            viewer: &self.viewer,
            policy: &self.policy,
            usage: &self.usage,
        }
    }
    pub fn replace_grants(&mut self) {
        self.policy = DisclosurePolicy::new(
            2,
            vec![(world(), Label::public())],
            vec![],
            self.grants.clone(),
        )
        .unwrap();
    }
}
pub fn visible(value: Projected<Result<CerSeriesSnapshot, CerError>>) -> CerSeriesSnapshot {
    match value {
        Projected::Visible(Ok(value)) => value,
        other => panic!("expected series, got {other:?}"),
    }
}
