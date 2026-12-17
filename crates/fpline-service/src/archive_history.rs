//! Operator-only, owner-pinned GTN replay at an original evidence cut.
//! The service never fetches, publishes or authorizes an archive from this file.
use super::{
    ArchiveReplay, Checked, Map, ServiceNode, boolean, digest, fields, number, obj, rows, string,
};
use fpline_core::{AnchorId, Digest, WorldId, hash::hash};
use fpline_envelope::{JsonValue as J, json};
use fpline_harvest::archive::{
    Availability, BACKFILL_LIMIT, Capture, ExpectedDay, FORWARD_RESERVE, History, PARSER, Probe,
    TSP, Window, replay_history,
};
use fpline_time::CivilDate;
use std::collections::{BTreeMap, BTreeSet};

pub(super) const GATE: &str = "KA-DATA-10";

fn names(v: &J) -> Checked<BTreeSet<String>> {
    let mut set = BTreeSet::new();
    for value in rows(v)? {
        if !set.insert(string(value)?.to_owned()) {
            return Err("duplicate expected location or cycle");
        }
    }
    Ok(set)
}
fn date(value: &J) -> Checked<CivilDate> {
    string(value)?.parse().map_err(|_| "expected gas day")
}
fn window(row: &Map) -> Checked<Window> {
    Ok(Window {
        first: date(&row["first"])?,
        last: date(&row["last"])?,
    })
}
fn day(d: Option<CivilDate>) -> J {
    d.map_or(J::Null, |v| J::string(v.to_string()))
}
fn integer(n: i64) -> J {
    J::Number(n.to_string())
}

fn decode(root: &Map) -> Checked<History> {
    if string(&root["schema"])? != "fpline.archive-history/1"
        || string(&root["source"])? != "ebb.gtn"
        || string(&root["dataset"])? != "ebb.oac"
        || !crate::ebb_posture::has_archive_pair("ebb.gtn", "ebb.oac")
    {
        return Err("expected installed GTN Historical OAC scope");
    }
    AnchorId::parse(string(&root["anchor"])?).map_err(|_| "invalid archive anchor")?;
    digest(&root["terms_digest"])?;
    if root["previous_probe"] != J::Null {
        digest(&root["previous_probe"])?;
    }
    let revoked_at = if root["revoked_at"] == J::Null {
        if root["revocation_receipt"] != J::Null {
            return Err("missing revocation time");
        }
        None
    } else {
        digest(&root["revocation_receipt"])?;
        Some(number(&root["revoked_at"])?)
    };
    let odr = if root["odr"] == J::Null {
        if root["approval_receipt"] != J::Null {
            return Err("missing owner reference");
        }
        String::new()
    } else {
        digest(&root["approval_receipt"])?;
        string(&root["odr"])?.to_owned()
    };
    let mut expected = BTreeMap::new();
    for row in rows(&root["expected"])? {
        let r = fields(row, &["gas_day", "locations", "cycles"])?;
        let shape = ExpectedDay {
            locations: names(&r["locations"])?,
            cycles: names(&r["cycles"])?,
        };
        if expected.insert(date(&r["gas_day"])?, shape).is_some() {
            return Err("duplicate calendar day");
        }
    }
    let mut captures = vec![];
    for row in rows(&root["pages"])? {
        let r = fields(
            row,
            &[
                "request",
                "batch",
                "first",
                "last",
                "offset",
                "requested_at",
                "observed_at",
                "status",
                "admitted",
                "sha256",
                "body",
            ],
        )?;
        let body = r["body"]
            .as_str()
            .ok_or("expected original page text")?
            .to_owned();
        captures.push(Capture {
            request: digest(&r["request"])?,
            batch: digest(&r["batch"])?,
            window: window(r)?,
            offset: u32::try_from(number(&r["offset"])?).map_err(|_| "invalid offset")?,
            requested_at: number(&r["requested_at"])?,
            observed_at: number(&r["observed_at"])?,
            status: u16::try_from(number(&r["status"])?).map_err(|_| "invalid status")?,
            admitted: boolean(&r["admitted"])?,
            sha256: digest(&r["sha256"])?,
            body,
        });
    }
    Ok(History {
        scope: window(root)?,
        expected,
        at: number(&root["evaluated_at"])?,
        odr,
        valid_from: number(&root["valid_from"])?,
        revoked_at,
        captures,
    })
}

