//! `BD-102` (`GATE-VERBS-01`) M0 CLI surface coherence, schema/help parity,
//! MCP/TUI admin exclusion, canonical registry cross-check, and real-binary example suite.
//!
//! Runs against the real compiled `fpline` binary (`CARGO_BIN_EXE_fpline`) and
//! `fpline-verbs` (`SurfaceCatalog`) without bypassing the CLI parser or discovery layer.

use std::collections::{BTreeMap, BTreeSet};
use std::process::Command;

use fpline_verbs::wire::{Envelope, JsonValue, validate_ndjson};
use fpline_verbs::{
    Argument, ArgumentKind, CanonicalRefusals, CanonicalVerbs, CommandBinding, InputContract,
    OutputSchema, Registry, SurfaceCatalog,
};

fn run_fpline(args: &[&str], env_overrides: &[(&str, &str)], expected_exit: i32) -> Envelope {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_fpline"));
    // The catalog's examples name files from the repository root.
    cmd.current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."));
    cmd.args(args);
    cmd.env_remove("FPLINE_SOCKET");
    cmd.env_remove("FPLINE_CREDENTIAL_FILE");
    for (k, v) in env_overrides {
        cmd.env(k, v);
    }
    let out = cmd.output().expect("spawn fpline binary");
    assert_eq!(
        out.status.code(),
        Some(expected_exit),
        "unexpected exit for `fpline {}`: status={:?} stdout={} stderr={}",
        args.join(" "),
        out.status.code(),
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr),
    );
    assert_eq!(
        out.stdout.iter().filter(|&&b| b == b'\n').count(),
        1,
        "fpline must emit exactly 1 FMT-ENV-1 NDJSON line for `{}`",
        args.join(" ")
    );
    validate_ndjson(&out.stdout).unwrap_or_else(|e| {
        panic!(
            "invalid FMT-ENV-1 envelope for `{}`: {e}\nstdout={}",
            args.join(" "),
            String::from_utf8_lossy(&out.stdout)
        )
    })
}

fn load_full_robot_docs() -> Vec<JsonValue> {
    let env = run_fpline(&["robot-docs"], &[], 0);
    assert_eq!(env.verb(), "faceplate.robot_docs");
    let catalog = env.data().get("catalog").expect("missing catalog");
    let JsonValue::Array(verbs) = catalog.get("verbs").expect("missing catalog.verbs") else {
        panic!("catalog.verbs must be an array");
    };
    assert!(
        verbs.len() >= 44,
        "expected >= 44 installed M0 CLI verbs (including BD-308 replay verbs), found {}",
        verbs.len()
    );
    verbs.clone()
}

