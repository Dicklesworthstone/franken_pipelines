//! One governed catalog per pilot. Only a dispatched request can reach
//! the single-use loopback origin. The second read has no origin at all.
use super::*;
use fpline_claim::RightsManifest;
use fpline_harvest::{
    HarvestPlan, PolicyDocuments, SourceRoute,
    ebb_ioc::{Access, Mode, SOURCE},
    governor::{GovernorConfig, HostClass, HostConfig},
    response::{MAX_RESPONSE_BYTES, ReceivedResponse},
};
use fpline_service::{
    ServiceRequest,
    ebb_ioc::{Read, Snapshot},
    harvest_store::{CaptureError, CaptureReceipt, CapturedBytes, PrepareOutcome},
    harvester::{HarvestTransport, LoopbackHttpTransport},
};
use source_common::{LICENCE, ROBOTS, TERMS, registry};
use std::{
    io::{BufRead, BufReader},
    net::TcpListener,
    thread,
    time::Duration,
};

pub const TARIFF: &str = "ferc.etariff";
pub const FORM: &str = "ferc.ecollection";
pub const PARENT: &str = "fixture.parent";
// The design filing for one TF agreement expressly supplies the price
// basis and dates. All other postings remain unsupported for ROFR.
pub const AGREEMENT: &str = "DESIGN|CTR-000007|TF|2025-10-01|2028-10-01|annual|maximum|CLAUSE-rate|CLAUSE-notice|2028-06-01|2028-09-01";
pub const PAGE: &[u8] = include_bytes!("../../../../fixtures/wp15/firm_313_design.csv");
struct Target {
    key: &'static str,
    host: &'static str,
    format: &'static str,
    mime: &'static str,
}
fn targets(p: Pilot, with_parent: bool) -> Vec<Target> {
    let (format, mime) = if p == North {
        ("tsv", "text/tab-separated-values")
    } else {
        ("csv", "text/csv")
    };
    let mut result = vec![
        Target {
            key: SOURCE,
            host: p.host(),
            format,
            mime,
        },
        Target {
            key: TARIFF,
            host: "schedule.invalid",
            format: "xml",
            mime: "application/xml",
        },
        Target {
            key: FORM,
            host: "form.invalid",
            format: "csv",
            mime: "text/csv",
        },
    ];
    if with_parent {
        result.push(Target {
            key: PARENT,
            host: "parent.invalid",
            format: "csv",
            mime: "text/csv",
        });
    }
    result
}

/// The newest published anchor, as `fpline anchor show` gives it. A capture publishes one without moving the
/// projection's own cut.
pub fn published(node: &mut ServiceNode) -> String {
    let credential = node.sessions_mut().issue(
        "reader",
        BTreeSet::from([ServiceRoleCap::PublicRead]),
        CallerSurface::Service,
        "fplined",
        501,
    );
    let reply = node.dispatch(ServiceRequest {
        credential,
        peer_uid: 501,
        audience: "fplined".into(),
        verb: "anchor.show".into(),
        args: BTreeMap::new(),
        idempotency_key: None,
    });
    assert!(reply.envelope.refusal().is_none(), "{}", reply.human);
    reply.envelope.anchor().unwrap().to_owned()
}

pub struct Sources {
    pub p: Pilot,
    config: GovernorConfig,
    pub proof: Proof,
    fixtures: BTreeMap<&'static str, Fixture>,
    bodies: BTreeMap<&'static str, Vec<u8>>,
}
pub struct Opened {
    pub index: Snapshot,
    pub tariff: CapturedBytes,
    pub page: CapturedBytes,
    pub parent: Option<CapturedBytes>,
}

impl Sources {
    // Keep the issuer, host, request and underlying index layout constant.
    // The route and credential controls must stop a pull before dispatch.
    pub fn refused_plan(&self, route: Route) -> Option<u16> {
        let mut f = self.p.fixture();
        match route {
            Route::OperationalArchive => {
                f.spec.states[0].route = SourceRoute::EbbArchive {
                    operator: id(self.p.operator()),
                    dataset: id("oac"),
                };
            }
            Route::Dataset34 => f.request_spec.credential = Some(id("reference-only")),
            Route::PostedIndex => f = self.p.variant("unknown", "posted", self.p.bytes()),
            _ => return None,
        }
        self.p.plan(&f).err().map(|error| error.code())
    }

