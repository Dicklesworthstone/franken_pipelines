//! Exercise the production eCollection parser using exact input hashes and
//! valid synthetic admission metadata. These inputs do not authenticate an
//! official capture, run a harvester or qualify governed fuzz execution.
use fpline_claim::{
    FilingAdmission, FilingDecisionScope, Label, RightsManifest, ScopeId, SourceRestrictions,
    SourceRights, SourceSha256,
};
use fpline_core::{
    Digest, WorldId,
    hash::{hash, sha256_bytes},
};
use fpline_harvest::ecollection::{FeedCapture, FeedScope, FeedSnapshot, MAX_FEED_BYTES};
use fpline_time::{AvailabilityTime, Instant};

fn id(value: &str) -> ScopeId {
    ScopeId::parse(value).expect("valid fixed synthetic scope")
}

fn metadata(data: &[u8]) -> FeedCapture {
    let source_sha256 = SourceSha256::parse_hex(
        &Digest::from_bytes(sha256_bytes(data)).to_hex()
    ).expect("SHA-256 is an exact source identity");
    let at = Instant::from_unix_seconds(1_800_000_000);
    FeedCapture {
        source_sha256,
        retrieved_at: at,
        feed_scope: FeedScope::Current,
        decision: FilingDecisionScope {
            world: WorldId::parse("shp.ecollectionfuzz").expect("valid fixed synthetic world"),
            context: id("ecollection-fuzz-authority"),
            principal: id("ecollection-fuzz-parser"),
            observation_policy: hash(b"synthetic eCollection fuzz observation policy"),
        },
        admission: FilingAdmission {
            sequence: 1,
            ordinal: 0,
            available_to_decider: AvailabilityTime::at(at),
            witness: hash(b"synthetic eCollection fuzz admission witness"),
            restrictions: SourceRestrictions {
                label: Label::public(),
                rights: RightsManifest::new([SourceRights {
                    source: Digest::from_bytes(*source_sha256.as_bytes()),
                    terms: hash(b"synthetic eCollection fuzz terms"),
                }]).expect("fixed synthetic rights manifest"),
            },
        },
    }
}

pub(crate) fn fuzz_one_input(data: &[u8]) {
    if data.len() > MAX_FEED_BYTES + 1 {
        return;
    }
    let capture = metadata(data);
    let first = FeedSnapshot::parse(data, capture.clone());
    let second = FeedSnapshot::parse(data, capture);
    assert_eq!(first, second, "RSS parsing must be deterministic");
    if let Ok(snapshot) = first {
        assert_eq!(snapshot.capture().source_sha256.as_bytes(), &sha256_bytes(data));
        for item in snapshot.items() {
            assert!(item.locator.record > 0);
            assert_eq!(
                data.get(item.locator.bytes.clone()),
                Some(item.raw_xml.as_bytes()),
                "each item must retain an exact original byte span",
            );
            for file in &item.files {
                assert!(file.locator.bytes.start >= item.locator.bytes.start);
                assert!(file.locator.bytes.end <= item.locator.bytes.end);
                assert!(data.get(file.locator.bytes.clone()).is_some());
            }
        }
        for gap in snapshot.gaps() {
            assert!(gap.locator.record > 0);
            assert!(
                data.get(gap.locator.bytes.clone()).is_some(),
                "malformed items retain bounded evidence instead of vanishing",
            );
        }
    }
}