#[test]
fn gate_verbs_01_all_installed_verbs_schema_help_docs_and_refusals_coherent() {
    let verbs = load_full_robot_docs();
    let canon_refusals = CanonicalRefusals::embedded();
    let canon_verbs = CanonicalVerbs::embedded();
    let mut seen_ids = BTreeSet::new();
    let mut clusters = BTreeSet::new();
    let mut excluded_from_mcp = BTreeSet::new();
    let mut admin_verbs = BTreeSet::new();

    for v in &verbs {
        let id = v.get("id").and_then(JsonValue::as_str).expect("verb.id");
        assert!(seen_ids.insert(id.to_owned()), "duplicate verb id `{id}` in robot-docs");

        let class = v.get("class").and_then(JsonValue::as_str).expect("verb.class");
        let mcp_cluster = v.get("mcp_cluster").and_then(JsonValue::as_str);
        let tui_view = v.get("tui_view").and_then(JsonValue::as_str);

        // Admin verbs MUST be absent from every MCP cluster and TUI view (§44.3, D-31).
        if class == "admin" {
            admin_verbs.insert(id.to_owned());
            assert!(
                mcp_cluster.is_none(),
                "admin verb `{id}` must have null mcp_cluster, got {mcp_cluster:?}"
            );
            assert!(
                tui_view.is_none() || tui_view == Some("none"),
                "admin verb `{id}` must have null or \"none\" tui_view, got {tui_view:?}"
            );
        }
        if let Some(c) = mcp_cluster {
            clusters.insert(c.to_owned());
        } else {
            excluded_from_mcp.insert(id.to_owned());
        }

        // Privileged owner/harvester record verbs must stay out of MCP clusters.
        if matches!(
            id,
            "open.resolve" | "gate.register" | "gate.decision.register" | "survey.source.harvest" | "survey.raw.register" | "survey.slot.register"
        ) {
            assert!(
                mcp_cluster.is_none(),
                "privileged record verb `{id}` must stay excluded from MCP clusters"
            );
        }

        // Every verb must have >= 2 examples starting with "fpline".
        let JsonValue::Array(examples) = v.get("examples").expect("verb.examples") else {
            panic!("examples for `{id}` must be array");
        };
        assert!(
            examples.len() >= 2,
            "BD-102: verb `{id}` must have >= 2 examples, found {}",
            examples.len()
        );
        for ex in examples {
            let JsonValue::Array(argv) = ex.get("argv").expect("example.argv") else {
                panic!("example argv for `{id}` must be array");
            };
            assert_eq!(
                argv.first().and_then(JsonValue::as_str),
                Some("fpline"),
                "example argv for `{id}` must begin with `fpline`"
            );
        }

        // Every registered refusal code on the verb must exist in CanonicalRefusals and never be tombstoned.
        let JsonValue::Array(refs) = v.get("refusals").expect("verb.refusals") else {
            panic!("refusals for `{id}` must be array");
        };
        for r in refs {
            let code = match r.get("code") {
                Some(JsonValue::Number(s)) => s.parse::<u16>().expect("valid u16 refusal code"),
                other => panic!("verb `{id}` has non-numeric refusal code {other:?}"),
            };
            assert!(
                canon_refusals.tombstone(code).is_none(),
                "verb `{id}` references tombstoned refusal code {code}"
            );
            assert!(
                canon_refusals.by_code(code).is_some(),
                "verb `{id}` references unregistered refusal code {code}"
            );
        }

        // Canonical registries/verbs.toml cross-check (known explicit M0/M1 companion mappings).
        let canonical_cli = match id {
            "doctor.run" => "fpline doctor".to_owned(),
            "world.explain" | "explain.id" => "fpline explain".to_owned(),
            "filing.query" => "fpline filing get".to_owned(),
            "forecast.receipt.record" => "fpline forecast show".to_owned(),
            "ratebase.screen.register" => "fpline ratebase screen run".to_owned(),
            "obligation.register" => "fpline obligation list".to_owned(),
            "gym.agent.check" => "fpline gym agent register".to_owned(),
            "packet.check" => "fpline packet prepare".to_owned(),
            "repair.check" => "fpline repair prepare".to_owned(),
            "replay.bundle.check" => "fpline replay bundle prepare".to_owned(),
            "stamp.draft.check" => "fpline stamp draft prepare".to_owned(),
            "effect.check" => "fpline effect prepare".to_owned(),
            "prover.ppa.check" => "fpline prover ppa prepare".to_owned(),
            "tariff.bill.check" => "fpline tariff bill prepare".to_owned(),
            "batch.apportionment.check" => "fpline batch apportionment prepare".to_owned(),
            "batch.cycle.check" => "fpline batch cycle prepare".to_owned(),
            "tariff.true-up.check" => "fpline tariff true-up prepare".to_owned(),
            other => format!("fpline {}", other.replace('.', " ")),
        };
        assert!(
            canon_verbs.lookup(&canonical_cli).is_some(),
            "installed verb `{id}` (`{canonical_cli}`) missing from canonical registries/verbs.toml"
        );

        // Live real-binary `--schema`, `--help`, and `robot-docs --verb <id>` parity check!
        let tokens: Vec<&str> = id.split('.').collect();
        let mut schema_args = tokens.clone();
        schema_args.push("--schema");
        let schema_env = run_fpline(&schema_args, &[], 0);
        assert_eq!(schema_env.verb(), "faceplate.schema");
        assert_eq!(
            schema_env.data().get("schema"),
            v.get("output_schema"),
            "`--schema` output drifted from `robot-docs` output_schema for `{id}`"
        );

        let mut help_args = tokens.clone();
        help_args.push("--help");
        let help_env = run_fpline(&help_args, &[], 0);
        assert_eq!(help_env.verb(), "faceplate.help");
        let help_text = help_env
            .data()
            .get("help")
            .and_then(JsonValue::as_str)
            .expect("help text");
        assert!(!help_text.trim().is_empty(), "blank --help for `{id}`");

        let single_doc = run_fpline(&["robot-docs", "--verb", id], &[], 0);
        let JsonValue::Array(single_verbs) = single_doc
            .data()
            .get("catalog")
            .and_then(|c| c.get("verbs"))
            .expect("single robot-docs verbs")
        else {
            panic!("single robot-docs verbs must be array");
        };
        assert_eq!(single_verbs.len(), 1);
        assert_eq!(&single_verbs[0], v);
    }

    assert!(admin_verbs.contains("repair.run"), "expected admin verb repair.run");
    assert!(
        admin_verbs.contains("replay.restore.run"),
        "expected admin verb replay.restore.run (BD-308)"
    );

    // Verify every cluster view via `fpline robot-docs --cluster <name>` excludes every admin / excluded verb!
    for cluster in &clusters {
        let env = run_fpline(&["robot-docs", "--cluster", cluster], &[], 0);
        let JsonValue::Array(cverbs) = env
            .data()
            .get("catalog")
            .and_then(|c| c.get("verbs"))
            .expect("cluster verbs")
        else {
            panic!("cluster verbs must be array");
        };
        assert!(!cverbs.is_empty(), "cluster `{cluster}` must be non-empty");
        for cv in cverbs {
            let cid = cv.get("id").and_then(JsonValue::as_str).unwrap();
            assert!(
                !excluded_from_mcp.contains(cid),
                "excluded/admin verb `{cid}` leaked into MCP cluster `{cluster}`"
            );
            assert!(
                seen_ids.contains(cid),
                "surface-only verb `{cid}` appeared in cluster `{cluster}`"
            );
        }
    }
}

