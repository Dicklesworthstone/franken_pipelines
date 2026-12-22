//! [DESIGN] synthetic source-owner handoffs. All endpoints are .invalid.
use crate::source_common::*;
use fpline_claim::{EntitlementAccess, EntitlementGrant, Label, Restriction, RightsManifest};
use fpline_core::{
    Digest,
    hash::{hash, sha256_bytes},
};
use fpline_harvest::{
    AcquisitionAction, ConditionalGet, HarvestCadence, HarvestPlanSpec, PolicyDocuments,
    SourceRequest, SourceRoute,
    ebb_ioc::{Access, Delimiter, Error, FlatMap, IndexScope, Layout, Plan, Posting, SOURCE},
    governor::{GovernorConfig, HostClass, HostConfig, PipelineDay},
};
use fpline_time::{CivilDate, TimeInterval};
use std::collections::BTreeSet;
pub const GTN: &[u8] = include_bytes!("../../../../fixtures/wp15/gtn_ioc_design.raw");
pub const NNG: &[u8] = include_bytes!("../../../../fixtures/wp15/nng_c000060_20261001.raw");

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Pilot {
    West,
    North,
}
impl Pilot {
    pub fn host(self) -> &'static str {
        match self {
            Self::West => "west.invalid",
            Self::North => "north.invalid",
        }
    }
    pub fn operator(self) -> &'static str {
        match self {
            Self::West => "GTN",
            Self::North => "NNG",
        }
    }
    pub fn bytes(self) -> &'static [u8] {
        match self {
            Self::West => GTN,
            Self::North => NNG,
        }
    }
    pub fn scope(self) -> IndexScope {
        IndexScope::new(
            match self {
                Self::West => "C000516",
                Self::North => "C000060",
            },
            CivilDate::new(2026, 10, 1).unwrap(),
        )
        .unwrap()
    }
    pub fn layout(self) -> Layout {
        match self {
            Self::West => Layout::Flat(FlatMap::tc_plus(Delimiter::Comma).unwrap()),
            Self::North => Layout::Form549B,
        }
    }
    pub fn config(self) -> GovernorConfig {
        GovernorConfig::new(
            vec![HostConfig {
                host: self.host().to_owned(),
                class: HostClass::Ebb,
                initial_backoff_seconds: 2,
                maximum_backoff_seconds: 16,
            }],
            digest("BD-326 synthetic host budget"),
        )
        .unwrap()
    }
    pub fn day(self) -> PipelineDay {
        PipelineDay {
            pipeline: self.operator().into(),
            calendar: digest("BD-326 synthetic gas day"),
            interval: TimeInterval::new(at(-43200), at(43200)).unwrap(),
        }
    }
    pub fn fixture(self) -> Fixture {
        self.variant("permitted", "posted", self.bytes())
    }
    pub fn variant(self, terms: &str, path: &str, bytes: &[u8]) -> Fixture {
        let source = registry(&[SOURCE], ROBOTS)
            .replace("example.invalid", self.host())
            .replace(
                "ebb.ioc/data/{year}.csv",
                &format!("{path}/{{year}}/IndexOfCustomers"),
            )
            .replace("parser.fixture.csv", "ebb_ioc_tsv")
            .replace(
                "automated_access = \"permitted\"",
                &format!("automated_access = \"{terms}\""),
            )
            .replace(
                "format = \"csv\"",
                if self == Self::North {
                    "format = \"tsv\""
                } else {
                    "format = \"csv\""
                },
            );
        // A prohibited source cannot also declare a valid Fetch grant.
        // The offline-only policy fixture supplies Parse for this case.
        let source = if terms == "prohibited" {
            source
                .replace(
                    "access_method = \"http_get\"",
                    "access_method = \"manual_import\"",
                )
                .replace("operation = \"fetch\"", "operation = \"parse\"")
        } else {
            source
        };
        let mut f = Fixture::from_text(source, ROBOTS);
        let state = &mut f.spec.states[0];
        let mut capture = state.current.as_ref().unwrap().capture().clone();
        capture.robots_url = format!("https://{}/robots.txt", self.host());
        let docs = PolicyDocuments::from_received_bytes(capture, LICENCE, TERMS, ROBOTS).unwrap();
        state.reading.as_mut().unwrap().documents = docs.clone();
        state.current = Some(docs);
        state.route = SourceRoute::CustomerIndex {
            operator: id(self.operator()),
            dataset: id("ioc"),
        };
        let old = f.sources[0].rights();
        let bound = f
            .catalog
            .bind_source(
                SOURCE,
                f.sources[0].artifact_scope(),
                Digest::from_bytes(sha256_bytes(bytes)),
            )
            .unwrap();
        let mut usage = f.usage.sources.remove(&old).unwrap();
        usage.byte_objects = BTreeSet::from([bound.rights().source, hash(bytes)]);
        f.usage.sources.insert(bound.rights(), usage.clone());
        f.sources = vec![bound.clone()];
        f.request_spec.primary = bound.clone();
        f.request_spec.material_rights = RightsManifest::new([bound.rights()]).unwrap();
        let endpoint = f.endpoint();
        for permission in &mut f.spec.permissions {
            permission.source = bound.clone();
            permission.rights.source = bound.rights();
            permission.rights.byte_objects = usage.byte_objects.clone();
            if !permission.endpoints.is_empty() {
                permission.endpoints = BTreeSet::from([
                    endpoint.clone(),
                    endpoint.replace("/2026/", "/2026-current/"),
                ]);
            }
        }
        f.current_rights = f
            .spec
            .permissions
            .iter()
            .map(|v| v.rights.clone())
            .collect();
        f.entitlements.push(EntitlementGrant {
            id: id("internal-lab"),
            principal: id("reader"),
            world: world(),
            compartments: Label::new([Restriction::Internal]).unwrap(),
            purposes: BTreeSet::from([id("analysis")]),
            access: EntitlementAccess::Content,
            validity: validity(),
        });
        f.refresh_disclosure(1);
        f
    }
    pub fn posting(self, f: &Fixture) -> Posting {
        let url = f.endpoint();
        Posting::new(
            id(self.operator()),
            self.scope(),
            self.layout(),
            BTreeSet::from([url.clone(), url.replace("/2026/", "/2026-current/")]),
        )
        .unwrap()
    }
    pub fn spec(self, f: &Fixture) -> HarvestPlanSpec {
        let mut retry = f.request_spec.clone();
        retry.action = Some(AcquisitionAction::Retry);
        let mut redirect = f.request_spec.clone();
        redirect.action = Some(AcquisitionAction::Redirect);
        redirect
            .parameters
            .insert("year".into(), "2026-current".into());
        HarvestPlanSpec {
            dataset: id("ioc"),
            action: AcquisitionAction::Fetch,
            window: TimeInterval::new(at(0), at(3600)).unwrap(),
            cadence: HarvestCadence::Once,
            coordinate: self.posting(f).coordinate().unwrap(),
            generation: 1,
            client: "fpline-source".into(),
            governor_config: self.config().fingerprint(),
            conditional_get: ConditionalGet::Disabled,
            requests: vec![
                f.request(),
                SourceRequest::new(retry).unwrap(),
                SourceRequest::new(redirect).unwrap(),
            ],
        }
    }
    pub fn plan(self, f: &Fixture) -> Result<Plan, Error> {
        self.posting(f).plan(
            self.spec(f),
            &Access {
                catalog: &f.catalog,
                policy: &f.policy(),
                context: &f.context(),
            },
        )
    }
}
