//! GATE-DATA-04 is an operator-only, offline diagnostic. Only daemon startup
//! can supply the evidence. A caller cannot upload rows or assert a verdict.
use crate::daemon::{ServiceNode, ServiceReply};
use crate::session::{ServiceRoleCap, VerifiedSession};
use fpline_core::{Digest, WorldId, hash::hash};
use fpline_envelope::{ExitCode, JsonValue as J, json};
use fpline_harvest::archive_monitor::{
    AlarmKind, ArchiveSnapshotReceipt, ExpectedSnapshotRow, GATE_DATA_04_ID, MonitorAlarm,
    MonitorInput, MonitorStatus, RetentionProbeRecord, SnapshotObservationStatus as Status,
    SnapshotSlotKey, evaluate_archive_monitor, valid_decision_ref,
};
use std::collections::{BTreeMap, BTreeSet};

#[path = "archive_history.rs"]
mod history;
#[path = "archive_retention.rs"]
mod retention;

type Map = BTreeMap<String, J>;
type Checked<T> = Result<T, &'static str>;
const VERB: &str = "gate.run";

pub(crate) struct ArchiveReplay {
    world: WorldId,
    digest: Digest,
    data: Map,
    human: String,
    retention: Option<retention::Retained>,
}

fn fields<'a>(v: &'a J, names: &[&str]) -> Checked<&'a Map> {
    let J::Object(map) = v else {
        return Err("expected object");
    };
    if map.len() != names.len() || names.iter().any(|k| !map.contains_key(*k)) {
        return Err("missing or unknown archive field");
    }
    Ok(map)
}
fn string(v: &J) -> Checked<&str> {
    v.as_str()
        .filter(|s| {
            !s.is_empty() && s.len() <= 256 && s.trim() == *s && !s.chars().any(char::is_control)
        })
        .ok_or("expected bounded nonempty string")
}
fn number(v: &J) -> Checked<i64> {
    let J::Number(n) = v else {
        return Err("expected integer");
    };
    n.parse::<i64>()
        .ok()
        .filter(|x| *x >= 0)
        .ok_or("expected nonnegative integer")
}
fn boolean(v: &J) -> Checked<bool> {
    if let J::Bool(b) = v {
        Ok(*b)
    } else {
        Err("expected boolean")
    }
}
fn rows(v: &J) -> Checked<&[J]> {
    if let J::Array(list) = v {
        Ok(list)
    } else {
        Err("expected array")
    }
}
fn digest(v: &J) -> Checked<Digest> {
    Digest::parse_hex(string(v)?)
        .ok()
        .filter(|d| d.as_bytes() != &[0; 32])
        .ok_or("expected nonzero digest")
}
fn key(row: &Map) -> Checked<SnapshotSlotKey> {
    let pipeline = string(&row["pipeline"])?;
    let dataset = string(&row["dataset"])?;
    if !crate::ebb_posture::has_archive_pair(pipeline, dataset) {
        return Err("pair outside installed archive scope");
    }
    Ok(SnapshotSlotKey {
        pipeline: pipeline.into(),
        dataset: dataset.into(),
        gas_day: string(&row["gas_day"])?.into(),
        cycle_or_window: string(&row["cycle_or_window"])?.into(),
    })
}

#[derive(Default)]
struct Traffic {
    window_start: i64,
    prior_probe_receipts: BTreeSet<Digest>,
    requests: u64,
    denied: BTreeSet<Digest>,
    alarms: Vec<MonitorAlarm>,
}

