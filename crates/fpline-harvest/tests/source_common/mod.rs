#![allow(dead_code)]
// Synthetic .invalid catalogue and admitted-policy fixtures. These records do
// not qualify a real source, appoint an owner or grant a real permission.
use fpline_claim::{
    ClaimError, DisclosureForm, DisclosurePolicy, DisclosureUse, DisclosureVenue, EntitlementGrant,
    Label, Projected, Recipient, RightsGrant, RightsManifest, ScopeId, SourceUse, ViewContext, ViewerContext,
};
use fpline_core::{Digest, WorldId, hash::{hash, sha256_bytes}};
use fpline_harvest::*;
use fpline_registry::{AccessMethod, AccessOperation};
use fpline_time::{CivilDate, Instant, TimeInterval};
use std::collections::{BTreeMap, BTreeSet};

pub const LICENCE: &[u8] = b"Synthetic licence for admission regression fixtures only.\n";
pub const TERMS: &[u8] = b"Synthetic terms; no real collection or authority.\n";
pub const ROBOTS: &[u8] = b"User-agent: *\nDisallow: /blocked\n";

pub fn id(value: &str) -> ScopeId { ScopeId::parse(value).unwrap() }
pub fn digest(value: &str) -> Digest { hash(value.as_bytes()) }
pub fn world() -> WorldId { WorldId::parse("shp.fixture").unwrap() }
pub fn at(seconds: i64) -> Instant {
    Instant::from_utc(CivilDate::new(2026, 11, 30).unwrap(), 0, 0, 0).unwrap()
        .checked_add_seconds(seconds).unwrap()
}
pub fn validity() -> TimeInterval { TimeInterval::new(at(-86_400), at(365 * 86_400)).unwrap() }
fn sha(bytes: &[u8]) -> String { Digest::from_bytes(sha256_bytes(bytes)).to_hex() }