// A catalogue can keep an old event under consideration without supplying
// any of its bytes, an admission, or evidence of absence outside its span.
fn catalogue_queries(v: &J) -> Checked<J> {
    use fpline_harvest::archive::{CatalogueCoverage as C, catalogue_at};
    let queries = rows(v)?;
    if queries.len() > 256 {
        return Err("too many catalogue queries");
    }
    let mut result = Vec::with_capacity(queries.len());
    for q in queries {
        let row = fields(q, &["first", "last", "gas_day", "class", "witness"])?;
        let witness = digest(&row["witness"])?;
        let claim = match string(&row["class"])? {
            "purchasable" => C::Purchasable { catalogue: witness },
            "independently_archived" => C::IndependentlyArchived { holder: witness },
            "absent" => C::Absent { evidence: witness },
            _ => return Err("invalid catalogue evidence class"),
        };
        let state = match catalogue_at(date(&row["gas_day"])?, window(row)?, claim)? {
            C::Unknown => "unknown",
            C::Absent { .. } => "absent",
            C::Purchasable { .. } => "purchasable",
            C::IndependentlyArchived { .. } => "independently_archived",
        };
        result.push(obj([
            ("gas_day", row["gas_day"].clone()),
            ("witness", row["witness"].clone()),
            ("state", J::string(state)),
            ("operational_use", J::Bool(false)),
        ]));
    }
    Ok(J::Array(result))
}

fn report(p: &Probe) -> Map {
    let intervals = p
        .intervals
        .iter()
        .map(|i| {
            obj([
                ("first", day(Some(i.window.first))),
                ("last", day(Some(i.window.last))),
                (
                    "state",
                    J::string(match i.state {
                        Availability::Served => "served",
                        Availability::Empty => "empty_reply",
                        Availability::Incomplete => "incomplete",
                        Availability::Unknown => "unknown",
                    }),
                ),
            ])
        })
        .collect();
    let cursors = p
        .gaps
        .iter()
        .map(|g| {
            obj([
                ("batch", J::string(g.batch.to_hex())),
                ("next_offset", J::unsigned(g.next_offset.into())),
                ("first", day(Some(g.window.first))),
                ("last", day(Some(g.window.last))),
            ])
        })
        .collect();
    let facts = p
        .facts
        .iter()
        .map(|(key, f)| {
            obj([
                ("gas_day", day(Some(key.gas_day))),
                ("point", J::string(&key.location)),
                ("cycle", J::string(&key.cycle)),
                ("original_vintage", J::string(&key.published)),
                ("observed_at", integer(f.observed_at)),
                ("request", J::string(f.request.to_hex())),
                ("source_sha256", J::string(f.sha256.to_hex())),
                ("locator", J::string(format!("/rows/{}", f.row))),
                ("design", integer(f.values.design.0)),
                ("operating", integer(f.values.operating.0)),
                ("scheduled", integer(f.values.scheduled.0)),
                ("oac", integer(f.values.oac.0)),
            ])
        })
        .collect();
    let empty = p
        .empty_hashes
        .iter()
        .map(|(d, h)| {
            obj([
                ("gas_day", day(Some(*d))),
                ("sha256", J::string(h.to_hex())),
            ])
        })
        .collect();
    BTreeMap::from([
        ("checkpoint".into(), J::string(p.checkpoint.to_hex())),
        ("first_observed".into(), day(p.first)),
        ("last_observed".into(), day(p.last)),
        ("intervals".into(), J::Array(intervals)),
        ("empty_replies".into(), J::Array(empty)),
        (
            "holes".into(),
            J::Array(p.holes.iter().map(|d| day(Some(*d))).collect()),
        ),
        ("pagination_gaps".into(), J::Array(cursors)),
        ("postings".into(), J::Array(facts)),
        ("requests".into(), J::unsigned(p.requests)),
        ("body_bytes".into(), J::unsigned(p.bytes)),
        ("disallowed_requests".into(), J::unsigned(p.denied_requests)),
        ("denied_admissions".into(), J::unsigned(p.denied_admissions)),
        ("unsupported_replies".into(), J::unsigned(p.unsupported)),
        ("two_day_matches".into(), J::unsigned(p.range_matches)),
        ("two_day_mismatches".into(), J::unsigned(p.range_mismatches)),
        (
            "measured_days".into(),
            if p.first.is_some() {
                J::unsigned(p.measured_days)
            } else {
                J::Null
            },
        ),
        (
            "minimum_requests".into(),
            if p.first.is_some() {
                J::unsigned(p.minimum_requests)
            } else {
                J::Null
            },
        ),
        (
            "minimum_backfill_days".into(),
            if p.first.is_some() {
                J::unsigned(p.minimum_backfill_days)
            } else {
                J::Null
            },
        ),
    ])
}