fn decode(raw: &[u8]) -> Checked<(WorldId, MonitorInput, Traffic)> {
    let v = json::parse(raw).map_err(|_| "invalid bounded archive JSON")?;
    let root = fields(
        &v,
        &[
            "schema",
            "world",
            "window_start",
            "evaluated_at",
            "admitted_monitor_days",
            "calendar",
            "requests",
        ],
    )?;
    if string(&root["schema"])? != "fpline.archive-monitor/1" {
        return Err("unknown archive format");
    }
    let world = WorldId::parse(string(&root["world"])?).map_err(|_| "invalid archive world")?;
    let at = number(&root["evaluated_at"])?;
    let start = number(&root["window_start"])?;
    if start > at {
        return Err("archive window starts after evaluation cut");
    }
    let mut input = MonitorInput {
        evaluated_at_unix_secs: at,
        admitted_monitor_days: u32::try_from(number(&root["admitted_monitor_days"])?)
            .map_err(|_| "invalid days")?,
        expected_calendar: vec![],
        receipts: vec![],
        retention_probes: vec![],
    };
    let mut slots = BTreeSet::new();
    let mut pairs = BTreeSet::new();
    for v in rows(&root["calendar"])? {
        let row = fields(
            v,
            &[
                "pipeline",
                "dataset",
                "gas_day",
                "cycle_or_window",
                "schema_digest",
                "transactional",
            ],
        )?;
        let key = key(row)?;
        pairs.insert((key.pipeline.clone(), key.dataset.clone()));
        slots.insert(key.clone());
        input.expected_calendar.push(ExpectedSnapshotRow {
            key,
            expected_schema_fingerprint: digest(&row["schema_digest"])?,
            is_90d_transactional_window: boolean(&row["transactional"])?,
        });
    }
    if let Some(first) = slots.iter().map(|k| &k.gas_day).min() {
        let day = first
            .parse::<fpline_time::CivilDate>()
            .map_err(|_| "invalid first gas day")?;
        if day.unix_days() != start.div_euclid(86_400) {
            return Err("archive window does not start on first gas day");
        }
    }
    let mut traffic = Traffic {
        window_start: start,
        ..Traffic::default()
    };
    let mut seen = BTreeMap::new();
    for v in rows(&root["requests"])? {
        let row = fields(
            v,
            &[
                "request_digest",
                "pipeline",
                "dataset",
                "requested_at",
                "odr",
                "approved",
                "kind",
                "result",
            ],
        )?;
        let id = digest(&row["request_digest"])?;
        if let Some(prior) = seen.insert(id, v) {
            if prior != v {
                return Err("conflicting request digest");
            }
            continue;
        }
        let pipeline = string(&row["pipeline"])?.to_owned();
        let dataset = string(&row["dataset"])?.to_owned();
        if !pairs.contains(&(pipeline.clone(), dataset.clone())) {
            return Err("request outside monitored pair");
        }
        let requested = number(&row["requested_at"])?;
        if requested > at {
            return Err("request after evaluation cut");
        }
        let odr = match &row["odr"] {
            J::Null => None,
            v => Some(string(v)?.to_owned()),
        };
        let approved = boolean(&row["approved"])? && odr.as_deref().is_some_and(valid_decision_ref);
        let kind = string(&row["kind"])?;
        if !matches!(kind, "snapshot" | "retention_probe") {
            return Err("unknown request kind");
        }
        // A still-fresh retention probe can precede the reporting period.
        // Keep its evidence without adding its request to this period's totals.
        if requested < start && (kind != "retention_probe" || !approved || row["result"] == J::Null)
        {
            return Err("request outside archive window");
        }
        traffic.requests += u64::from(requested >= start);
        if !approved {
            traffic.denied.insert(id);
            traffic.alarms.push(MonitorAlarm {
                kind: AlarmKind::UnapprovedOrRevokedAccess,
                pipeline: pipeline.clone(),
                dataset: dataset.clone(),
                target: format!("request:{}", id.to_hex()),
                detected_at_unix_secs: requested,
                refusal_code: Some(340),
                detail: "unapproved or revoked archive request".into(),
            });
        }
        if row["result"] == J::Null {
            continue;
        }
        let result = if kind == "retention_probe" {
            fields(&row["result"], &["observed_at", "active", "receipt_digest"])?
        } else {
            fields(
                &row["result"],
                &[
                    "observed_at",
                    "active",
                    "receipt_digest",
                    "gas_day",
                    "cycle_or_window",
                    "status",
                    "raw_sha256",
                    "original_vintage",
                    "schema_digest",
                ],
            )?
        };
        let observed = number(&result["observed_at"])?;
        if observed < requested || observed > at {
            return Err("invalid observation time");
        }
        let active = boolean(&result["active"])? && approved;
        let receipt_digest = digest(&result["receipt_digest"])?;
        if kind == "retention_probe" {
            if observed < start {
                if !active {
                    return Err("invalid prior probe");
                }
                traffic.prior_probe_receipts.insert(receipt_digest);
            }
            input.retention_probes.push(RetentionProbeRecord {
                pipeline,
                dataset,
                probe_at_unix_secs: observed,
                receipt_digest,
                odr_decision_id: odr.unwrap_or_default(),
                approval_active: active,
            });
        } else {
            let key = SnapshotSlotKey {
                pipeline,
                dataset,
                gas_day: string(&result["gas_day"])?.into(),
                cycle_or_window: string(&result["cycle_or_window"])?.into(),
            };
            if !slots.contains(&key) {
                return Err("receipt outside expected calendar");
            }
            let status = match string(&result["status"])? {
                "complete" => Status::AdmittedComplete,
                "partial" => Status::PartialOrMalformed,
                "unsupported" => Status::FailoverOrUnchangedUnsupported,
                "outage" => Status::OutageMissing,
                "revoked" => Status::UnapprovedOrRevoked,
                _ => return Err("unknown snapshot state"),
            };
            input.receipts.push(ArchiveSnapshotReceipt {
                key,
                status,
                odr_decision_id: odr,
                approval_active: active,
                raw_sha256: digest(&result["raw_sha256"])?,
                receipt_digest,
                original_vintage: string(&result["original_vintage"])?.into(),
                observed_schema_fingerprint: digest(&result["schema_digest"])?,
                observed_at_unix_secs: observed,
            });
        }
    }
    Ok((world, input, traffic))
}

