//! Synthetic source-owner records. No official capture or audit is claimed.
use fpline_claim::{
    FilingAdmission, FilingExtraction, Label, RightsManifest, ScopeId, SourceRestrictions,
    SourceSha256,
};
use fpline_core::{Digest, WorldId, hash::hash};
use fpline_crosswalk::identity::*;
use fpline_time::{AvailabilityTime, Instant, TimeInterval};

fn digest(value: &str) -> Digest {
    hash(value.as_bytes())
}
fn scope(value: &str) -> ScopeId {
    ScopeId::parse(value).unwrap()
}
fn time(value: i64) -> Instant {
    Instant::from_unix_seconds(value)
}
fn sha(value: &str) -> SourceSha256 {
    SourceSha256::parse_hex(&value.repeat(32)).unwrap()
}
fn company() -> EntityRef {
    EntityRef::Company(CompanyId::parse("12345678-1234-4234-8234-123456789abc").unwrap())
}
fn admission(sequence: u64) -> FilingAdmission {
    FilingAdmission {
        sequence,
        ordinal: 0,
        available_to_decider: AvailabilityTime::at(time(20)),
        witness: digest("synthetic admission"),
        restrictions: SourceRestrictions {
            label: Label::public(),
            rights: RightsManifest::new([]).unwrap(),
        },
    }
}
fn row() -> SnapshotRowSpec {
    SnapshotRowSpec {
        world: WorldId::parse("shp.identity-unit").unwrap(),
        grain: SourceGrain::CerCompany,
        source_key: scope("synthetic.cer-company"),
        url: "https://example.invalid/company.csv".into(),
        retrieved_at: time(20),
        raw_sha256: sha("11"),
        content_digest: digest("exact source bytes"),
        schema_sha256: sha("22"),
        parser: FilingExtraction {
            parser: scope("synthetic-parser"),
            parser_version: scope("v1"),
        },
        locator: RowLocator {
            table: "company".into(),
            row: "South Bow".into(),
            column: "company_name".into(),
        },
        valid: TimeInterval::new(time(0), time(1000)).unwrap(),
        admission: admission(1),
        manifest: None,
        issuer_assertion: Some(IssuerAssertion {
            identifier: Identifier::new(
                IdentifierScheme::CerCompanyName,
                "South Bow GP (Canada) Ltd.",
            )
            .unwrap(),
            entity: company(),
        }),
    }
}
fn manifest() -> SnapshotManifestSpec {
    SnapshotManifestSpec {
        source: digest("manifest"),
        opid_sha256: sha("33"),
        county_mileage_sha256: sha("44"),
        eia176_company_sha256: sha("55"),
        vintage: scope("synthetic-2025"),
        admission: admission(1),
        review_source: digest("independent review"),
        review_admission: admission(2),
    }
}

