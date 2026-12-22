//! A policy-owned route is narrower than either an origin or a source
//! name. Only the independently admitted current posting is a D-11 input.
use super::*;
use crate::{
    AccessBarrier, AcquisitionAction as Action, AdmissionView, ConditionalGet, EndpointTarget,
    HarvestCadence, HarvestError, HarvestPlan, HarvestPlanSpec, SourceCatalog, SourceOperation,
    SourcePolicy, SourceRequest, SourceRoute, response::ReceivedResponse,
};
use fpline_claim::{ClaimError, Projected, Recipient, ViewContext};
use fpline_core::WorldId;
use fpline_registry::{AutomatedAccess, KeyRequirement, SourceAccess};

fn harvest(e: HarvestError) -> Error {
    Error::Refused(e.refusal_code().unwrap_or(344))
}
fn visible<T>(
    r: std::result::Result<Projected<std::result::Result<T, HarvestError>>, ClaimError>,
) -> Result<T> {
    match r {
        Ok(Projected::Visible(v)) => v.map_err(harvest),
        _ => Err(Error::NoAccess),
    }
}

pub struct Access<'a> {
    pub catalog: &'a SourceCatalog,
    pub policy: &'a SourcePolicy,
    pub context: &'a ViewContext<'a>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Posting {
    operator: ScopeId,
    scope: IndexScope,
    layout: Layout,
    endpoints: BTreeSet<String>,
}
impl Posting {
    /// An owner supplies the exact concrete endpoints from the operator
    /// register. The allowlist does not create a permission or alter policy.
    pub fn new(
        operator: ScopeId,
        scope: IndexScope,
        layout: Layout,
        endpoints: BTreeSet<String>,
    ) -> Result<Self> {
        if endpoints.is_empty() || endpoints.len() > crate::plan::MAX_PLAN_REQUESTS {
            return Err(Error::Unavailable);
        }
        let this = Self {
            operator,
            scope,
            layout,
            endpoints,
        };
        for raw in &this.endpoints {
            this.classify(raw)?;
        }
        Ok(this)
    }
    pub fn scope(&self) -> &IndexScope {
        &self.scope
    }
    pub fn operator(&self) -> &ScopeId {
        &self.operator
    }
    pub fn layout(&self) -> &Layout {
        &self.layout
    }
    pub fn fingerprint(&self) -> Result<Digest> {
        Ok(hash(&encoded(&object([
            ("source", V::string(SOURCE)),
            ("operator", V::string(self.operator.as_str())),
            ("cid", V::string(self.scope.cid())),
            ("quarter", V::string(self.scope.quarter.to_string())),
            ("layout", V::string(self.layout.fingerprint()?.to_hex())),
            (
                "endpoints",
                V::Array(self.endpoints.iter().map(V::string).collect()),
            ),
        ]))?))
    }
    fn classify(&self, raw: &str) -> Result<()> {
        let url = crate::url::Url::parse(raw).map_err(|_| Error::Unavailable)?;
        let path = url.path_query.to_ascii_lowercase();
        let host = url
            .origin
            .strip_prefix("https://")
            .ok_or(Error::Unavailable)?;
        let name = host.split(':').next().ok_or(Error::Unavailable)?;
        if matches!(name, "data.ferc.gov" | "api.data.ferc.gov")
            || name.ends_with(".data.ferc.gov")
            || access_wall(&path)
        {
            return Err(Error::Refused(342));
        }
        if name != host
            || !self.endpoints.contains(raw)
            || raw != url.text
            || path.contains(['?', '%'])
            || path.split('/').any(|part| {
                matches!(
                    part,
                    "transactional"
                        | "archive"
                        | "notices"
                        | "oac"
                        | "scheduledquantities"
                        | "historical"
                )
            })
        {
            return Err(Error::Unavailable);
        }
        let q = self.scope.quarter;
        let posted_file = format!(
            "i{}{:02}{:02}.tab",
            self.scope.cid().to_ascii_lowercase(),
            q.year() % 100,
            q.month()
        );
        let item = path.rsplit('/').next().ok_or(Error::Unavailable)?;
        if item != posted_file
            && !matches!(
                item,
                "indexofcustomers"
                    | "indexofcustomers.csv"
                    | "indexofcustomers.tsv"
                    | "indexofcustomers.tab"
                    | "index-of-customers"
                    | "index-of-customers.csv"
                    | "index-of-customers.tsv"
                    | "index-of-customers.tab"
            )
        {
            return Err(Error::Unavailable);
        }
        // TC PLUS multiplexes operators on one origin. A matching basename
        // never authorizes a different operator's posting.
        if matches!(host, "tcplus.com" | "www.tcplus.com")
            && (path.split('/').nth(1)
                != Some(self.operator.as_str().to_ascii_lowercase().as_str())
                || self.operator.as_str().eq_ignore_ascii_case("GTN")
                    && self.scope.cid() != "C000516")
        {
            return Err(Error::Unavailable);
        }
        if matches!(
            host,
            "northernnaturalgas.com" | "www.northernnaturalgas.com"
        ) && self.scope.cid() != "C000060"
        {
            return Err(Error::Unavailable);
        }
        Ok(())
    }

