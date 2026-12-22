//! Cross-layer surface drift guard (`BD-044` / `BD-045` / `BD-952`, `INV-SUB-28`, `INV-SUB-29`).
//!
//! Ensures `fpline-cli/src/client.rs`, `fpline-service/src/daemon.rs`, and
//! `fpline-cli/catalog/verbs.toml` stay strictly synchronized with zero unbacked client routes,
//! zero unrouted catalog verbs, zero missing pre-connect `--key` checks, and no uncatalogued
//! growth beyond the frozen M0 helper route allowlist.

use std::collections::BTreeSet;

use fpline_verbs::{Registry, Rows, VerbClass};

const DAEMON_RS: &str = include_str!("../../fpline-service/src/daemon.rs");
const GATEWAY_RS: &str = include_str!("../../fpline-service/src/gym_gateway.rs");
const CLIENT_RS: &str = include_str!("../../fpline-cli/src/client.rs");
const CATALOG_TOML: &str = include_str!("../catalog/verbs.toml");

fn extract_quoted_verbs(slice: &str, require_rest_tuple: bool) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let bytes = slice.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'"' {
            let start = i + 1;
            let mut end = start;
            while end < bytes.len() && bytes[end] != b'"' && bytes[end] != b'\n' {
                end += 1;
            }
            if end < bytes.len() && bytes[end] == b'"' {
                let candidate = &slice[start..end];
                let looks_like_verb = candidate.contains('.')
                    && !candidate.starts_with('.')
                    && !candidate.ends_with('.')
                    && candidate
                        .bytes()
                        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'.');
                if looks_like_verb {
                    if !require_rest_tuple || slice[end + 1..].trim_start().starts_with(", rest)") {
                        out.insert(candidate.to_owned());
                    }
                }
                i = end + 1;
                continue;
            }
        }
        i += 1;
    }
    out
}

fn normalize_daemon_id(catalog_id: &str) -> &str {
    match catalog_id {
        "world.explain" => "explain.id",
        "tariff.ceiling.run" => "tariff.ceiling",
        "tariff.cos.run" => "tariff.cos",
        "tariff.true-up.prepare" => "tariff.true_up.prepare",
        "tariff.true-up.check" => "tariff.true_up.check",
        "ratebase.screen.run" => "ratebase.screen",
        "ratebase.known-answer.run" => "ratebase.known_answer",
        "prover.lauf-posterior.run" => "prover.lauf_posterior.run",
        "books.trial-balance.show" => "books.trial_balance.show",
        "books.trial-balance.explain" => "books.trial_balance.explain",
        "books.metric-bridge.run" => "books.metric_bridge.run",
        other => other,
    }
}

#[test]
fn client_daemon_and_catalog_surfaces_do_not_drift() {
    let dispatch_body = DAEMON_RS
        .split("pub fn dispatch(")
        .nth(1)
        .and_then(|s| s.split("fn inspect_context_segment(").next())
        .expect("locate ServiceDaemon::dispatch");
    let mut daemon_verbs = extract_quoted_verbs(dispatch_body, false);
    // The dedicated gateway never calls the ledger-backed daemon. Count
    // its concrete request arms, with no wildcard or helper exemptions.
    let gateway = GATEWAY_RS.split("fn validate(").nth(1)
        .and_then(|s| s.split("fn relay(").next()).expect("locate gateway request validation");
    let gateway_verbs = extract_quoted_verbs(gateway, false);
    assert_eq!(gateway_verbs, BTreeSet::from([
        "gym.agent.check".to_owned(), "gym.agent.register".to_owned(),
        "gym.budget.check".to_owned(), "gym.receipt.show".to_owned(),
        "effect.list".to_owned(), "effect.status".to_owned(), "effect.check".to_owned(),
        "effect.prepare".to_owned(), "effect.reconcile".to_owned(), "effect.withdraw".to_owned(),
    ]));
    assert_eq!(gateway_verbs.intersection(&daemon_verbs).cloned().collect::<BTreeSet<_>>(),
        BTreeSet::from(["effect.list".to_owned(), "effect.status".to_owned(),
            "effect.check".to_owned(), "effect.withdraw".to_owned()]));
    daemon_verbs.extend(gateway_verbs);

    let parse_body = CLIENT_RS
        .split("pub fn parse_daemon_command(")
        .nth(1)
        .and_then(|s| s.split("_ => return Ok(None),").next())
        .expect("locate parse_daemon_command");
    let client_verbs = extract_quoted_verbs(parse_body, true);

    let req_key_body = CLIENT_RS
        .split("pub fn requires_idempotency_key(")
        .nth(1)
        .and_then(|s| s.split("/// Dispatch `inv`").next())
        .expect("locate requires_idempotency_key");
    let cli_required_keys = extract_quoted_verbs(req_key_body, false);

    // 1. Every client route must have a matching dispatch arm in fplined.
    let unbacked_client: Vec<_> = client_verbs.difference(&daemon_verbs).cloned().collect();
    assert!(
        unbacked_client.is_empty(),
        "client.rs routes verbs absent from daemon.rs::dispatch: {unbacked_client:?}"
    );

    // 2. Every catalog verb (except offline `stack.show`) must be routed by both client and daemon,
    //    and every Prepare/Record/Admin verb (plus uncatalogued keyed helper `position.event.register`)
    //    must be guarded pre-connect in client.rs.
    let reg = Registry::load("offline-verbs.toml", CATALOG_TOML).expect("load catalog/verbs.toml");
    let Rows::Verbs(rows) = reg.rows() else {
        panic!("expected Verbs rows");
    };
    let mut catalog_daemon_ids = BTreeSet::new();
    let mut catalog_required_keys = BTreeSet::new();
    for row in rows {
        if row.id == "stack.show" {
            continue;
        }
        let wire_id = normalize_daemon_id(&row.id);
        assert!(
            client_verbs.contains(wire_id),
            "catalog verb `{}` (wire `{wire_id}`) missing from client.rs::parse_daemon_command",
            row.id
        );
        assert!(
            daemon_verbs.contains(wire_id),
            "catalog verb `{}` (wire `{wire_id}`) missing from daemon.rs::dispatch",
            row.id
        );
        catalog_daemon_ids.insert(wire_id.to_owned());
        if matches!(row.class, VerbClass::Prepare | VerbClass::Record | VerbClass::Admin) {
            catalog_required_keys.insert(wire_id.to_owned());
        }
    }
    catalog_required_keys.insert("position.event.register".into());
    assert_eq!(
        cli_required_keys, catalog_required_keys,
        "client.rs::requires_idempotency_key drifted from catalog/verbs.toml required-key verbs"
    );

    // 3. No new non-canonical surface-only verb may be added outside the frozen M0 helper list.
    let frozen_m0_helpers: BTreeSet<String> = [
        "crosswalk.normalize",
        "filing.ingest",
        "forecast.real_lane.evaluate",
        "position.event.list",
        "position.event.register",
        "ratebase.kahn",
        "ratebase.pct",
        "snapshot.export_public",
        "tariff.search",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect();
    let uncatalogued: BTreeSet<String> = client_verbs.difference(&catalog_daemon_ids).cloned().collect();
    assert_eq!(
        uncatalogued, frozen_m0_helpers,
        "uncatalogued client.rs routes drifted from frozen M0 helper allowlist; register new canonical verbs in catalog/verbs.toml"
    );
}
