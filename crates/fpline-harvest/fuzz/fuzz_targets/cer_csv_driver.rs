//! Exercise the production CER CSV entry point with exact input hashes and
//! fixed, valid synthetic metadata. These admissions and seeds are parser test
//! inputs, not source qualification or an executed fuzz receipt.
use fpline_claim::{
    FilingAdmission, FilingDecisionScope, Label, RightsManifest, ScopeId, SourceRestrictions,
    SourceRights, SourceSha256,
};
use fpline_core::{
    Digest, WorldId,
    hash::{hash, sha256_bytes},
};
use fpline_harvest::cer::{CerCapture, CerGasSchema, CerGasSnapshot, MAX_CER_BYTES};
use fpline_time::{AvailabilityTime, Instant};

fn id(value: &str) -> ScopeId {
    ScopeId::parse(value).expect("valid fixed synthetic scope")
}

fn source(bytes: &[u8]) -> SourceSha256 {
    SourceSha256::parse_hex(&Digest::from_bytes(sha256_bytes(bytes)).to_hex())
        .expect("SHA-256 hex is a valid source identity")
}

fn metadata(data: &[u8]) -> (CerGasSchema, CerCapture) {
    let source_sha256 = source(data);
    let schema_source = source(b"synthetic CER fuzz schema evidence");
    let revision_source = source(b"synthetic CER fuzz issuer order");
    let publication_source = source(b"synthetic CER fuzz publication evidence");
    let at = Instant::from_unix_seconds(1_800_000_000);
    let rights = RightsManifest::new(
        [
            source_sha256,
            schema_source,
            revision_source,
            publication_source,
        ]
        .map(|source| SourceRights {
            source: Digest::from_bytes(*source.as_bytes()),
            terms: hash(b"synthetic CER fuzz terms"),
        }),
    )
    .expect("fixed synthetic rights manifest");
    let schema =
        CerGasSchema::published_gas_v1(schema_source).expect("valid published header profile");
    let capture = CerCapture {
        source_key: "cer.throughput.synthetic-fuzz".into(),
        source_sha256,
        revision: 1,
        revision_source,
        publication: AvailabilityTime::at(at),
        publication_source,
        retrieved_at: at,
        scope: FilingDecisionScope {
            world: WorldId::parse("shp.cerfuzz").expect("valid fixed synthetic world"),
            context: id("cer-fuzz-authority"),
            principal: id("cer-fuzz-parser"),
            observation_policy: hash(b"synthetic CER fuzz observation policy"),
        },
        admission: FilingAdmission {
            sequence: 1,
            ordinal: 0,
            available_to_decider: AvailabilityTime::at(at),
            witness: hash(b"synthetic CER fuzz admission witness"),
            restrictions: SourceRestrictions {
                label: Label::public(),
                rights,
            },
        },
    };
    (schema, capture)
}

pub(crate) fn fuzz_one_input(data: &[u8]) {
    // Exercise the parser's own size rejection at one byte beyond its bound.
    if data.len() > MAX_CER_BYTES + 1 {
        return;
    }
    let (schema, capture) = metadata(data);
    let first = CerGasSnapshot::parse(data, schema.clone(), capture.clone());
    let second = CerGasSnapshot::parse(data, schema, capture);
    assert_eq!(first, second, "CER parsing must be deterministic");
    if let Ok(snapshot) = first {
        assert_eq!(
            snapshot.capture().source_sha256.as_bytes(),
            &sha256_bytes(data)
        );
        assert!(
            !snapshot.rows().is_empty(),
            "an admitted snapshot must contain an observation"
        );
        for (index, row) in snapshot.rows().iter().enumerate() {
            assert_eq!(
                row.record,
                index as u64 + 1,
                "CSV records retain their original order"
            );
            assert_eq!(row.fields.len(), snapshot.schema().headers().len());
            for field in row.fields.values() {
                assert_eq!(
                    data.get(field.span.clone()),
                    Some(field.raw_token.as_bytes()),
                    "every raw token must address the exact admitted bytes"
                );
            }
            for (name, quantity) in [
                ("Throughput (1000 m3/d)", row.volume.as_ref()),
                ("Throughput (GJ/d)", row.energy.as_ref()),
                ("Capacity (1000 m3/d)", row.capacity_volume.as_ref()),
            ] {
                if let Some(quantity) = quantity {
                    let field = row
                        .fields
                        .get(name)
                        .expect("quantity belongs to a retained source field");
                    assert_eq!(quantity.raw_token(), field.raw_token);
                    assert_eq!(quantity.source_text(), field.value);
                }
            }
        }
    }
}