    /// Re-evaluate the concrete request under the current disclosure policy.
    /// Replay requires its own grant. A ceiling on coverage does not bar a
    /// lawful historical read, and a historical read cannot qualify as current.
    pub fn check(&self, req: &SourceRequest, access: &Access<'_>) -> Result<AdmissionView> {
        // Policy details such as a cease notice, a new terms reading or a
        // changed parser must not be an oracle for a hidden source.
        visible(
            access
                .catalog
                .guard_request(req, access.policy, access.context, None, |label| {
                    Ok(self.check_visible(req, access, label))
                }),
        )?
    }

    fn check_visible(
        &self,
        req: &SourceRequest,
        access: &Access<'_>,
        label: &fpline_claim::Label,
    ) -> Result<AdmissionView> {
        let key = req.primary().source_key();
        if key == "ferc.data_api.34" || key == "ferc.data_api" || req.spec.credential.is_some() {
            return Err(Error::Refused(342));
        }
        if key != SOURCE || req.spec.target != EndpointTarget::Data || req.document.is_some() {
            return Err(Error::Unavailable);
        }
        let now = access.context.viewer.at();
        if !matches!(req.spec.world, WorldId::ShadowPublic { .. })
            || &req.spec.world != access.context.viewer.world()
            || !matches!(access.context.viewer.recipient(), Recipient::Principal(_))
        {
            return Err(Error::Refused(305));
        }
        let replay = match (req.operation(), req.spec.action) {
            (
                SourceOperation::Acquire,
                Some(Action::Fetch | Action::Retry | Action::Redirect | Action::ManualRegister),
            ) => false,
            (SourceOperation::ReplayOpen, None) => true,
            _ => return Err(Error::Unavailable),
        };
        let entry = access.catalog.bound_entry(req.primary()).map_err(harvest)?;
        let state = access.policy.states.get(SOURCE).ok_or(Error::Unavailable)?;
        if !matches!(&state.route,SourceRoute::CustomerIndex{operator,dataset} if operator==&self.operator && dataset.as_str()=="ioc")
        {
            return Err(Error::Unavailable);
        }
        if entry.card.access != SourceAccess::PublicKeyless
            || entry.terms.key_requirement == KeyRequirement::Required
        {
            return Err(Error::Refused(342));
        }
        if !entry.terms.valid
            || !matches!(
                entry.terms.automated_access,
                AutomatedAccess::Permitted | AutomatedAccess::Silent
            )
        {
            return Err(Error::Unavailable);
        }
        if !entry.card.parser_ids.iter().any(|id| id == PARSER) {
            return Err(Error::Drift);
        }
        let endpoint = req.endpoint(access.catalog).map_err(harvest)?;
        self.classify(&endpoint.text)?;
        if !replay {
            if state.cease.as_ref().is_some_and(|c| c.since <= now)
                || state.access.state == AccessBarrier::Blocked
            {
                return Err(Error::Refused(347));
            }
            if state.access.state != AccessBarrier::NoneObserved {
                return Err(Error::Refused(342));
            }
            if now < self.scope.period.start() {
                return Err(Error::Future);
            }
            if !self.scope.period.contains(now) {
                return Err(Error::Stale);
            }
        }
        let view = access
            .catalog
            .evaluate(req, access.policy, access.context, label)
            .map_err(harvest)?;
        if view.data.endpoint != endpoint.text || view.data.source_key != SOURCE {
            return Err(Error::Unavailable);
        }
        Ok(view)
    }