#[test]
fn gate_verbs_01_all_80_examples_execute_through_real_fpline_binary_without_parse_errors() {
    let verbs = load_full_robot_docs();
    let missing_sock = "/tmp/fpline_bd_102_intentionally_absent_daemon.sock";
    let mut offline_ran = 0usize;
    let mut daemon_routed = 0usize;

    for v in &verbs {
        let id = v.get("id").and_then(JsonValue::as_str).unwrap();
        let JsonValue::Array(examples) = v.get("examples").unwrap() else {
            panic!("examples must be array");
        };
        for ex in examples {
            let JsonValue::Array(argv_vals) = ex.get("argv").unwrap() else {
                panic!("argv must be array");
            };
            let args: Vec<&str> = argv_vals
                .iter()
                .skip(1) // skip leading "fpline"
                .map(|x| x.as_str().expect("argv string"))
                .collect();

            if id == "stack.show" {
                let env = run_fpline(&args, &[], 0);
                assert_eq!(env.verb(), "stack.show");
                offline_ran += 1;
            } else {
                // Must parse cleanly via real `fpline` CLI (never exit 2!) and hit §39.11 F1 exit 4
                // with a valid FMT-ENV-1 envelope and canonical non-tombstoned refusal when daemon is absent.
                let env = run_fpline(&args, &[("FPLINE_SOCKET", missing_sock)], 4);
                assert!(
                    env.verb() != "faceplate.diagnostic",
                    "example for `{id}` (`fpline {}`) hit parser diagnostic instead of daemon transport!",
                    args.join(" ")
                );
                if let Some(refusal) = env.refusal() {
                    let canon = CanonicalRefusals::embedded();
                    assert!(
                        canon.tombstone(refusal.code()).is_none()
                            && canon.by_code(refusal.code()).is_some(),
                        "F1 stopped-daemon refusal {} for `{id}` must be live canonical",
                        refusal.code()
                    );
                }
                daemon_routed += 1;
            }
        }
    }

    assert_eq!(offline_ran, 2, "both stack.show offline examples must pass");
    assert!(
        daemon_routed >= 86,
        "expected >= 86 daemon examples routed cleanly through real fpline binary, got {daemon_routed}"
    );
}

