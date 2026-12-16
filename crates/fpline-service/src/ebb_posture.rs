//! OPEN-010's read-only decision support. This module has no transport or
//! grant constructor. A decision about the queue item is not a route grant.
use fpline_envelope::JsonValue as J;
use fpline_registry::{
    AccessTerms, EBB_BURST, EBB_INTERVAL_SECONDS, EBB_PIPELINE_GAS_DAY_CAP, Registry, Rows,
    SourceCard, open_queue::OpenRow,
};
use fpline_time::CivilDate;
use std::{fmt::Write, sync::OnceLock};

const SOURCES: &[(&str, &str)] = &[
    ("ebb.alliance", "Alliance US"),
    ("ebb.viking", "Viking"),
    ("ebb.gtn", "GTN"),
    ("ebb.nbpl", "NBPL"),
];
const SEPARATE: &[(&str, &str)] = &[
    ("OPEN-DATA-8", "NAESB registration"),
    ("OPEN-DATA-9", "NBPL browser test"),
    ("OPEN-DATA-10", "Archive purchase"),
];

fn object<const N: usize>(fields: [(&str, J); N]) -> J {
    J::Object(fields.into_iter().map(|(k, v)| (k.to_owned(), v)).collect())
}

fn strings(values: &[String]) -> J {
    J::Array(values.iter().map(J::string).collect())
}

fn gtn_budget(summary: &mut String) -> Option<J> {
    // §47.8 freezes the inclusive comparison period. Today's date cannot
    // change the estimate or turn it into evidence of continuous retention.
    let start = CivilDate::new(2015, 6, 1).ok()?;
    let end = CivilDate::new(2026, 11, 26).ok()?;
    let days = u64::try_from(end.unix_days() - start.unix_days() + 1).ok()?;
    let cap = u64::from(EBB_PIPELINE_GAS_DAY_CAP);
    let mut models = Vec::new();
    writeln!(
        summary,
        "GTN OAC planning interval {start} through {end} inclusive. Served history is unverified."
    )
    .ok()?;
    for (width, daily) in [(1, cap), (30, 40_u64.min(cap))] {
        let requests = days.div_ceil(width);
        let elapsed = requests.div_ceil(daily);
        let qualifier = if width > 1 {
            "Conditional on proving full ranges after approval"
        } else {
            "Single-day estimate"
        };
        writeln!(summary, "{qualifier} at {width} gas days per response, {requests} requests over {elapsed} days at {daily}/day.").ok()?;
        models.push(object([
            ("days_per_response", J::unsigned(width)),
            ("requests", J::unsigned(requests)),
            ("backfill_per_day", J::unsigned(daily)),
            ("minimum_days", J::unsigned(elapsed)),
            ("reserved_per_day", J::unsigned(cap - daily)),
            ("requires_range_proof", J::Bool(width > 1)),
        ]));
    }
    Some(object([
        ("start", J::string(start.to_string())),
        ("end_inclusive", J::string(end.to_string())),
        ("gas_days", J::unsigned(days)),
        ("scenarios", J::Array(models)),
    ]))
}

fn terms_reading(terms: &AccessTerms) -> J {
    object([
        ("id", J::string(&terms.id)),
        ("artifact_scope", J::string(&terms.artifact_scope)),
        ("valid", J::Bool(terms.valid)),
        ("rights_holder", J::string(&terms.rights_holder)),
        ("licence_class", J::string(terms.licence_class.as_str())),
        ("licence_sha256", J::string(&terms.licence_sha256)),
        ("attribution", J::string(&terms.attribution)),
        ("terms_url", J::string(&terms.terms_url)),
        ("terms_sha256", J::string(&terms.terms_sha256)),
        ("access_method", J::string(terms.access_method.as_str())),
        (
            "automated_access",
            J::string(terms.automated_access.as_str()),
        ),
        ("key_requirement", J::string(terms.key_requirement.as_str())),
        ("owner_ruling_refs", strings(&terms.owner_ruling_refs)),
        (
            "robots",
            object([
                ("agent", J::string(&terms.robots.agent)),
                ("fetched_at", J::string(terms.robots.fetched_at.as_str())),
                ("sha256", J::string(&terms.robots.sha256)),
                ("disallow", strings(&terms.robots.disallow)),
            ]),
        ),
    ])
}

fn archive_datasets(card: &SourceCard) -> impl Iterator<Item = &str> {
    // Service feeds and the independent current customer index are outside OPEN-010.
    card.feeds
        .iter()
        .map(String::as_str)
        .filter(|v| v.starts_with("ebb.") && *v != "ebb.ioc")
}

