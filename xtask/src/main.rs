use std::process::ExitCode;

// Subcommand modules: each bead owns its own module file under xtask/src/.
// Keep edits to this file to one-line module + COMMANDS registrations.
mod capture;
mod check_budgets;
mod check_ci;
mod check_claims;
mod check_closure;
mod check_cx;
mod check_deps;
mod check_facts;
mod check_flags;
mod check_layers;
mod check_lifts;
mod check_names;
mod check_quotes;
mod check_roster;
mod check_scaffold;
mod check_scope;
mod check_security;
mod check_sources;
mod check_stack_lock;
mod corpus_check;
mod gate_corpus_check;
mod hash;
mod int_as;
mod json;
mod oracle_pack;
mod profile_activation;
mod rust_scan;
mod spec_bundle;
mod toml_lite;

struct Command {
    name: &'static str,
    summary: &'static str,
    run: fn(&[String]) -> ExitCode,
}

const COMMANDS: &[Command] = &[
    // Register subcommands here, one line per subcommand.
    Command { name: "capture", summary: "Week-1 bootstrap capture, fence/drain/freeze, verify, and loopback fixture server (BD-232)", run: capture::run },
    Command { name: "check-scaffold", summary: "Verify workspace manifests, toolchain pin, stack lock, and BD-001 fixtures", run: check_scaffold::run },
    Command { name: "check-roster", summary: "Verify docs/delivery/roster.toml under OPEN-001 (b) / L2-02 (BD-001)", run: check_roster::run },
    Command { name: "check-contract", summary: "Validate ten-section CONTRACT.md files (§0.2, BD-002)", run: check_budgets::run_check_contract },
    Command { name: "check-budgets", summary: "Validate and reconcile registries/budgets.toml (§42.3/§42.4, BD-002)", run: check_budgets::run_check_budgets },
    Command { name: "check-layers", summary: "Verify GATE-SCOPE-01 L-1/L-5/L-7 layers, §42.3 boundary edges, and GATE-CORE-14 closure exclusion (BD-003)", run: check_layers::run },
    Command { name: "check-scope", summary: "Verify GATE-SCOPE-01 non-test Rust LOC thresholds (80%/100%/1.15x), §42.4 variances, and §45.7 closure inspection (BD-003)", run: check_scope::run },
    Command { name: "check-deps", summary: "Verify deny.toml, L-3/L-4 bans, BuildProfiles, and INT-AS-001 one-package-id (BD-004)", run: check_deps::run },
    Command { name: "check-facts", summary: "Verify every [FACT] in docs/delivery/ cites an eligible passing gtr_ record (§0.7 rule 2, BD-097)", run: check_facts::run },
    Command { name: "check-quotes", summary: "Verify registries/reg_citations.toml spans against pinned eCFR XML under ws-collapse-v1 (GATE-REG-01, BD-066)", run: check_quotes::run },
    Command { name: "check-sources", summary: "Verify registries/sources.toml §46 SourceCard and AccessTerms catalog (GATE-DATA-01, BD-049)", run: check_sources::run },
    Command { name: "check-closure", summary: "Verify BD-240 GATE-RB-05 mechanical product-closure firewall over .beads/issues.jsonl (BDF-056/066)", run: check_closure::run },
    Command { name: "profile-activation", summary: "Report BuildProfile activation from locked Cargo workspace metadata", run: profile_activation::run },
    Command { name: "check-stack-lock", summary: "Verify franken-stack.lock (FMT-LOCK-1), BuildProfiles schema, per-profile inventory, and OB-PIN staleness (BD-005)", run: check_stack_lock::run },
    Command { name: "check-cx", summary: "Enforce D-27 / L-2 Cx confinement across crates and runtime process graphs (BD-005)", run: check_cx::run },
    Command { name: "check-names", summary: "Verify GATE-NAME-01 subsystem/crate crosswalk, 21 synonyms, and D-32 rules (BD-006)", run: check_names::run },
    Command { name: "check-lifts", summary: "Verify registries/lifts.toml (schema 2) bidirectional headers and M0 zero-lift rule (BD-006)", run: check_lifts::run },
    Command { name: "check-flags", summary: "Verify D-02 ten hard-false flags, retired aliases, SimAct boundary, and GATE-CORE-02/M0/static receipt (BD-007)", run: check_flags::run },
    Command { name: "check-claims", summary: "Verify INV-CORE-13 / GATE-UNITS-01 zero bare f64/f32 at public K/E crate boundaries (BD-007)", run: check_claims::run },
    Command { name: "check-ci", summary: "Verify PO-NUM-3 L1-L4 CI matrix, ADRs, golden rulings, roster-first gate, and BDF-010 receipts (BD-008)", run: check_ci::run },
    Command { name: "check-security", summary: "Verify GATE-SEC-01 v0 scaffold: per-profile SBOM, secret/OT/text scan, threat model, and fuzz_targets.toml (BD-011)", run: check_security::run },
    Command { name: "spec-bundle", summary: "Build, offline-verify, and explain the release specification bundle (GATE-SPEC-02, BD-243, BD-421)", run: spec_bundle::run },
    Command { name: "int-as", summary: "Run per-BuildProfile isolated INT-AS-001 admission matrix and native/parser inventory (BD-238)", run: int_as::run },
    Command { name: "corpus-check", summary: "Validate GATE-WORD-01 wording corpus schema, digests, coverage, naming, and independence (BD-264)", run: corpus_check::run },
    Command { name: "gate-corpus-check", summary: "Validate FIX-GATE-GATE-01 seeded-case corpus schema, coverage, digests, and independence (BD-304)", run: gate_corpus_check::run },
    Command { name: "oracle-pack", summary: "Check the temporal oracle pack: sources, cycle times, clock tables and review (GATE-CORE-09, BD-265)", run: oracle_pack::run },
];

fn print_usage() {
    eprintln!("Usage: cargo run -p xtask -- <subcommand> [args...]");
    eprintln!();
    eprintln!("Subcommands:");
    if COMMANDS.is_empty() {
        eprintln!("  (none registered yet)");
    } else {
        for cmd in COMMANDS {
            eprintln!("  {:<20} {}", cmd.name, cmd.summary);
        }
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some((subcommand, rest)) = args.split_first() else {
        print_usage();
        return ExitCode::from(2);
    };

    match subcommand.as_str() {
        "-h" | "--help" | "help" => {
            print_usage();
            ExitCode::SUCCESS
        }
        name => {
            for cmd in COMMANDS {
                if cmd.name == name {
                    return (cmd.run)(rest);
                }
            }
            eprintln!("xtask: unknown subcommand `{name}`");
            print_usage();
            ExitCode::from(2)
        }
    }
}