#[test]
fn gate_verbs_01_generated_mcp_tools_and_tui_palette_exclude_admin_and_surface_only_verbs() {
    let verbs_toml = include_str!("../catalog/verbs.toml");
    let verbs_reg =
        Registry::load("offline-verbs.toml", verbs_toml).expect("load catalog/verbs.toml");
    let refusals_toml = CanonicalRefusals::embedded().to_runtime_refusal_toml();
    let refusals_reg =
        Registry::load("registries/refusals.toml", &refusals_toml).expect("load refusals");

    let fpline_verbs::Rows::Verbs(rows) = verbs_reg.rows() else {
        panic!("expected Verbs rows");
    };
    let covered_twins = fpline_verbs::check_twin::verify_catalog_twin_coverage(rows)
        .expect("BD-116 CI rule: every prepare verb in catalog/verbs.toml must have its check twin and obey <=7 MCP cap");
    let prepares: BTreeSet<_> = rows.iter()
        .filter(|row| row.class == fpline_verbs::VerbClass::Prepare)
        .map(|row| row.id.as_str()).collect();
    assert_eq!(prepares, BTreeSet::from([
        "batch.apportionment.prepare", "batch.cycle.prepare",
        "effect.prepare", "effect.reconcile", "effect.withdraw", "gym.agent.register", "packet.prepare", "prover.ppa.prepare", "repair.prepare",
        "replay.bundle.prepare", "stamp.draft.prepare",
        "tariff.bill.prepare", "tariff.true-up.prepare",
    ]));
    assert_eq!(covered_twins, prepares.len(), "every installed prepare must have a verified check twin");
    let mut expected_mcp = BTreeSet::new();
    let mut expected_tui = BTreeSet::new();
    let mut all_ids = BTreeSet::new();
    let mut bindings = Vec::new();
    let mut handlers = BTreeMap::new();
    let mut outputs = Vec::new();

    for row in rows {
        all_ids.insert(row.id.clone());
        if row.class == fpline_verbs::VerbClass::Admin {
            assert_eq!(row.mcp_cluster, "none", "admin verb `{}` cannot have mcp_cluster", row.id);
            assert_eq!(row.tui_view, "none", "admin verb `{}` cannot have tui_view", row.id);
        }
        if row.mcp_cluster != "none" {
            expected_mcp.insert(row.id.clone());
        }
        if row.tui_view != "none" {
            expected_tui.insert(row.id.clone());
        }
        let handler_id = row.id.replace(['.', '-'], "_");
        bindings.push(CommandBinding {
            verb_id: row.id.clone(),
            handler_id: handler_id.clone(),
            description: format!("Bound M0 handler for {}.", row.id),
            input: InputContract {
                id: row.input_schema.clone(),
                arguments: vec![Argument {
                    name: "sample".into(),
                    kind: ArgumentKind::String,
                    description: "Bound argument.".into(),
                    unit: None,
                    basis: None,
                    required: false,
                    position: None,
                }],
            },
            workflow_ref: false,
            prepare_stage: (row.class == fpline_verbs::VerbClass::Prepare)
                .then(|| "initial".into()),
        });
        handlers.insert(handler_id, ());
        outputs.push(OutputSchema {
            id: row.output_schema.clone(),
            document: JsonValue::Object(BTreeMap::from([
                (
                    "$schema".into(),
                    JsonValue::string("https://json-schema.org/draft/2020-12/schema"),
                ),
                ("$id".into(), JsonValue::string(&row.output_schema)),
                ("type".into(), JsonValue::string("object")),
                ("required".into(), JsonValue::Array(vec![JsonValue::string("sample")])),
                ("properties".into(), fpline_verbs::wire::json::parse(
                    br#"{"sample":{"type":"string"}}"#).unwrap()),
            ])),
        });
    }

    let catalog = SurfaceCatalog::new(&verbs_reg, &refusals_reg, bindings, handlers, outputs)
        .expect("build SurfaceCatalog from fpline-cli catalog/verbs.toml");

    // 1. Generated MCP tools: 1:1 with non-admin MCP-clustered verbs; zero admin / zero surface-only verbs.
    let mcp_bytes = catalog.mcp_tools().expect("generate mcp_tools");
    let JsonValue::Object(clusters) = fpline_verbs::wire::json::parse(&mcp_bytes).unwrap() else {
        panic!("mcp_tools must be object keyed by cluster");
    };
    let mut actual_mcp = BTreeSet::new();
    for (cluster_name, tools_val) in &clusters {
        let JsonValue::Array(tools) = tools_val else {
            panic!("cluster `{cluster_name}` must map to array of tools");
        };
        for tool in tools {
            let vid = tool
                .get("_meta")
                .and_then(|m| m.get("verb_id"))
                .and_then(JsonValue::as_str)
                .expect("tool._meta.verb_id");
            assert!(
                all_ids.contains(vid),
                "surface-only verb `{vid}` in MCP cluster `{cluster_name}`"
            );
            assert_ne!(vid, "repair.run", "admin verb repair.run leaked into MCP tools");
            assert_ne!(
                vid, "replay.restore.run",
                "admin verb replay.restore.run leaked into MCP tools (BD-308 AC #5)"
            );
            assert!(
                !matches!(
                    vid,
                    "open.resolve" | "gate.register" | "gate.decision.register" | "survey.source.harvest" | "survey.raw.register" | "survey.slot.register"
                ),
                "privileged record verb `{vid}` leaked into MCP tools"
            );
            assert_eq!(
                tool.get("inputSchema"),
                Some(&catalog.input_schema(vid).unwrap()),
                "MCP tool inputSchema drifted from catalog.input_schema for `{vid}`"
            );
            assert_eq!(
                tool.get("outputSchema"),
                Some(catalog.output_schema(vid).unwrap()),
                "MCP tool outputSchema drifted from catalog.output_schema for `{vid}`"
            );
            assert!(actual_mcp.insert(vid.to_owned()), "duplicate MCP tool `{vid}`");
        }
    }
    assert_eq!(
        actual_mcp, expected_mcp,
        "generated MCP tool set must match mcp_cluster declarations exactly"
    );

    // 2. Generated TUI palette: 1:1 with tui_view verbs; zero admin / zero surface-only verbs.
    let tui_bytes = catalog.tui_palette().expect("generate tui_palette");
    let JsonValue::Array(palette) = fpline_verbs::wire::json::parse(&tui_bytes).unwrap() else {
        panic!("tui_palette must be array");
    };
    let mut actual_tui = BTreeSet::new();
    for entry in &palette {
        let vid = entry
            .get("verb_id")
            .and_then(JsonValue::as_str)
            .expect("palette.verb_id");
        assert!(all_ids.contains(vid), "surface-only verb `{vid}` in TUI palette");
        assert_ne!(vid, "repair.run", "admin verb repair.run leaked into TUI palette");
        assert_ne!(
            vid, "replay.restore.run",
            "admin verb replay.restore.run leaked into TUI palette"
        );
        assert_eq!(
            entry.get("input_schema"),
            Some(&catalog.input_schema(vid).unwrap()),
            "TUI palette input_schema drifted for `{vid}`"
        );
        assert!(actual_tui.insert(vid.to_owned()), "duplicate TUI palette entry `{vid}`");
    }
    assert_eq!(
        actual_tui, expected_tui,
        "generated TUI palette must match tui_view declarations exactly"
    );
}
