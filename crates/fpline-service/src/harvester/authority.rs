//! The queue records intent. Only the operator's current, exact loopback routes can grant it.
//! No live SourcePolicy resolver is installed on this process role. A SourceCard alone or
//! an asserted terms flag cannot authorize a live request (including a probe).
use super::*;
use fpline_harvest::{SourceCatalog, SourceRefusal as Code};

pub(crate) const WORLD: &str = "sho.deplocal.1";

#[derive(Clone, Copy, Debug)]
pub(crate) struct Grant {
    pub version: Digest,
    pub reviewed: i64,
}

#[derive(Debug)]
pub(crate) struct Denied {
    pub version: Digest,
    pub code: Code,
    pub reason: &'static str,
}

fn fresh(review: i64, now: i64) -> bool {
    (0..=TERMS_REVIEW_SECONDS).contains(&now.saturating_sub(review)) && review <= now
}

pub(crate) fn resolve(
    root: &Path,
    item: &HarvestWorkItem,
    world: &str,
    now: i64,
    loopback: bool,
) -> Result<Grant, Denied> {
    check_route(root, (&item.source_key, &item.feed, &item.endpoint), world, now, loopback, Some(item))
}

/// Legacy harvest.run is readable only for the local fixture lane, under the
/// exact policy bytes in force at collection. This never grants live replay.
pub(crate) fn permits_replay(
    root: &Path, world: &str, receipt: &BTreeMap<String, JsonValue>,
) -> bool {
    let field = |key: &str| receipt.get(key).and_then(JsonValue::as_str).filter(|v| !v.is_empty());
    let (Some(source), Some(feed), Some(endpoint), Some(pin)) =
        (field("source_key"), field("feed"), field("endpoint"), field("policy_version"))
    else { return false; };
    let Ok(now) = crate::daemon::wall_clock_seconds() else { return false; };
    receipt.get("loopback_fixture") == Some(&JsonValue::Bool(true))
        && receipt.get("http_status").and_then(crate::daemon::json_u64) == Some(200)
        && check_route(root, (source, feed, endpoint), world, now, true, None)
            .is_ok_and(|grant| grant.version.to_hex() == pin)
}

/// Replay needs independent evidence of which acquisition produced this
/// payload. The CAS manifest alone can describe a different acquisition
/// when identical bytes were fetched from several routes.
pub(crate) fn capture_matches(
    root: &Path, receipt: &BTreeMap<String, JsonValue>, payload: &[u8],
) -> bool {
    let field = |key: &str| receipt.get(key).and_then(JsonValue::as_str).filter(|v| !v.is_empty());
    let (Some(id), Some(source), Some(feed), Some(endpoint)) =
        (field("request_id"), field("source_key"), field("feed"), field("endpoint"))
    else { return false; };
    let Ok(Some(dir)) = crate::daemon::ensure_harvester_dir(root, Some("bindings"), false) else {
        return false;
    };
    let request = hash(format!("fpline.harvest.req.v1:{id}").as_bytes());
    let path = dir.join(format!("{}.json", request.to_hex()));
    let Ok(expected) = fpline_harvest::plan_codec::encode_capture_binding(
        id, source, feed, endpoint, Some(hash(payload)),
    ) else { return false; };
    crate::daemon::read_bounded_regular_file(&path, json::MAX_BYTES)
        .is_ok_and(|actual| actual == expected)
}

