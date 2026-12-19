//! An approved workpaper cuts a prefix of one authenticated month. Retain
//! canonical signed bytes once, without the signing key. A historical read
//! never includes a newer package digest or current balances.
use super::*;
use fpline_envelope::json;
use fpline_fa_bridge::{ChartOfAccounts, OutboxLog, ShadowExecutor, month};
use std::{collections::BTreeSet, sync::Arc};

pub(super) struct BillingCut {
    pub system: String,
    pub plan: Digest,
    pub anchor: String,
    pub anchor_digest: Digest,
    pub input: Digest,
}

impl BillingCut {
    fn valid(&self, node: &ServiceNode, period: &str) -> bool {
        node.anchor_at(&self.anchor)
            .is_some_and(|a| a.digest() == self.anchor_digest)
            && node
                .billing_inputs(
                    &self.system,
                    period,
                    self.plan,
                    Some(&self.anchor),
                    transport::OPERATOR,
                )
                .is_ok_and(|inputs| inputs.digest == self.input)
    }
    fn evidence(&self) -> J {
        obj([
            ("system", J::string(&self.system)),
            ("meter_plan", J::string(self.plan.to_hex())),
            ("anchor", J::string(&self.anchor)),
            ("anchor_digest", J::string(self.anchor_digest.to_hex())),
            ("input", J::string(self.input.to_hex())),
        ])
    }
}

// Preserve exactly the bytes hashed into this approval. Rebuilding the
// report from the period's current Costs would pick up later corrections.
struct StationCut {
    snapshot: Arc<station::Snapshot>,
    report: Vec<u8>,
}

struct Cut {
    recorded: String,
    paper: Digest,
    digest: Digest,
    end: usize,
    billing: Option<BillingCut>,
    station: Option<StationCut>,
    approval: J,
    active: BTreeSet<String>,
    result: Map,
}

pub(super) struct Selection<'a> {
    pub recorded: &'a str,
    pub approved: &'a str,
    pub digest: Option<Digest>,
    pub station_detail: bool,
}

#[derive(Default)]
pub(super) struct Archive {
    frames: Vec<J>,
    cuts: Vec<Cut>,
}

impl Archive {
    // A carry has no new billing input. The last price, withdrawal or
    // settlement still constrains the next approval that consumes one.
    pub(super) fn last_billing_anchor(&self) -> Option<&str> {
        self.cuts
            .iter()
            .rev()
            .find_map(|cut| cut.billing.as_ref().map(|b| b.anchor.as_str()))
    }

    // The newest earlier approval supplies linepack. If all approvals are
    // later, return the first so an adjoining series can reject a future cut.
    pub(super) fn station_at(&self, number: u64) -> Option<&station::Snapshot> {
        let mut stations = self
            .cuts
            .iter()
            .filter_map(|cut| cut.station.as_ref().map(|s| s.snapshot.as_ref()));
        let first = stations.next()?;
        Some(stations.rev().find(|s| s.number <= number).unwrap_or(first))
    }

    pub(super) fn station_sources_valid(&self, node: &ServiceNode) -> bool {
        Self::check_stations(node, &self.cuts)
    }

    fn check_stations(node: &ServiceNode, cuts: &[Cut]) -> bool {
        let mut checked = BTreeSet::new();
        cuts.iter()
            .filter_map(|c| c.station.as_ref())
            .all(|s| s.snapshot.valid(node, &mut checked))
    }