    pub fn new(p: Pilot, parent: Option<&[u8]>) -> Self {
        let token = if p == West { "C900001" } else { "C900002" };
        let schedule = if p == West { "FT" } else { "TF" };
        let xml = proof::EXPORT
            .replace("C001060", token)
            .replace("Synthetic tariff record", &format!("Schedule {schedule}"))
            .replace(
                "Synthetic decoder fixture",
                if p == North {
                    AGREEMENT
                } else {
                    "Synthetic decoder fixture"
                },
            )
            .replace("Suspended", "Effective");
        let mut bodies = BTreeMap::from([
            (SOURCE, p.bytes().to_vec()),
            (TARIFF, xml.into_bytes()),
            (FORM, PAGE.to_vec()),
        ]);
        if let Some(bytes) = parent {
            bodies.insert(PARENT, bytes.to_vec());
        }
        let mut catalog = registry(&[], ROBOTS);
        let mut hosts = Vec::new();
        for Target {
            key, host, format, ..
        } in targets(p, parent.is_some())
        {
            let mut part = registry(&[key], ROBOTS)
                .strip_prefix(&registry(&[], ROBOTS))
                .unwrap()
                .replace("example.invalid", host)
                .replace("format = \"csv\"", &format!("format = \"{}\"", format));
            if key == SOURCE {
                part = part
                    .replace("ebb.ioc/data/{year}.csv", "posted/{year}/IndexOfCustomers")
                    .replace("parser.fixture.csv", "ebb_ioc_tsv");
            } else if key == TARIFF {
                part = part.replace(".csv\"", ".xml\"");
            }
            catalog.push_str(&part);
            hosts.push(HostConfig {
                host: host.into(),
                class: if key == SOURCE {
                    HostClass::Ebb
                } else {
                    HostClass::FederalBulk
                },
                initial_backoff_seconds: 2,
                maximum_backoff_seconds: 16,
            });
        }
        let config = GovernorConfig::new(hosts, digest("BD-138 synthetic budgets")).unwrap();
        let mut f = Fixture::from_text(catalog, ROBOTS);
        let mut uses = BTreeMap::new();
        for source in &mut f.sources {
            let key = source.source_key().to_owned();
            let bytes = &bodies[key.as_str()];
            let mut usage = f.usage.sources.remove(&source.rights()).unwrap();
            let sha = Digest::from_bytes(sha256_bytes(bytes));
            *source = f
                .catalog
                .bind_source(&key, source.artifact_scope(), sha)
                .unwrap();
            usage.byte_objects = BTreeSet::from([sha, hash(bytes)]);
            usage.fields.insert(id(fpline_firm::FIRM_RIGHT_FIELD));
            let state = f
                .spec
                .states
                .iter_mut()
                .find(|s| s.source_key == key)
                .unwrap();
            let mut received = state.current.as_ref().unwrap().capture().clone();
            let target = targets(p, parent.is_some())
                .into_iter()
                .find(|t| t.key == key)
                .expect("registered source");
            received.robots_url = format!("https://{}/robots.txt", target.host);
            let docs =
                PolicyDocuments::from_received_bytes(received, LICENCE, TERMS, ROBOTS).unwrap();
            state.reading.as_mut().unwrap().documents = docs.clone();
            state.current = Some(docs);
            if key == SOURCE {
                state.route = SourceRoute::CustomerIndex {
                    operator: id(p.operator()),
                    dataset: id("ioc"),
                };
            }
            let endpoint = f
                .catalog
                .source(&key)
                .unwrap()
                .url_template
                .replace("{year}", "2026");
            for perm in f
                .spec
                .permissions
                .iter_mut()
                .filter(|a| a.source.source_key() == key)
            {
                perm.source = source.clone();
                perm.rights.source = source.rights();
                perm.rights.byte_objects = usage.byte_objects.clone();
                perm.rights.fields = usage.fields.clone();
                if !perm.endpoints.is_empty() {
                    perm.endpoints = BTreeSet::from([endpoint.clone()]);
                    if key == SOURCE {
                        perm.endpoints
                            .insert(endpoint.replace("/2026/", "/2026-current/"));
                    }
                }
            }
            uses.insert(source.rights(), usage);
        }
        f.current_rights = f
            .spec
            .permissions
            .iter()
            .map(|v| v.rights.clone())
            .collect();
        f.entitlements = p.fixture().entitlements;
        f.refresh_disclosure(1);
        let mut fixtures = BTreeMap::new();
        for Target { key, .. } in targets(p, parent.is_some()) {
            let mut one = f.clone();
            let bound = f
                .sources
                .iter()
                .find(|s| s.source_key() == key)
                .unwrap()
                .clone();
            one.request_spec.primary = bound.clone();
            one.request_spec.inputs.clear();
            one.request_spec.material_rights = RightsManifest::new([bound.rights()]).unwrap();
            one.usage.sources = BTreeMap::from([(bound.rights(), uses[&bound.rights()].clone())]);
            one.sources = vec![bound];
            fixtures.insert(key, one);
        }
        let mut proof = Proof::new(p, fixtures[SOURCE].clone(), p.bytes());
        proof.typed.sources.extend(uses);
        for f in fixtures.values_mut() {
            f.disclosure = proof.owner.disclosure.clone();
        }
        Self {
            p,
            config,
            proof,
            fixtures,
            bodies,
        }
    }