fn check_route(
    root: &Path, (source, feed, endpoint): (&str, &str, &str), world: &str,
    now: i64, loopback: bool, dispatch: Option<&HarvestWorkItem>,
) -> Result<Grant, Denied> {
    use Code::*;
    // Only the embedded bytes are immutable. Never cache an operator decision.
    static CATALOG: std::sync::OnceLock<Option<SourceCatalog>> = std::sync::OnceLock::new();
    let catalog = CATALOG
        .get_or_init(|| SourceCatalog::embedded().ok())
        .as_ref()
        .ok_or_else(|| Denied {
            version: hash(b"catalog-unavailable"),
            code: TermsUnresolved,
            reason: "source catalog unavailable",
        })?;
    let denied = |code, reason| Denied {
        version: catalog.pin().digest,
        code,
        reason,
    };
    let key = source.to_ascii_lowercase();
    if dispatch.is_some_and(|item| item.host_class == HostClass::Ebb) || key == "ebb" || key.starts_with("ebb.") {
        return Err(denied(
            TermsUnresolved,
            "OPEN-EBB-HARVEST prohibits EBB probes and collection",
        ));
    }
    if dispatch.is_some_and(|item| item.requires_api_key)
        || catalog
            .terms(&key)
            .is_some_and(|t| t.key_requirement.as_str() == "required")
    {
        return Err(denied(
            TermsUnresolved,
            "OPEN-DATA-KEY prohibits keyed probes and collection",
        ));
    }
    let (scheme, host, port, path) = parse_endpoint_parts(endpoint).map_err(|_| {
        denied(
            NoSourceCard,
            "malformed endpoint has no admitted source route",
        )
    })?;
    if !loopback || scheme != "http" || !matches!(host.as_str(), "127.0.0.1" | "localhost") {
        return Err(match catalog.terms(&key) {
            None => denied(NoSourceCard, "no registered source for this endpoint"),
            Some(t) if !t.valid => denied(TermsUnresolved, "catalog terms pending review"),
            Some(_) => denied(TermsUnresolved, "live source policy unavailable"),
        });
    }
    let policy = crate::daemon::ensure_harvester_dir(root, None, false)
        .ok()
        .flatten()
        .and_then(|dir| {
            crate::daemon::read_bounded_regular_file(
                &dir.join("loopback-authority.json"),
                json::MAX_BYTES,
            )
            .ok()
        })
        .ok_or_else(|| denied(TermsUnresolved, "no readable loopback authority"))?;
    let version = hash(&policy);
    let deny = |code, reason| Denied {
        version,
        code,
        reason,
    };
    let invalid = || deny(TermsUnresolved, "invalid loopback authority");
    let JsonValue::Object(doc) = json::parse(&policy).map_err(|_| invalid())? else {
        return Err(invalid());
    };
    if doc.len() != 3 {
        return Err(invalid());
    }
    if world != WORLD || doc.get("world").and_then(JsonValue::as_str) != Some(world) {
        return Err(deny(
            WorldMismatch,
            "authority requires the local shadow world",
        ));
    }
    let Some(JsonValue::Number(review)) = doc.get("reviewed_at_unix") else {
        return Err(invalid());
    };
    let reviewed = review.parse::<i64>().map_err(|_| invalid())?;
    let Some(JsonValue::Array(routes)) = doc.get("routes") else {
        return Err(invalid());
    };
    let endpoint = crate::daemon::format_http_endpoint(&scheme, &host, port, &path);
    let mut decision = None;
    for row in routes {
        let JsonValue::Object(fields) = row else {
            return Err(invalid());
        };
        let field = |k| row.get(k).and_then(JsonValue::as_str).ok_or_else(invalid);
        if fields.len() != 4 {
            return Err(invalid());
        }
        let route = (field("source_key")?, field("feed")?, field("endpoint")?);
        let value = field("decision")?;
        if route == (source, feed, endpoint.as_str()) && decision.replace(value).is_some() {
            return Err(invalid());
        }
    }
    match decision {
        None => {
            return Err(deny(
                GrantConditionsExceeded,
                "source, feed or endpoint outside current grant",
            ));
        }
        Some("cease") => return Err(deny(CeaseActive, "active source cease")),
        Some("restricted") => return Err(deny(RestrictedClass, "restricted source material")),
        Some("revoked") => return Err(deny(TermsUnresolved, "source authority revoked")),
        Some("robots") => return Err(deny(RobotsDisallowed, "current robots policy denies path")),
        Some("missing_key") => {
            return Err(deny(
                AccessControlPresent,
                "required credential absent on admitted route",
            ));
        }
        Some("allow") => {}
        _ => return Err(invalid()),
    }
    if dispatch.is_some_and(|item| item.host_class != HostClass::FederalBulk) {
        return Err(deny(
            GrantConditionsExceeded,
            "loopback grant requires federal_bulk budget",
        ));
    }
    if !fresh(reviewed, now) || dispatch.is_some_and(|item| !item.terms_resolved || !fresh(item.terms_reviewed_at_unix, now)) {
        return Err(deny(
            TermsUnresolved,
            "unresolved, future or expired terms review",
        ));
    }
    if dispatch.is_some_and(|item| item.robots_disallowed)
        || fpline_harvest::robots::RobotsRules::catalog_disallows(catalog, &key, &path, "fpline")
    {
        return Err(deny(RobotsDisallowed, "robots policy denies path"));
    }
    Ok(Grant { version, reviewed })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inclusive_ninety_days_without_future_or_overflow() {
        let now = 1_800_000_000;
        for (age, ok) in [
            (-1, false),
            (0, true),
            (TERMS_REVIEW_SECONDS - 1, true),
            (TERMS_REVIEW_SECONDS, true),
            (TERMS_REVIEW_SECONDS + 1, false),
        ] {
            assert_eq!(fresh(now - age, now), ok, "age {age}");
        }
        assert!(!fresh(i64::MIN, i64::MAX));
        assert!(!fresh(i64::MAX, i64::MIN));
    }
}