fn obj<const N: usize>(pairs: [(&str, J); N]) -> J {
    J::Object(pairs.into_iter().map(|(k, v)| (k.to_owned(), v)).collect())
}
fn alarm(a: &MonitorAlarm) -> J {
    let kind = match a.kind {
        AlarmKind::OutageMissingSnapshot => "outage",
        AlarmKind::SchemaDrift => "schema_drift",
        AlarmKind::MissedTransactionalWindow90d => "missed_90d",
        AlarmKind::RetentionProbeStale => "stale_probe",
        AlarmKind::UnapprovedOrRevokedAccess => "unapproved",
        AlarmKind::CoverageBelowThreshold => "coverage",
    };
    obj([
        ("kind", J::string(kind)),
        ("pipeline", J::string(&a.pipeline)),
        ("dataset", J::string(&a.dataset)),
        ("target", J::string(&a.target)),
        (
            "detected_at",
            J::Number(a.detected_at_unix_secs.to_string()),
        ),
        (
            "refusal_code",
            a.refusal_code
                .map_or(J::Null, |code| J::unsigned(code.into())),
        ),
        ("detail", J::string(&a.detail)),
    ])
}

fn evaluate(
    world: WorldId,
    pin: Option<Digest>,
    input: &MonitorInput,
    mut traffic: Traffic,
) -> Checked<ArchiveReplay> {
    let report = evaluate_archive_monitor(input)
        .map_err(|_| "invalid archive calendar or receipt lineage")?;
    let prior = traffic.prior_probe_receipts.len() as u64;
    let admissions = report
        .distinct_admissions
        .checked_sub(prior)
        .ok_or("unmatched prior probe")?;
    let status = if traffic.denied.is_empty() {
        report.status
    } else {
        MonitorStatus::Fail
    };
    traffic.alarms.extend(report.alarms);
    traffic.alarms.sort();
    let probes = report
        .probe_ages_days
        .iter()
        .map(|(pair, age)| {
            obj([
                ("pipeline", J::string(&pair.0)),
                ("dataset", J::string(&pair.1)),
                ("age_days", age.map_or(J::Null, |d| J::unsigned(d as u64))),
                (
                    "receipt_digest",
                    report
                        .latest_probe_receipts
                        .get(pair)
                        .map_or(J::Null, |d| J::string(d.to_hex())),
                ),
            ])
        })
        .collect();
    let mut data: Map = BTreeMap::from([
        ("gate_id".into(), J::string(GATE_DATA_04_ID)),
        (
            "catalog_digest".into(),
            J::string(
                crate::ebb_posture::installed_catalog()
                    .ok_or("archive source catalog unavailable")?
                    .digest()
                    .to_hex(),
            ),
        ),
        ("world".into(), J::string(world.to_string())),
        (
            "basis".into(),
            J::string(if pin.is_some() {
                "offline_replay"
            } else {
                "no_evidence"
            }),
        ),
        ("status".into(), J::string(status.as_str())),
        ("registered".into(), J::Bool(false)),
        ("outside_milestone_acceptance_closure".into(), J::Bool(true)),
        (
            "input_digest".into(),
            pin.map_or(J::Null, |d| J::string(d.to_hex())),
        ),
        (
            "monitor_digest".into(),
            J::string(report.report_digest.to_hex()),
        ),
        (
            "window_start".into(),
            pin.map_or(J::Null, |_| J::Number(traffic.window_start.to_string())),
        ),
        (
            "evaluated_at".into(),
            pin.map_or(J::Null, |_| {
                J::Number(report.evaluated_at_unix_secs.to_string())
            }),
        ),
        (
            "admitted_monitor_days".into(),
            J::unsigned(report.admitted_monitor_days.into()),
        ),
        (
            "calendar_days".into(),
            J::unsigned(report.calendar_days.into()),
        ),
        (
            "required_monitor_days".into(),
            J::unsigned(report.required_monitor_days.into()),
        ),
        ("window_complete".into(), J::Bool(report.window_complete)),
        (
            "expected_snapshots".into(),
            J::unsigned(report.expected_snapshots),
        ),
        (
            "admitted_complete_snapshots".into(),
            J::unsigned(report.admitted_complete_snapshots),
        ),
        ("coverage_bps".into(), J::unsigned(report.coverage_bps)),
        (
            "coverage_meets_threshold".into(),
            J::Bool(report.coverage_meets_threshold),
        ),
        (
            "missed_90d_windows".into(),
            J::unsigned(report.missed_90d_windows),
        ),
        ("distinct_requests".into(), J::unsigned(traffic.requests)),
        (
            "disallowed_requests".into(),
            J::unsigned(traffic.denied.len() as u64),
        ),
        ("distinct_admissions".into(), J::unsigned(admissions)),
        ("prior_probe_receipts".into(), J::unsigned(prior)),
        (
            "disallowed_admissions".into(),
            J::unsigned(report.disallowed_admissions),
        ),
        ("probes".into(), J::Array(probes)),
        (
            "alarms".into(),
            J::Array(traffic.alarms.iter().map(alarm).collect()),
        ),
    ]);
    let bytes = json::encode_object(&data).map_err(|_| "archive report exceeds size limit")?;
    if bytes.len() > json::MAX_BYTES - 8192 {
        return Err("archive report exceeds envelope budget");
    }
    let digest = hash(&bytes);
    data.insert("evaluation_digest".into(), J::string(digest.to_hex()));
    let human = format!(
        "GATE-DATA-04 {} · {}/{} snapshots, {} of 30 gas days, {} missed transaction windows, {} alarms. Offline diagnostic only. No collection or gate registration.",
        status.as_str(),
        report.admitted_complete_snapshots,
        report.expected_snapshots,
        report.calendar_days.min(report.admitted_monitor_days),
        report.missed_90d_windows,
        traffic.alarms.len()
    );
    Ok(ArchiveReplay {
        world,
        digest,
        data,
        human,
        retention: None,
    })
}