    pub fn capture(
        &self,
        node: &mut ServiceNode,
    ) -> (BTreeMap<&'static str, CaptureReceipt>, String) {
        self.capture_generation(node, 1)
    }

    fn capture_generation(
        &self,
        node: &mut ServiceNode,
        generation: u64,
    ) -> (BTreeMap<&'static str, CaptureReceipt>, String) {
        let mut receipts = BTreeMap::new();
        let mut before_join = None;
        for Target { key, mime, .. } in targets(self.p, self.bodies.contains_key(PARENT)) {
            if generation > 1 && key != SOURCE {
                continue;
            }
            let f = &self.fixtures[key];
            let policy = f.policy();
            let context = f.context();
            let time = clock();
            let mut spec = self.p.spec(&self.fixtures[SOURCE]);
            spec.generation = generation;
            spec.governor_config = self.config.fingerprint();
            let plan = if key == SOURCE {
                self.p
                    .posting(f)
                    .plan(
                        spec,
                        &Access {
                            catalog: &f.catalog,
                            policy: &policy,
                            context: &context,
                        },
                    )
                    .unwrap()
                    .harvest()
                    .clone()
            } else {
                spec.requests = vec![f.request()];
                spec.coordinate = "2026-10-01".into();
                spec.dataset = id(key);
                source_common::visible(HarvestPlan::prepare(spec, &f.catalog, &policy, &context))
            };
            let receipt = node.with_governed_capture(id("reader"), self.config.clone(), at(0), |s| {
                s.record_policy_fence(&f.catalog, &policy, &context, time)?;
                let Projected::Visible(PrepareOutcome::Dispatch(d)) = s.prepare(
                    &plan, &f.request(), 0, 0, (key==SOURCE).then(||self.p.day()),
                    &f.catalog, &policy, &context, time,
                )? else { return Err(CaptureError::Invalid("a fresh capture must issue one governed GET")) };
                let req = d.prepared();
                assert_eq!(req.method(), "GET");
                assert_eq!(req.dispatch().endpoint(), f.endpoint());
                let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
                let port = listener.local_addr().unwrap().port();
                let body = &self.bodies[key];
                let wire = thread::scope(|scope| {
                    let sender = scope.spawn(move || {
                        let (mut stream,peer) = listener.accept().unwrap();
                        assert!(peer.ip().is_loopback());
                        stream.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
                        let mut reader = BufReader::new(&stream);
                        let mut line = String::new();
                        reader.read_line(&mut line).unwrap();
                        assert_eq!(line, format!("GET /{key} HTTP/1.1\r\n"));
                        let mut user_agent = false;
                        loop {
                            line.clear();
                            assert!(reader.read_line(&mut line).unwrap() != 0);
                            if line=="\r\n" {break}
                            user_agent |= line == "User-Agent: fpline-source\r\n";
                        }
                        assert!(user_agent);
                        write!(stream,"HTTP/1.1 200 OK\r\nContent-Type: {mime}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",body.len()).unwrap();
                        stream.write_all(body).unwrap();
                    });
                    let response = LoopbackHttpTransport.get(&format!("http://127.0.0.1:{port}/{key}"),
                        req.headers().user_agent(), MAX_RESPONSE_BYTES).unwrap();
                    sender.join().unwrap();
                    response
                });
                assert_eq!(wire.body,*body);
                let headers = wire.headers.iter().map(|(k,v)|(k.as_str(),v.as_str())).collect::<Vec<_>>();
                let Projected::Visible(receipt) = s.finish_response(&d, ReceivedResponse {
                    endpoint: req.dispatch().endpoint(), status: wire.status, headers: &headers,
                    body: &wire.body, transfer_complete: wire.transfer_complete, retrieved_at: at(0),
                }, &f.catalog, &policy, &context, time)? else { return Err(CaptureError::Invalid("capture hidden from owner")) };
                Ok(receipt)
            }).unwrap();
            assert_eq!(
                receipt.raw.as_ref().unwrap().source_sha256,
                proof::sha(&self.bodies[key])
            );
            assert!(receipts.insert(key, receipt).is_none());
            if key == SOURCE {
                before_join = Some(published(node));
            }
        }
        (receipts, before_join.unwrap())
    }

    pub fn replay(
        &self,
        node: &mut ServiceNode,
        receipts: &BTreeMap<&str, CaptureReceipt>,
        anchor: &str,
        first: Option<&mut Trace>,
    ) -> Opened {
        self.replay_edition(
            node,
            receipts,
            anchor,
            first,
            &self.proof.act,
            FilingVintage::OriginallyFiled,
        )
    }

