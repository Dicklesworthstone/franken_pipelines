//! PL-19. The lab orders the transport events. Native FA owns all book effects.
use super::{Result, V, obj};
use fpline_lab::{RUNTIME_FED_ORACLE_COUNT, run_virtual_time_events, verify_replay};

pub(super) fn schedule(seed: u64) -> Result<V> {
    // The dispatch is already reserved before either schedule starts. Exercise
    // both sides of the acknowledgement deadline, including the late writer.
    let release = if seed % 2 == 0 { 5 } else { 15 };
    let events = [
        ("readers", 20),
        ("release", release),
        ("deadline", 10),
        ("fallback", 12),
    ];
    let (actions, trace, oracles) = run_virtual_time_events(seed, &events);
    let (replay, again, second) = run_virtual_time_events(seed, &events);
    if actions != replay
        || actions.len() != events.len()
        || !trace.is_vt_monotone()
        || [&oracles, &second].iter().any(|checks| {
            checks.len() != RUNTIME_FED_ORACLE_COUNT || checks.iter().any(|c| !c.passed)
        })
        || verify_replay(&trace, &again).is_err()
    {
        return Err("non-reproducible FA recovery schedule".into());
    }
    let actions = actions
        .into_iter()
        .map(|(name, ns)| {
            obj([
                ("action", V::string(name)),
                ("ns", V::string(ns.to_string())),
            ])
        })
        .collect();
    Ok(obj([
        ("seed", V::string(seed.to_string())),
        ("actions", V::Array(actions)),
        ("trace", V::string(trace.trace_digest().to_hex())),
        (
            "oracles",
            V::Array(oracles.into_iter().map(|o| V::string(o.name)).collect()),
        ),
    ]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn publication_falls_on_both_sides_of_the_deadline() -> Result<()> {
        for (seed, expected) in [
            (42, ["release", "deadline", "fallback", "readers"]),
            (43, ["deadline", "fallback", "release", "readers"]),
        ] {
            let run = schedule(seed)?;
            assert_eq!(run, schedule(seed)?);
            let Some(V::Array(items)) = run.get("actions") else {
                return Err("missing schedule".into());
            };
            let order = items
                .iter()
                .map(|a| a.get("action").and_then(V::as_str))
                .collect::<Vec<_>>();
            assert_eq!(order, expected.map(Some));
        }
        Ok(())
    }
}