impl ServiceNode {
    pub fn install_archive_monitor(&mut self, raw: &[u8], pin: Digest) -> Checked<()> {
        if self.archive_monitor.is_some() || raw.len() > json::MAX_BYTES || hash(raw) != pin {
            return Err("duplicate, oversized or unpinned archive input");
        }
        let (world, input, traffic) = decode(raw)?;
        if &world != self.sessions.active_world() || matches!(world, WorldId::Live { .. }) {
            return Err("archive world mismatch");
        }
        self.archive_monitor = Some(evaluate(world, Some(pin), &input, traffic)?);
        Ok(())
    }

    pub(crate) fn handle_archive_monitor(
        &self,
        session: &VerifiedSession,
        args: &Map,
    ) -> ServiceReply {
        if let Err(e) = self
            .sessions
            .require_role(session, ServiceRoleCap::OperatorRead)
        {
            return self.reply_auth_err(VERB, &e);
        }
        let usage = || {
            self.reply_refusal(
                VERB,
                201,
                "InvalidArg",
                "Use gate run GATE-DATA-04 or KA-DATA-10 with optional --expected-digest <evaluation digest>.",
                ExitCode::Usage,
                vec![],
            )
        };
        if args
            .keys()
            .any(|k| !matches!(k.as_str(), "gate_id" | "expected_digest"))
        {
            return usage();
        }
        let expected = match args.get("expected_digest") {
            Some(v) => match digest(v) {
                Ok(d) => Some(d),
                Err(_) => return usage(),
            },
            None => None,
        };
        let empty;
        let history = args.get("gate_id").and_then(J::as_str).map(str::trim) == Some(history::GATE);
        let installed = if history {
            &self.archive_history
        } else {
            &self.archive_monitor
        };
        let replay = match installed {
            Some(saved) => saved,
            None => {
                let input = MonitorInput {
                    evaluated_at_unix_secs: 0,
                    admitted_monitor_days: 0,
                    expected_calendar: vec![],
                    receipts: vec![],
                    retention_probes: vec![],
                };
                let Ok(default) = (if history {
                    history::unavailable(session.world.clone())
                } else {
                    evaluate(session.world.clone(), None, &input, Traffic::default())
                }) else {
                    return self.reply_refusal(
                        VERB,
                        542,
                        "MonitorUnavailable",
                        "Cannot evaluate archive posture.",
                        ExitCode::Degraded,
                        vec![],
                    );
                };
                empty = default;
                &empty
            }
        };
        if replay.world != session.world {
            return self.reply_refusal(
                VERB,
                305,
                "WorldMismatch",
                "Archive evidence belongs to another world.",
                ExitCode::Authorization,
                vec![],
            );
        }
        if expected.is_some_and(|d| d != replay.digest) {
            return self.reply_refusal(
                VERB,
                614,
                "ReplayMismatch",
                "Archive evaluation differs from the expected digest.",
                ExitCode::Authorization,
                vec![],
            );
        }
        self.reply_ok(VERB, None, replay.data.clone(), replay.human.clone())
    }
}