#[cfg(feature = "m0")]
pub(crate) fn has_archive_pair(pipeline: &str, dataset: &str) -> bool {
    let Some(Rows::SourceSchema { sources, .. }) = installed_catalog().map(|c| c.rows()) else {
        return false;
    };
    SOURCES.iter().any(|&(key, _)| key == pipeline)
        && sources.iter().any(|card| {
            card.source_key == pipeline && archive_datasets(card).any(|name| name == dataset)
        })
}

fn dossier(card: &SourceCard, terms: &AccessTerms, name: &str, summary: &mut String) -> Option<J> {
    let operator = card.source_key.strip_prefix("ebb.")?;
    if terms.artifact_scope != format!("ebb/{operator}")
        || !terms.owner_ruling_refs.iter().any(|v| v == "OPEN-010")
    {
        return None;
    }
    let host = card
        .url_template
        .strip_prefix("https://")?
        .split_once('/')?
        .0;
    if host.is_empty() || !card.url_template.contains("{dataset}") {
        return None;
    }
    let mut scopes = Vec::new();
    let validity = if terms.valid { "valid" } else { "unresolved" };
    writeln!(summary, "{name} ({host}) · {} {validity}. Access {}, automated access {}. Robots disallow {:?} for {}.",
        terms.id, card.access.as_str(), terms.automated_access.as_str(),
        terms.robots.disallow, terms.robots.agent).ok()?;
    for dataset in archive_datasets(card) {
        let mut actions = vec![
            ("retention_probe", None),
            ("backfill", None),
            ("forward_poll", None),
            ("purchase_catalogue_inspection", Some("OPEN-DATA-10")),
        ];
        if operator == "nbpl" {
            actions.push(("browser_test", Some("OPEN-DATA-9")));
        }
        writeln!(
            summary,
            "  {dataset} · {}",
            actions
                .iter()
                .map(|(a, _)| *a)
                .collect::<Vec<_>>()
                .join(", ")
        )
        .ok()?;
        for (action, additional) in actions {
            let gtn = operator == "gtn" && dataset == "ebb.oac" && action == "backfill";
            scopes.push(object([
                ("dataset", J::string(dataset)),
                ("action", J::string(action)),
                ("additional_decision", additional.map_or(J::Null, J::string)),
                ("default_requests", J::unsigned(0)),
                (
                    "gtn_oac_budget",
                    if gtn { gtn_budget(summary)? } else { J::Null },
                ),
            ]));
        }
    }
    if !card.feeds.iter().any(|feed| feed == "ebb.oac") {
        return None;
    }
    Some(object([
        ("pipeline", J::string(name)),
        ("source_key", J::string(&card.source_key)),
        ("publisher", J::string(&card.publisher)),
        ("host", J::string(host)),
        ("endpoint_template", J::string(&card.url_template)),
        ("access", J::string(card.access.as_str())),
        (
            "catalog_last_verified",
            J::string(card.last_verified.as_str()),
        ),
        ("terms", terms_reading(terms)),
        ("scopes", J::Array(scopes)),
    ]))
}

pub(crate) fn installed_catalog() -> Option<&'static Registry> {
    static CATALOG: OnceLock<Option<Registry>> = OnceLock::new();
    CATALOG
        .get_or_init(|| {
            Registry::load("sources", include_str!("../../../registries/sources.toml")).ok()
        })
        .as_ref()
}