pub fn registry(keys: &[&str], robots: &[u8]) -> String {
    let mut text = String::from("registry = \"source_schema\"\nschema_version = 1\nepoch = 1\n");
    for key in keys {
        text.push_str(&format!(r#"
[[sources]]
source_key = "{key}"
publisher = "Synthetic fixture publisher"
url_template = "https://example.invalid/{key}/data/{{year}}.csv"
content = "Synthetic regression bytes"
granularity = "monthly"
latency = {{ expected_seconds = 86400, tolerance_seconds = 3600 }}
format = "csv"
access = "public_keyless"
feeds = ["fixture.sample"]
tag = "synthetic"
last_verified = "2026-11-30"
access_terms = "TERMS-{key}"
parser_ids = ["parser.fixture.csv"]

[[access_terms]]
id = "TERMS-{key}"
licence_class = "L1"
artifact_scope = "fixture/{key}"
rights_holder = "Synthetic fixture author"
licence_sha256 = "{licence}"
attribution = "Synthetic credit {key}"
robots = {{ fetched_at = "2026-11-30T00:00:00Z", sha256 = "{robots}", agent = "fpline-source", disallow = ["/blocked"] }}
terms_url = "https://example.invalid/terms"
terms_sha256 = "{terms}"
access_method = "http_get"
automated_access = "permitted"
key_requirement = "none"
grants = [
  {{ operation = "fetch", scope = "fixture/{key}", conditions = ["Keep synthetic notice {key}"], expires_at = "2030-12-31T23:59:59Z", permission_ref = "PERM-{key}" }},
  {{ operation = "derive", scope = "fixture/{key}", conditions = ["Keep synthetic notice {key}"], expires_at = "2030-12-31T23:59:59Z", permission_ref = "PERM-{key}" }},
  {{ operation = "redistribute", scope = "fixture/{key}", conditions = ["Keep synthetic notice {key}"], expires_at = "2030-12-31T23:59:59Z", permission_ref = "PERM-{key}" }},
]
permission_refs = ["PERM-{key}"]
owner_ruling_refs = ["OWNER-ARCHIVE", "OWNER-KEY", "OWNER-CONTACT", "OWNER-PUBLICATION"]
valid = true
"#, licence = sha(LICENCE), terms = sha(TERMS), robots = sha(robots)));
    }
    text
}

#[derive(Clone)]
pub struct Fixture {
    pub catalog: SourceCatalog,
    pub sources: Vec<BoundSource>,
    pub spec: SourcePolicySpec,
    pub current_rights: Vec<RightsGrant>,
    pub entitlements: Vec<EntitlementGrant>,
    pub disclosure: DisclosurePolicy,
    pub viewer: ViewerContext,
    pub usage: DisclosureUse,
    pub request_spec: SourceRequestSpec,
}
impl Fixture {
    pub fn one() -> Self { Self::from_text(registry(&["fixture.one"], ROBOTS), ROBOTS) }
    pub fn many(keys: &[&str]) -> Self { Self::from_text(registry(keys, ROBOTS), ROBOTS) }
    pub fn from_text(text: String, robots: &[u8]) -> Self {
        let catalog = SourceCatalog::load(&text).unwrap();
        let mut states = Vec::new();
        let mut permissions = Vec::new();
        let mut sources = Vec::new();
        let mut uses = BTreeMap::new();
        for card in catalog.cards() {
            let key = &card.source_key;
            let terms = catalog.terms(key).unwrap();
            let source = catalog.bind_source(key, &terms.artifact_scope, digest(&format!("material/{key}"))).unwrap();
            let documents = PolicyDocuments::from_received_bytes(PolicyCapture {
                receipt: digest(&format!("capture/{key}")), fetched_at: at(0),
                terms_url: terms.terms_url.clone(), robots_url: "https://example.invalid/robots.txt".into(),
                client: "fpline-source".into(),
            }, LICENCE, TERMS, robots).unwrap();
            let route = if key.starts_with("ebb.") {
                SourceRoute::EbbArchive { operator: id("operator"), dataset: id("archive") }
            } else if key.starts_with("sec.edgar") { SourceRoute::SecEdgar } else { SourceRoute::Standard };
            states.push(SourceState {
                source_key: key.clone(), route, label: Label::public(),
                reading: Some(TermsReading { documents: documents.clone(), read_at: at(0),
                    reviewer_role: id("source-reviewer"), witness: digest(&format!("reading/{key}")) }),
                current: Some(documents), access: AccessObservation { state: AccessBarrier::NoneObserved,
                    observed_at: at(0), receipt: digest(&format!("access/{key}")) },
                cease: None, key: None, contact: None,
            });
            let condition_ids = catalog.required_conditions(key, 0).unwrap();
            uses.insert(source.rights(), SourceUse {
                fields: BTreeSet::from([id("value")]), byte_objects: BTreeSet::from([source.rights().source]),
                reconstruction_inputs: BTreeSet::from([digest(&format!("reconstruct/{key}"))]),
                conditions: condition_ids.keys().cloned().map(|id| {
                    let evidence = digest(&format!("satisfied/{}", id.as_str())); (id, evidence)
                }).collect(),
            });
            for operation in [
                SourceOperation::Acquire, SourceOperation::FitInternal, SourceOperation::TransferToModelProvider,
                SourceOperation::ObservationDelivery, SourceOperation::Debrief, SourceOperation::ReplayOpen, SourceOperation::Publish,
            ] {
                // Registry loading canonicalizes grant order by operation/scope.
                // Bind the loaded typed row, never the authored TOML position.
                let registered_operation = match operation {
                    // This fixture deliberately exercises refusal of ManualImport;
                    // its only acquisition-adjacent row is Parse, never Fetch.
                    SourceOperation::Acquire if terms.access_method == AccessMethod::ManualImport => AccessOperation::Parse,
                    SourceOperation::Acquire => AccessOperation::Fetch,
                    SourceOperation::FitInternal => AccessOperation::Derive,
                    _ => AccessOperation::Redistribute,
                };
                let registry_grant = terms.grants.iter().position(|grant| grant.operation == registered_operation)
                    .expect("synthetic source has the declared operation row");
                let rights = RightsGrant {
                    id: id(&format!("right.{key}.{}", operation as u8)), source: source.rights(), world: world(),
                    recipients: BTreeSet::from([Recipient::Principal(id("reader")), Recipient::Public]),
                    purposes: BTreeSet::from([id("analysis")]),
                    venues: BTreeSet::from([DisclosureVenue::Internal(id("research")),
                        DisclosureVenue::External(id("provider")), DisclosureVenue::Public(id("publication"))]),
                    forms: BTreeSet::from([DisclosureForm::Artifact, DisclosureForm::TypedValue, DisclosureForm::FreeText,
                        DisclosureForm::Receipt, DisclosureForm::PublicReplay]),
                    fields: BTreeSet::from([id("value")]), byte_objects: BTreeSet::from([source.rights().source]),
                    reconstruction_inputs: BTreeSet::from([digest(&format!("reconstruct/{key}"))]),
                    required_conditions: catalog.required_conditions(key, registry_grant).unwrap().into_keys().collect(),
                    validity: validity(),
                };
                permissions.push(OperationPermission {
                    source: source.clone(), operation, registry_grant, rights,
                    evidence: digest(&format!("permission/{key}/{}", operation as u8)),
                    endpoints: if operation == SourceOperation::Acquire {
                        BTreeSet::from([card.url_template.replace("{year}", "2026"), terms.terms_url.clone(),
                            "https://example.invalid/robots.txt".into()])
                    } else { BTreeSet::new() }, output_licence: None,
                });
            }
            sources.push(source);
        }
        let current_rights: Vec<_> = permissions.iter().map(|permission| permission.rights.clone()).collect();
        let disclosure = DisclosurePolicy::new(1, vec![(world(), Label::public())], vec![], current_rights.clone()).unwrap();
        let request_spec = SourceRequestSpec {
            world: world(), primary: sources[0].clone(), inputs: sources.iter().skip(1).cloned().collect(),
            material_rights: RightsManifest::new(sources.iter().map(BoundSource::rights)).unwrap(),
            sender: Label::public(), operation: SourceOperation::Acquire, action: Some(AcquisitionAction::Fetch),
            target: EndpointTarget::Data, parameters: BTreeMap::from([("year".into(), "2026".into())]),
            credential: None, output_licence: None,
        };
        let spec = SourcePolicySpec { epoch: 1, catalog: catalog.pin(), states, permissions, owner_decisions: vec![] };
        Self {
            catalog, sources, spec, current_rights, entitlements: vec![], disclosure,
            viewer: ViewerContext::from_resolved(world(), Recipient::Principal(id("reader")), id("analysis"), at(0)),
            usage: DisclosureUse { venue: DisclosureVenue::Internal(id("research")), form: DisclosureForm::Artifact, sources: uses },
            request_spec,
        }
    }
    pub fn context(&self) -> ViewContext<'_> { ViewContext { viewer: &self.viewer, policy: &self.disclosure, usage: &self.usage } }
    pub fn policy(&self) -> SourcePolicy { SourcePolicy::from_admitted(&self.catalog, self.spec.clone()).unwrap() }
    pub fn request(&self) -> SourceRequest { SourceRequest::new(self.request_spec.clone()).unwrap() }
    pub fn refresh_disclosure(&mut self, epoch: u64) {
        self.disclosure = DisclosurePolicy::new(epoch, vec![(self.request_spec.world.clone(), Label::public())],
            self.entitlements.clone(), self.current_rights.clone()).unwrap();
    }
    pub fn set_time(&mut self, seconds: i64) {
        self.viewer = ViewerContext::from_resolved(self.viewer.world().clone(), self.viewer.recipient().clone(),
            self.viewer.purpose().clone(), at(seconds));
    }
    pub fn set_operation(&mut self, operation: SourceOperation) {
        self.request_spec.operation = operation;
        self.request_spec.action = (operation == SourceOperation::Acquire).then_some(AcquisitionAction::Fetch);
        self.request_spec.target = EndpointTarget::Data;
        self.request_spec.credential = None;
        self.usage.venue = match operation {
            SourceOperation::TransferToModelProvider => DisclosureVenue::External(id("provider")),
            SourceOperation::Publish => DisclosureVenue::Public(id("publication")),
            _ => DisclosureVenue::Internal(id("research")),
        };
    }
    pub fn admission(&self) -> SourceAdmission { visible(self.catalog.admit(&self.request(), &self.policy(), &self.context())) }
    pub fn view(&self) -> AdmissionView {
        let admitted = self.admission();
        visible(admitted.project(&self.catalog, &self.policy(), &self.context()))
    }
    pub fn result(&self) -> Result<Projected<Result<SourceAdmission, HarvestError>>, ClaimError> {
        self.catalog.admit(&self.request(), &self.policy(), &self.context())
    }
    pub fn refusal(&self) -> u16 { refusal(self.result()) }
    pub fn endpoint(&self) -> String {
        self.catalog.source(self.request_spec.primary.source_key()).unwrap().url_template.replace("{year}", "2026")
    }
    pub fn decision(&self, name: &str, scope: OwnerDecisionScope) -> OwnerDecision {
        OwnerDecision { id: id(name), world: self.request_spec.world.clone(), record: digest(name), validity: validity(), scope }
    }
    pub fn replace_current(&mut self, licence: &[u8], terms: &[u8], robots: &[u8]) {
        let capture = self.spec.states[0].current.as_ref().unwrap().capture().clone();
        self.spec.states[0].current = Some(PolicyDocuments::from_received_bytes(capture, licence, terms, robots).unwrap());
    }
}

pub fn visible<T: std::fmt::Debug>(result: Result<Projected<Result<T, HarvestError>>, ClaimError>) -> T {
    match result { Ok(Projected::Visible(Ok(value))) => value, other => panic!("expected visible result: {other:?}") }
}
pub fn refusal<T: std::fmt::Debug>(result: Result<Projected<Result<T, HarvestError>>, ClaimError>) -> u16 {
    match result {
        Ok(Projected::Visible(Err(error))) => error.refusal_code().expect("expected numbered source refusal"),
        Err(ClaimError::Refused(error)) => error.code.number(),
        other => panic!("expected refusal: {other:?}"),
    }
}