fn finish(
    world: WorldId,
    pin: Option<Digest>,
    mut data: Map,
    disposition: &str,
) -> Checked<ArchiveReplay> {
    let catalog = crate::ebb_posture::installed_catalog().ok_or("archive catalog unavailable")?;
    let gates = fpline_registry::canonical::CanonicalGates::embedded();
    let mut stages = vec![];
    for name in [
        "KA-DATA-05/M3/gtn-capacity",
        "KA-DATA-09/M3/gtn-final-cycle",
    ] {
        let stage = gates
            .stages()
            .iter()
            .find(|s| s.stage == name && s.acceptance_class == "cond:OPEN-EBB-HARVEST")
            .ok_or("unregistered GTN conditional stage")?;
        stages.push(obj([
            ("stage", J::string(&stage.stage)),
            ("outcome", J::string("NOT-RUN")),
            ("condition", J::string(&stage.acceptance_class)),
            ("archive_disposition", J::string(disposition)),
        ]));
    }
    data.extend([
        ("conditional_stages".into(), J::Array(stages)),
        (
            "gate_registry_digest".into(),
            J::string(gates.digest().to_hex()),
        ),
        (
            "refusal_code".into(),
            if disposition == "refused" {
                J::unsigned(340)
            } else {
                J::Null
            },
        ),
        ("gate_id".into(), J::string(GATE)),
        ("world".into(), J::string(world.to_string())),
        (
            "basis".into(),
            J::string(if pin.is_some() {
                "offline_replay"
            } else {
                "no_evidence"
            }),
        ),
        (
            "input_digest".into(),
            pin.map_or(J::Null, |d| J::string(d.to_hex())),
        ),
        (
            "catalog_digest".into(),
            J::string(catalog.digest().to_hex()),
        ),
        ("source".into(), J::string("ebb.gtn")),
        ("dataset".into(), J::string("ebb.oac")),
        ("tsp".into(), J::string(TSP)),
        ("parser".into(), J::string(PARSER)),
        ("unit".into(), J::string("MMBtu")),
        ("scheduled_is_measurement".into(), J::Bool(false)),
        ("floor".into(), J::string("unknown")),
        ("disposition".into(), J::string(disposition)),
        (
            "forward_reserve".into(),
            J::unsigned(FORWARD_RESERVE.into()),
        ),
        ("backfill_limit".into(), J::unsigned(BACKFILL_LIMIT.into())),
        ("registered".into(), J::Bool(false)),
        ("operational_use".into(), J::Bool(false)),
        ("live_requests".into(), J::unsigned(0)),
        ("status".into(), J::string("NOT-RUN")),
        ("outside_milestone_acceptance_closure".into(), J::Bool(true)),
    ]);
    let encoded = json::encode_object(&data).map_err(|_| "archive history exceeds report limit")?;
    if encoded.len() > json::MAX_BYTES - 8192 {
        return Err("archive history exceeds envelope budget");
    }
    let digest = hash(&encoded);
    data.insert("evaluation_digest".into(), J::string(digest.to_hex()));
    let first = data
        .get("first_observed")
        .and_then(J::as_str)
        .unwrap_or("unknown");
    let count = match data.get("postings") {
        Some(J::Array(v)) => v.len(),
        _ => 0,
    };
    let human = format!(
        "KA-DATA-10 · GTN {disposition} · first observed {first} · {count} postings · floor unknown. Live probe NOT-RUN. No collection or operational use."
    );
    Ok(ArchiveReplay {
        world,
        digest,
        data,
        human,
        retention: None,
    })
}

pub(super) fn unavailable(world: WorldId) -> Checked<ArchiveReplay> {
    finish(
        world,
        None,
        Map::from([
            ("requests".into(), J::unsigned(0)),
            ("first_observed".into(), J::Null),
            ("postings".into(), J::Array(vec![])),
        ]),
        "unavailable",
    )
}

impl ServiceNode {
    pub fn install_archive_history(&mut self, raw: &[u8], pin: Digest) -> Checked<()> {
        if self.archive_history.is_some() || raw.len() > json::MAX_BYTES || hash(raw) != pin {
            return Err("duplicate, oversized or unpinned archive input");
        }
        let value = json::parse(raw).map_err(|_| "invalid bounded archive JSON")?;
        let root = fields(
            &value,
            &[
                "schema",
                "world",
                "anchor",
                "source",
                "dataset",
                "terms_digest",
                "odr",
                "approval_receipt",
                "valid_from",
                "revoked_at",
                "revocation_receipt",
                "previous_probe",
                "evaluated_at",
                "first",
                "last",
                "expected",
                "catalogue",
                "pages",
            ],
        )?;
        let world = WorldId::parse(string(&root["world"])?).map_err(|_| "invalid archive world")?;
        if &world != self.sessions.active_world() || matches!(world, WorldId::Live { .. }) {
            return Err("archive world mismatch");
        }
        let history = decode(root)?;
        let probe = replay_history(&history)?;
        let mut data = report(&probe);
        data.insert("catalogue".into(), catalogue_queries(&root["catalogue"])?);
        for k in [
            "anchor",
            "terms_digest",
            "odr",
            "approval_receipt",
            "valid_from",
            "revoked_at",
            "revocation_receipt",
            "previous_probe",
            "evaluated_at",
            "first",
            "last",
        ] {
            data.insert(k.into(), root[k].clone());
        }
        let disposition = if probe.denied_requests > 0 || probe.denied_admissions > 0 {
            "refused"
        } else if probe.unsupported > 0
            || !probe.gaps.is_empty()
            || probe.range_mismatches > 0
            || probe
                .intervals
                .iter()
                .any(|r| r.state == Availability::Incomplete)
        {
            "incomplete"
        } else if probe.first.is_none() {
            "unavailable"
        } else {
            "observed"
        };
        let mut replay = finish(world, Some(pin), data, disposition)?;
        replay.retention = Some(super::retention::Retained::from_probe(&history, &probe));
        self.archive_history = Some(replay);
        Ok(())
    }
}