#[test]
fn all_six_issuer_schemes_preserve_their_significant_spelling() {
    for (scheme, value) in [
        (IdentifierScheme::FercCid, "C001060"),
        (IdentifierScheme::FercDbfRespondent, "286"),
        (IdentifierScheme::PhmsaOpid, "12345"),
        (IdentifierScheme::Eia176Company, "87"),
        (
            IdentifierScheme::CerCompanyName,
            "South Bow GP (Canada) Ltd.",
        ),
        (IdentifierScheme::CerKeyPoint, "Emerson I"),
    ] {
        let id = Identifier::new(scheme, value).unwrap();
        assert_eq!(id.scheme(), scheme);
        assert_eq!(id.value(), value);
    }
    for (scheme, value) in [
        (IdentifierScheme::FercCid, "c001060"),
        (IdentifierScheme::FercCid, "C1060"),
        (IdentifierScheme::FercDbfRespondent, "0286"),
        (IdentifierScheme::PhmsaOpid, "100000"),
        (IdentifierScheme::Eia176Company, "0"),
        (IdentifierScheme::CerCompanyName, " "),
        (IdentifierScheme::CerKeyPoint, "Emerson\nI"),
    ] {
        assert!(Identifier::new(scheme, value).is_err());
    }
    assert_ne!(
        Identifier::new(IdentifierScheme::CerCompanyName, "Border").unwrap(),
        Identifier::new(IdentifierScheme::CerKeyPoint, "Border").unwrap()
    );
}
#[test]
fn company_and_point_identifiers_cannot_be_interchanged() {
    for invalid in [
        "",
        "123",
        "00000000-0000-0000-0000-000000000000",
        "12345678-1234-4234-8234-123456789ABC",
    ] {
        assert!(CompanyId::parse(invalid).is_err());
    }
    let mut wrong = row();
    wrong.issuer_assertion.as_mut().unwrap().entity =
        EntityRef::KeyPoint(KeyPointId::parse("12345678-1234-4234-8234-123456789abc").unwrap());
    assert!(SnapshotRow::from_admitted(wrong).is_err());
    let mut point = row();
    point.grain = SourceGrain::CerKeyPoint;
    point.issuer_assertion = Some(IssuerAssertion {
        identifier: Identifier::new(IdentifierScheme::CerKeyPoint, "Border").unwrap(),
        entity: EntityRef::KeyPoint(
            KeyPointId::parse("12345678-1234-4234-8234-123456789abc").unwrap(),
        ),
    });
    assert!(SnapshotRow::from_admitted(point).is_ok());
}
#[test]
fn a_snapshot_cannot_claim_an_identifier_from_another_issuer() {
    let mut wrong = row();
    wrong.issuer_assertion.as_mut().unwrap().identifier =
        Identifier::new(IdentifierScheme::FercCid, "C001060").unwrap();
    assert!(SnapshotRow::from_admitted(wrong).is_err());
    let mut model = row();
    model.grain = SourceGrain::MatchModel;
    assert!(SnapshotRow::from_admitted(model).is_err());
}
#[test]
fn all_source_coordinates_and_admissions_are_material_to_identity() {
    let original = row();
    let baseline =
        Evidence::from_snapshot(SnapshotRow::from_admitted(original.clone()).unwrap()).id();
    let mut variants = Vec::new();
    let mut changed = original.clone();
    changed.locator.column = "different_column".into();
    variants.push(changed);
    let mut changed = original.clone();
    changed.locator.row = "different_row".into();
    variants.push(changed);
    let mut changed = original.clone();
    changed.locator.table = "different_table".into();
    variants.push(changed);
    let mut changed = original.clone();
    changed.raw_sha256 = sha("77");
    variants.push(changed);
    let mut changed = original.clone();
    changed.schema_sha256 = sha("88");
    variants.push(changed);
    let mut changed = original.clone();
    changed.parser.parser_version = scope("v2");
    variants.push(changed);
    let mut changed = original.clone();
    changed.retrieved_at = time(21);
    variants.push(changed);
    let mut changed = original.clone();
    changed.admission.witness = digest("other admission");
    variants.push(changed);
    let mut changed = original;
    changed.valid = TimeInterval::new(time(1), time(1000)).unwrap();
    variants.push(changed);
    for changed in variants {
        assert_ne!(
            Evidence::from_snapshot(SnapshotRow::from_admitted(changed).unwrap()).id(),
            baseline
        );
    }
}
#[test]
fn bd288_snapshot_roles_are_bound_to_their_independently_supplied_manifest() {
    for (grain, expected) in [
        (SourceGrain::PhmsaOpid, sha("33")),
        (SourceGrain::NpmsCountyMileage, sha("44")),
        (SourceGrain::Eia176Company, sha("55")),
    ] {
        let mut spec = row();
        spec.grain = grain;
        spec.issuer_assertion = None;
        assert_eq!(
            SnapshotRow::from_admitted(spec.clone()).unwrap_err(),
            CrosswalkError::NoProvenance
        );
        spec.manifest = Some(SnapshotManifest::from_admitted(manifest()).unwrap());
        spec.raw_sha256 = expected;
        let before = SnapshotRow::from_admitted(spec.clone()).unwrap().digest();
        spec.raw_sha256 = sha("66"); // A different file, including full NGQS, is not this pinned company table.
        assert!(SnapshotRow::from_admitted(spec.clone()).is_err());
        spec.raw_sha256 = expected;
        let mut newer = manifest();
        newer.vintage = scope("synthetic-2026");
        spec.manifest = Some(SnapshotManifest::from_admitted(newer).unwrap());
        assert_ne!(SnapshotRow::from_admitted(spec).unwrap().digest(), before);
    }
}
#[test]
fn opaque_handles_do_not_print_source_values_before_projection() {
    let row = SnapshotRow::from_admitted(row()).unwrap();
    let evidence = Evidence::from_snapshot(row.clone());
    for rendered in [format!("{row:?}"), format!("{evidence:?}")] {
        assert!(!rendered.contains("South Bow"));
        assert!(!rendered.contains("example.invalid"));
    }
}