pub(crate) fn decision_packet(row: &OpenRow) -> Option<(J, String)> {
    let catalog = installed_catalog()?;
    let Rows::SourceSchema {
        sources,
        access_terms,
    } = catalog.rows()
    else {
        return None;
    };
    let mut summary = format!(
        "OPEN-EBB-HARVEST · {}\nArchive only. Default off, including probes. No access granted by this packet.\n\
         Installed catalogue only. Endpoint checks not attempted. Decide each pipeline, endpoint, dataset and action separately.\n\
         After approval and terms clearance, all actions share a limit of one request per {EBB_INTERVAL_SECONDS}s per host \
         with a burst of {EBB_BURST}, and {EBB_PIPELINE_GAS_DAY_CAP} per pipeline per gas day.\n",
        row.needed_by_display
    );
    let mut dossiers = Vec::new();
    for &(key, name) in SOURCES {
        let card = sources.iter().find(|v| v.source_key == key)?;
        let terms = access_terms.iter().find(|v| v.id == card.access_terms)?;
        dossiers.push(dossier(card, terms, name, &mut summary)?);
    }
    let mut separate = Vec::new();
    for &(id, action) in SEPARATE {
        if !row.aliases.iter().any(|alias| alias == id) {
            return None;
        }
        writeln!(
            summary,
            "{id} · {action} requires a separate decision. Default off."
        )
        .ok()?;
        separate.push(object([
            ("decision", J::string(id)),
            ("action", J::string(action)),
            ("default", J::Bool(false)),
        ]));
    }
    writeln!(
        summary,
        "Potential archive checks · {}. M0–M2 remain independent.",
        row.blocks.join(", ")
    )
    .ok()?;
    summary.push_str("Each day of delay puts one more day of the 90-day transactional window at risk. \
        This is not an observed deletion date. The current ebb.ioc snapshot has separate access rules.");
    let packet = object([
        ("version", J::unsigned(1)),
        ("catalog_digest", J::string(catalog.digest().to_hex())),
        ("catalog_epoch", J::unsigned(catalog.epoch())),
        ("catalog_basis", J::string("installed")),
        ("endpoint_verification", J::string("unattempted")),
        ("grants_access", J::Bool(false)),
        ("default_requests", J::unsigned(0)),
        (
            "shared_limits",
            object([
                ("host_interval_seconds", J::unsigned(EBB_INTERVAL_SECONDS)),
                ("host_burst", J::unsigned(EBB_BURST)),
                (
                    "requests_per_pipeline_gas_day",
                    J::unsigned(EBB_PIPELINE_GAS_DAY_CAP.into()),
                ),
            ]),
        ),
        ("transactional_window_days", J::unsigned(90)),
        ("days_at_risk_per_day_waiting", J::unsigned(1)),
        ("potential_gates", strings(&row.blocks)),
        ("pipelines", J::Array(dossiers)),
        ("separate_decisions", J::Array(separate)),
        ("independent_source", J::string("ebb.ioc")),
    ]);
    Some((packet, summary))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(feature = "m0")]
    #[test]
    fn archive_replay_uses_the_decision_packet_feed_scope() {
        for (source, _) in SOURCES {
            assert!(has_archive_pair(source, "ebb.oac"));
            assert!(!has_archive_pair(source, "ebb.ioc"));
        }
        assert!(has_archive_pair("ebb.alliance", "ebb.nonotice"));
        assert!(has_archive_pair("ebb.viking", "ebb.nonotice"));
        assert!(!has_archive_pair("ebb.gtn", "ebb.nonotice"));
        assert!(!has_archive_pair("ebb.alliance", "sys.gas.1"));
        assert!(!has_archive_pair("ebb.ioc", "ebb.oac"));
    }

    #[test]
    fn packet_scopes_separate() {
        let registry =
            Registry::load("sources", include_str!("../../../registries/sources.toml")).unwrap();
        let Rows::SourceSchema {
            sources,
            access_terms,
        } = registry.rows()
        else {
            panic!("expected source catalogue");
        };
        let mut gtn = sources
            .iter()
            .find(|c| c.source_key == "ebb.gtn")
            .unwrap()
            .clone();
        let mut terms = access_terms
            .iter()
            .find(|t| t.id == gtn.access_terms)
            .unwrap()
            .clone();
        let mut summary = String::new();
        let packet = dossier(&gtn, &terms, "GTN", &mut summary).unwrap();
        let Some(J::Array(scopes)) = packet.get("scopes") else {
            panic!("missing scopes")
        };
        assert_eq!(scopes.len(), 4);
        for scope in scopes {
            assert_eq!(scope.get("dataset").and_then(J::as_str), Some("ebb.oac"));
            assert_eq!(scope.get("default_requests"), Some(&J::unsigned(0)));
            let purchase =
                scope.get("action").and_then(J::as_str) == Some("purchase_catalogue_inspection");
            assert_eq!(
                scope.get("additional_decision").and_then(J::as_str),
                purchase.then_some("OPEN-DATA-10")
            );
        }
        let viking = access_terms
            .iter()
            .find(|t| t.artifact_scope == "ebb/viking")
            .unwrap();
        assert!(dossier(&gtn, viking, "GTN", &mut summary).is_none());
        gtn.feeds = vec!["ebb.ioc".into()];
        assert!(dossier(&gtn, &terms, "GTN", &mut summary).is_none());
        gtn.feeds = vec!["ebb.oac".into()];
        terms.owner_ruling_refs.clear();
        assert!(dossier(&gtn, &terms, "GTN", &mut summary).is_none());
    }
}