    pub(super) fn matches_final(&self, fold: &ShadowFold) -> bool {
        self.cuts.last().is_some_and(|cut| {
            fold.basis_state().as_str() == BASIS
                && fold.active_keys == cut.active
                && fold.applied_keys.len() == cut.end
                && cut.result.get("fold_digest") == Some(&J::string(&fold.fold_digest))
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn record(
        &mut self,
        node: &ServiceNode,
        p: &Workpaper,
        log: &OutboxLog,
        receipts: &[J],
        inventory: Vec<String>,
        transport: Option<&transport::Binding>,
        accruals: Option<&accruals::Costs>,
        chart: &ChartOfAccounts,
        secret: &str,
    ) -> Checked<()> {
        let end = receipts.len();
        if end != log.documents().len() || end < self.frames.len() {
            return Err("incomplete signed month");
        }
        let extended = accruals
            .is_some()
            .then(ChartOfAccounts::part201_accruals)
            .transpose()
            .map_err(|_| "gas operating chart")?;
        let fold = ShadowExecutor::new(extended.as_ref().unwrap_or(chart), BTreeMap::new())
            .fold(log.documents(), secret)
            .map_err(|_| "invalid shadow prefix")?;
        let count = inventory.len();
        let active: BTreeSet<_> = inventory.into_iter().collect();
        if fold.basis_state().as_str() != BASIS
            || count != active.len()
            || active != fold.active_keys
        {
            return Err("inconsistent shadow receipt");
        }
        for (doc, receipt) in log.documents().iter().zip(receipts).skip(self.frames.len()) {
            let raw = doc.encode_json().map_err(|_| "month encoding")?;
            let key = &doc.body.key;
            let wp = doc.body.workpaper.as_ref().ok_or("unbound workpaper")?;
            if receipt.get("key").and_then(J::as_str) != Some(key.as_str())
                || receipt.get("body_digest").and_then(J::as_str) != Some(doc.body_digest.as_str())
                || receipt.get("predecessor").and_then(J::as_str)
                    != Some(wp.expected_predecessor.as_str())
                || wp.workpaper_digest != format!("blake3:{}", p.source_digest.to_hex())
            {
                return Err("outbox receipt mismatch");
            }
            self.frames.push(obj([
                ("key", J::string(key.as_str())),
                ("generation", J::string(key.generation().to_string())),
                ("body_digest", J::string(&doc.body_digest)),
                ("predecessor", J::string(&wp.expected_predecessor)),
                ("digest", J::string(hash(&raw).to_hex())),
                (
                    "document",
                    J::string(String::from_utf8(raw).map_err(|_| "month encoding")?),
                ),
            ]));
        }
        let (billing, status) = match transport {
            Some(t) => t.export_snapshot(node)?,
            None => (None, J::Null),
        };
        // A cut combining billing with station measurements must describe
        // one Trench snapshot, even if both snapshots independently verify.
        let stations = accruals.and_then(|a| a.stations.as_ref());
        if let (Some(b), Some(s)) = (&billing, stations)
            && b.anchor != s.snapshot.anchor
        {
            return Err("different station and billing cuts");
        }
        let recorded = billing
            .as_ref()
            .map(|b| b.anchor.clone())
            .or_else(|| stations.map(|s| s.snapshot.anchor.clone()))
            .unwrap_or_else(|| p.ledger.to_hex());
        let mut approval = obj([
            ("recorded", J::string(&recorded)),
            ("generation", J::string(p.generation.to_string())),
            ("workpaper", J::string(p.locator.to_string())),
            ("digest", J::string(p.source_digest.to_hex())),
            ("approval", J::string(p.approval.to_string())),
            ("policy", J::string(p.policy.to_string())),
            ("ledger", J::string(p.ledger.to_hex())),
            (
                "effective_date",
                J::string(p.period.end_inclusive().to_string()),
            ),
            (
                "replaces",
                p.replaces.map_or(J::Null, |d| J::string(d.to_hex())),
            ),
            ("end", J::string(end.to_string())),
            ("head", J::string(log.head_digest())),
            (
                "active_keys",
                J::Array(active.iter().map(J::string).collect()),
            ),
            (
                "billing",
                billing.as_ref().map_or(J::Null, BillingCut::evidence),
            ),
            ("transport", status),
        ]);
        if let (Some(binding), J::Object(row)) = (transport, &mut approval) {
            let prices = binding.tracker_inputs();
            if let Some(input) = &binding.tracker_billing {
                let name = if prices.is_some() {
                    "tracker_billing"
                } else {
                    "withdrawal_billing"
                };
                row.insert(name.into(), input.clone());
            }
            if let Some(prices) = prices {
                if let Some(s) = stations {
                    for price in replay::array(&prices)? {
                        let boundary = price.get("boundary").and_then(J::as_str);
                        let tracker = price
                            .get("document")
                            .and_then(|d| d.get("tracker"))
                            .and_then(J::as_str);
                        crate::station_capture::check_tracker_route(
                            &s.detail,
                            boundary.ok_or("missing fuel boundary")?,
                            tracker.ok_or("missing fuel tracker")?,
                        )?;
                    }
                }
                row.insert("tracker_inputs".into(), prices);
            }
            if let Some(inputs) = binding.settlement_inputs()? {
                row.insert("settlement_inputs".into(), inputs);
            }
            if let Some(quote) = binding.refund() {
                row.insert("refund_bills".into(), quote.bills.clone());
            }
        }
        let station = if let Some(s) = stations {
            let J::Object(row) = &mut approval else {
                return Err("station approval");
            };
            let report = json::encode(&s.detail).map_err(|_| "station detail")?;
            row.insert(
                "stations".into(),
                obj([
                    ("anchor", J::string(&s.snapshot.anchor)),
                    (
                        "anchor_digest",
                        J::string(s.snapshot.anchor_digest.to_hex()),
                    ),
                    ("detail_digest", J::string(hash(&report).to_hex())),
                ]),
            );
            Some(StationCut {
                snapshot: Arc::clone(&s.snapshot),
                report,
            })
        } else {
            None
        };
        let mut trial = Map::new();
        for (k, r) in &fold.trial_balance {
            if k.entity != p.book.entity
                || k.currency != "USD"
                || trial
                    .insert(
                        k.account.clone(),
                        obj([
                            ("credit", money(r.credit_minor)),
                            ("debit", money(r.debit_minor)),
                        ]),
                    )
                    .is_some()
            {
                return Err("mixed month trial");
            }
        }
        let mut result = Map::from([
            ("schema".into(), J::string(month::SCHEMA)),
            ("basis_state".into(), J::string(BASIS)),
            (
                "world".into(),
                J::string(node.sessions.active_world().to_string()),
            ),
            ("book".into(), J::string(p.book.id)),
            ("entity".into(), J::string(p.book.entity)),
            ("period".into(), J::string(p.period.to_string())),
            ("chart_digest".into(), J::string(fold.chart_digest)),
            ("fold_digest".into(), J::string(fold.fold_digest)),
            ("active_count".into(), J::string(count.to_string())),
            (
                "register_count".into(),
                J::string(fold.register.len().to_string()),
            ),
            ("trial_cents".into(), J::Object(trial)),
        ]);
        // The paper digest excludes the approval identifier and prior
        // receipts. Pin the complete signed prefix here, while the signer
        // is available. Discovery never needs to re-encode the journal.
        let mut signed = Self::materialize(&self.frames, &self.cuts, &approval, result.clone());
        let unsigned = json::encode_object(&signed).map_err(|_| "month encoding")?;
        let mac = J::string(month::sign_manifest(&unsigned, secret)?);
        signed.insert("manifest_mac".into(), mac.clone());
        result.insert("manifest_mac".into(), mac);
        let digest = hash(&json::encode_object(&signed).map_err(|_| "month encoding")?);
        self.cuts.push(Cut {
            recorded,
            paper: p.source_digest,
            digest,
            end,
            billing,
            station,
            approval,
            active,
            result,
        });
        Ok(())
    }

    fn materialize(frames: &[J], earlier: &[Cut], approval: &J, mut result: Map) -> Map {
        result.insert(
            "vintages".into(),
            J::Array(
                earlier
                    .iter()
                    .map(|c| c.approval.clone())
                    .chain(std::iter::once(approval.clone()))
                    .collect(),
            ),
        );
        result.insert("documents".into(), J::Array(frames.to_vec()));
        result
    }

    pub(super) fn selections(&self) -> J {
        J::Array(
            self.cuts
                .iter()
                .map(|c| {
                    obj([
                        ("outbox_at", J::string(&c.recorded)),
                        ("approved_digest", J::string(c.paper.to_hex())),
                        ("outbox_digest", J::string(c.digest.to_hex())),
                    ])
                })
                .collect(),
        )
    }

    fn select(
        &self,
        node: &ServiceNode,
        period: &str,
        selection: &Selection<'_>,
    ) -> Checked<(&Cut, J)> {
        let index = self
            .cuts
            .iter()
            .position(|c| {
                c.recorded == selection.recorded
                    && c.paper.to_hex() == selection.approved
                    && selection.digest.is_none_or(|pin| pin == c.digest)
            })
            .ok_or("unknown workpaper cut")?;
        let prefix = &self.cuts[..=index];
        if !Self::check_stations(node, prefix) {
            return Err("stale station provenance");
        }
        for c in prefix {
            if let Some(b) = &c.billing
                && !b.valid(node, period)
            {
                return Err("stale transport provenance");
            }
        }
        let (cut, earlier) = prefix.split_last().ok_or("missing approval")?;
        let frames = self
            .frames
            .get(..cut.end)
            .ok_or("incomplete signed month")?;
        let month = Self::materialize(frames, earlier, &cut.approval, cut.result.clone());
        Ok((cut, J::Object(month)))
    }
}

impl ServiceNode {
    pub(super) fn export_month(
        &self,
        session: &VerifiedSession,
        p: &Period,
        package: Digest,
        selection: &Selection<'_>,
    ) -> ServiceReply {
        const VERB: &str = "books.slot.show";
        if let Some(link) = &p.transport
            && let Err(reply) = link.authorize(self, session, VERB)
        {
            return reply;
        }
        let Ok((cut, month)) = p
            .archive
            .select(self, &p.current.period.to_string(), selection)
        else {
            return self.reply_refusal(
                VERB,
                561,
                "StaleAnchor",
                "Check the recorded cut, approved workpaper and signed outbox digest against the retained selection.",
                ExitCode::Conflict,
                vec![],
            );
        };
        let Ok(bytes) = json::encode(&month) else {
            return self.reply_refusal(
                VERB,
                516,
                "EntryBudgetExceeded",
                "Signed month exceeds the read budget.",
                ExitCode::DomainLaw,
                vec![],
            );
        };
        if hash(&bytes) != cut.digest {
            return self.reply_refusal(
                VERB,
                561,
                "StaleAnchor",
                "Restore the signed month for this approval.",
                ExitCode::Conflict,
                vec![],
            );
        }
        let pin = cut.digest.to_hex();
        // The response identifies the installation. Only the selected prefix
        // is part of the durable export and its pin.
        let mut data = Map::from([
            ("outbox".into(), month),
            ("outbox_digest".into(), J::string(&pin)),
            ("package_digest".into(), J::string(package.to_hex())),
            ("world".into(), J::string(session.world.to_string())),
            ("basis_state".into(), J::string(BASIS)),
            ("synthetic".into(), J::Bool(true)),
        ]);
        if selection.station_detail {
            let Some(station) = &cut.station else {
                return self.reply_refusal(
                    VERB,
                    201,
                    "NoClaimInDomain",
                    "The selected workpaper has no station observations.",
                    ExitCode::DomainLaw,
                    vec![],
                );
            };
            let Ok(report) = json::parse(&station.report) else {
                return self.reply_refusal(
                    VERB,
                    561,
                    "StaleAnchor",
                    "Restore the approved station report for this cut.",
                    ExitCode::Conflict,
                    vec![],
                );
            };
            data.insert("station_detail".into(), report);
        }
        let anchor = (cut.billing.is_some() || cut.station.is_some()).then(|| cut.recorded.clone());
        let reply = self.reply_ok(
            VERB,
            anchor,
            data,
            format!(
                "{BASIS} · signed synthetic month · {} {} · {pin}",
                p.current.book.id, p.current.period
            ),
        );
        if reply.exit == ExitCode::Ok && crate::daemon::check_success_wire_reply(&reply).is_err() {
            return self.reply_refusal(
                VERB,
                516,
                "EntryBudgetExceeded",
                "The requested signed month reply exceeds the read budget.",
                ExitCode::DomainLaw,
                vec![],
            );
        }
        reply
    }
}