    /// A manual acquisition is explicitly authorized and bound to the
    /// actual content. An ordinary GET permission alone cannot open CAS.
    pub fn manual(
        &self,
        req: &SourceRequest,
        access: &Access<'_>,
        bytes: &[u8],
    ) -> Result<AdmissionView> {
        if req.spec.action != Some(Action::ManualRegister)
            || req.operation() != SourceOperation::Acquire
        {
            return Err(Error::NoAccess);
        }
        let admitted = self.check(req, access)?;
        if req.primary().rights().source.as_bytes() != &sha256_bytes(bytes) {
            return Err(Error::NoAccess);
        }
        check_body(bytes)?;
        parse(bytes, &self.scope, &self.layout)?;
        Ok(admitted)
    }

    pub fn plan(&self, spec: HarvestPlanSpec, access: &Access<'_>) -> Result<Plan> {
        if spec.dataset.as_str() != "ioc"
            || spec.action != Action::Fetch
            || spec.cadence != HarvestCadence::Once
            || spec.conditional_get != ConditionalGet::Disabled
            || spec.coordinate != self.coordinate()?
            || !self.scope.period.contains_interval(spec.window)
        {
            return Err(Error::Unavailable);
        }
        for req in &spec.requests {
            self.check(req, access)?;
        }
        let plan = visible(HarvestPlan::prepare_scoped(
            spec,
            access.catalog,
            access.policy,
            access.context,
            Some(self.clone()),
        ))?;
        Ok(Plan {
            posting: self.clone(),
            plan,
            card: source_card(access.catalog)?,
        })
    }
    pub fn coordinate(&self) -> Result<String> {
        Ok(format!("{}.{}", self.scope.quarter, self.fingerprint()?))
    }

    pub fn inspect(&self, response: &ReceivedResponse<'_>) -> Result<()> {
        self.classify(response.endpoint)?;
        if matches!(response.status, 401 | 403) {
            return Err(Error::Refused(342));
        }
        if matches!(response.status, 301 | 302 | 303 | 307 | 308) {
            for (_, value) in response
                .headers
                .iter()
                .filter(|(k, _)| k.eq_ignore_ascii_case("location"))
            {
                if access_wall(&value.to_ascii_lowercase()) {
                    return Err(Error::Refused(342));
                }
                let original =
                    crate::url::Url::parse(response.endpoint).map_err(|_| Error::Unavailable)?;
                let target = if value.starts_with('/') {
                    format!("{}{}", original.origin, value)
                } else {
                    (*value).to_owned()
                };
                self.classify(&target)?;
            }
        }
        if response.status == 200 && response.transfer_complete {
            let (_, decoded) =
                self.layout
                    .assess(response.body, &self.scope, response.retrieved_at)?;
            decoded?;
        }
        Ok(())
    }
}

pub struct Plan {
    posting: Posting,
    plan: HarvestPlan,
    card: Digest,
}
impl Plan {
    pub fn posting(&self) -> &Posting {
        &self.posting
    }
    pub fn harvest(&self) -> &HarvestPlan {
        &self.plan
    }
    pub fn card(&self) -> Digest {
        self.card
    }
}
pub fn source_card(catalog: &SourceCatalog) -> Result<Digest> {
    retained_card(
        catalog.pin().digest,
        catalog.terms_digest(SOURCE).ok_or(Error::Unavailable)?,
    )
}
pub fn retained_card(catalog: Digest, terms: Digest) -> Result<Digest> {
    // The catalogue pin commits every card field, including the template,
    // latency, access terms reference, source format and parser roster.
    Ok(hash(&encoded(&object([
        ("domain", V::string("fpline.source-card/1")),
        ("key", V::string(SOURCE)),
        ("catalog", V::string(catalog.to_hex())),
        ("terms", V::string(terms.to_hex())),
    ]))?))
}
fn access_wall(s: &str) -> bool {
    [
        "login",
        "log-in",
        "sign-in",
        "signin",
        "authenticate",
        "password",
        "api_key",
        "apikey",
        "captcha",
        "oauth",
    ]
    .iter()
    .any(|v| s.contains(v))
}
pub(super) fn check_body(body: &[u8]) -> Result<()> {
    if body.len() > fpline_claim::MAX_UNTRUSTED_CAPTURE_BYTES {
        return Err(Error::Drift);
    }
    let preview = std::str::from_utf8(body)
        .map_err(|_| Error::Drift)?
        .trim_start_matches(['\u{feff}', ' ', '\t', '\r', '\n']);
    if preview.starts_with('<') {
        let page = preview.to_ascii_lowercase();
        return Err(if access_wall(&page) || page.contains("<form") {
            Error::Refused(342)
        } else if page.contains("<script") {
            Error::Unavailable
        } else {
            Error::Drift
        });
    }
    Ok(())
}