    /// The flat posting carries no revision flag. Submit the same payload
    /// under a new issuer act and a second governed GET. An identical CAS
    /// object alone must neither merge the vintages nor double the MDQ.
    pub fn resubmission(
        &self,
        node: &mut ServiceNode,
        receipts: &BTreeMap<&str, CaptureReceipt>,
    ) -> (Snapshot, String) {
        assert_eq!(self.p, West);
        let (mut next, anchor) = self.capture_generation(node, 2);
        assert_eq!(next.len(), 1);
        let revised = next.remove(SOURCE).unwrap();
        let original = &receipts[SOURCE];
        assert_ne!(original.plan, revised.plan);
        assert_ne!(original.request_id, revised.request_id);
        assert_eq!(
            original.raw.as_ref().unwrap().cas_root,
            revised.raw.as_ref().unwrap().cas_root,
        );
        let act = proof::filing(
            self.p,
            self.p.bytes(),
            &self.proof.raw,
            Some(revised.request_id),
        );
        assert_ne!(act.id(), self.proof.act.id());
        let mut inputs = receipts.clone();
        inputs.insert(SOURCE, revised);
        let opened = self.replay_edition(
            node,
            &inputs,
            &anchor,
            None,
            &act,
            FilingVintage::Resubmitted(1),
        );
        (opened.index, anchor)
    }

    fn replay_edition(
        &self,
        node: &mut ServiceNode,
        receipts: &BTreeMap<&str, CaptureReceipt>,
        anchor: &str,
        first: Option<&mut Trace>,
        filing_act: &fpline_claim::LegalFact,
        vintage: FilingVintage,
    ) -> Opened {
        let (cut, query) = node.firm_source_cut(anchor).unwrap();
        node.with_governed_capture(id("reader"), self.config.clone(), at(0), |s| {
            let f = &self.proof.owner;
            let pinned = receipts[SOURCE].raw.as_ref().unwrap();
            let source = f.sources[0].rights();
            assert_eq!(source.source.as_bytes(), pinned.source_sha256.as_bytes());
            assert_eq!(
                self.proof.raw.rights,
                RightsManifest::new([source]).unwrap()
            );
            let mut read_index = |witness: &Proof| {
                s.read_customer_index(Read {
                    posting: &self.p.posting(f),
                    handle: pinned,
                    original: &f.request().replay_open().unwrap(),
                    material: None,
                    cut,
                    query: &query,
                    mode: Mode::Historical,
                    access: Access {
                        catalog: &f.catalog,
                        policy: &f.policy(),
                        context: &f.context(),
                    },
                    time: clock(),
                    evidence: witness.evidence(self.p),
                    filing_act,
                    vintage,
                    patterns: &self.proof.patterns,
                    sender: &Label::public(),
                    view: &self.proof.view(),
                })
            };
            if let Some(trace) = first {
                // Bind a genuine second admission to the other company's
                // XML. Its digest and permission are valid, but its filer
                // cannot authorize this customer index.
                let began = Timer::now();
                let mut wrong = Proof::new(self.p, self.fixtures[SOURCE].clone(), self.p.bytes());
                let token = if self.p == West { "C900002" } else { "C900001" };
                wrong.xml = proof::EXPORT.replace("C001060", token);
                wrong.rebind_tariff();
                let error = read_index(&wrong)
                    .err()
                    .expect("other filer must be rejected");
                assert_eq!(error.code(), 242);
                trace.observe("filer", usize::from(error.code()), began);
            }
            let index = read_index(&self.proof).unwrap();
            // The standard posting plan and this multi-host invocation
            // must select the same access card on every replay.
            assert_eq!(index.run().source_card(), self.p.plan(f).unwrap().card());
            let read = |key: &str| {
                let g = &self.fixtures[key];
                let Projected::Visible(raw) = s.read_raw_at(
                    receipts[key].raw.as_ref().unwrap(),
                    &g.request().replay_open().unwrap(),
                    cut,
                    &g.catalog,
                    &g.policy(),
                    &g.context(),
                )?
                else {
                    return Err(CaptureError::Invalid("required input unavailable"));
                };
                assert_eq!(raw.bytes(), self.bodies[key]);
                assert_eq!(raw.scope(), &self.proof.decision);
                Ok(raw)
            };
            Ok(Opened {
                index,
                tariff: read(TARIFF)?,
                page: read(FORM)?,
                parent: self
                    .bodies
                    .contains_key(PARENT)
                    .then(|| read(PARENT))
                    .transpose()?,
            })
        })
        .unwrap()
    }
}
