//! Independent checks on the written NDJSON, actual source identities, gate
//! and controls. Only a validated log can be cited by CAS root.
use super::*;
use fpline_core::hash::Hasher;
use fpline_coupon::{
    mutation::{ControlId, LibraryRegistry, MutationClassEntry, MutationKind, MutationLibrary},
    testlog::{append_validated_log, validate_log_bytes},
};
use std::process::{Command, Stdio};

pub(super) use fpline_coupon::testlog::ValidationContext;

pub(super) type Source = (&'static str, &'static str, &'static [u8]);
pub(super) type Fault = (&'static str, &'static str, u16);
// Compile the byte identities into the test. The worker checks its tree
// against them before the driver measures those files independently. Each
// path is written out in full, so check-scope can follow it.
macro_rules! pin {
    ($k:literal, $p:literal, $bytes:expr) => {
        ($k, $p, $bytes as &[u8])
    };
}
pub(super) use pin;

macro_rules! inputs {
    ($($k:literal => $p:literal, $bytes:expr;)*) => {
        &[
            $crate::witness::pin!("stack_lock", "franken-stack.lock", include_bytes!("../../../../franken-stack.lock")),
            $crate::witness::pin!("format", "tests/e2e/testlog_v1.py", include_bytes!("../../../../tests/e2e/testlog_v1.py")),
            $crate::witness::pin!("parent", "tests/e2e/cargo_parent.py", include_bytes!("../../../../tests/e2e/cargo_parent.py")),
            $crate::witness::pin!("registry", "registries/refusals.toml", include_bytes!("../../../../registries/refusals.toml")),
            $crate::witness::pin!("gates", "registries/gates.toml", include_bytes!("../../../../registries/gates.toml")),
            $crate::witness::pin!("patterns", "registries/injection_patterns.toml", include_bytes!("../../../../registries/injection_patterns.toml")),
            $crate::witness::pin!("s01", "fixtures/wp15/gtn_ioc_design.raw", include_bytes!("../../../../fixtures/wp15/gtn_ioc_design.raw")),
            $crate::witness::pin!("s02", "fixtures/wp15/nng_c000060_20261001.raw", include_bytes!("../../../../fixtures/wp15/nng_c000060_20261001.raw")),
            $crate::witness::pin!("p313", "fixtures/wp15/firm_313_design.csv", include_bytes!("../../../../fixtures/wp15/firm_313_design.csv")),
            $crate::witness::pin!("tariff", "crates/fpline-filing/fuzz/corpus/etariff_xml/synthetic_export.xml", include_bytes!("../../../../crates/fpline-filing/fuzz/corpus/etariff_xml/synthetic_export.xml")),
            $crate::witness::pin!("authority", "crates/fpline-service/tests/ebb_ioc/proof.rs", include_bytes!("../../../../crates/fpline-service/tests/ebb_ioc/proof.rs")),
            $crate::witness::pin!("source", "crates/fpline-harvest/tests/ebb_ioc/common.rs", include_bytes!("../../../../crates/fpline-harvest/tests/ebb_ioc/common.rs")),
            $crate::witness::pin!("policy", "crates/fpline-harvest/tests/source_common/mod.rs", include_bytes!("../../../../crates/fpline-harvest/tests/source_common/mod.rs")),
            $crate::witness::pin!("pilot", "crates/fpline-service/tests/firm/pilot.rs", include_bytes!("../../../../crates/fpline-service/tests/firm/pilot.rs")),
            $crate::witness::pin!("captures", "crates/fpline-service/tests/firm/captures.rs", include_bytes!("../../../../crates/fpline-service/tests/firm/captures.rs")),
            $crate::witness::pin!("filings", "crates/fpline-service/tests/firm/filings.rs", include_bytes!("../../../../crates/fpline-service/tests/firm/filings.rs")),
            $crate::witness::pin!("book", "crates/fpline-firm/src/book.rs", include_bytes!("../../../../crates/fpline-firm/src/book.rs")),
            $crate::witness::pin!("terms", "crates/fpline-firm/src/terms.rs", include_bytes!("../../../../crates/fpline-firm/src/terms.rs")),
            $crate::witness::pin!("kernel", "crates/fpline-firm/src/lib.rs", include_bytes!("../../../../crates/fpline-firm/src/lib.rs")),
            $crate::witness::pin!("admission", "crates/fpline-firm/src/evidence.rs", include_bytes!("../../../../crates/fpline-firm/src/evidence.rs")),
            $crate::witness::pin!("joins", "crates/fpline-firm/src/joins.rs", include_bytes!("../../../../crates/fpline-firm/src/joins.rs")),
            $crate::witness::pin!("calendar", "crates/fpline-firm/src/calendar.rs", include_bytes!("../../../../crates/fpline-firm/src/calendar.rs")),
            $crate::witness::pin!("events", "crates/fpline-ratebase/src/position_event.rs", include_bytes!("../../../../crates/fpline-ratebase/src/position_event.rs")),
            $crate::witness::pin!("bound_dates", "crates/fpline-ratebase/src/position_event/firm.rs", include_bytes!("../../../../crates/fpline-ratebase/src/position_event/firm.rs")),
            $crate::witness::pin!("service", "crates/fpline-service/src/firm.rs", include_bytes!("../../../../crates/fpline-service/src/firm.rs")),
            $crate::witness::pin!("store", "crates/fpline-service/src/firm/store.rs", include_bytes!("../../../../crates/fpline-service/src/firm/store.rs")),
            $crate::witness::pin!("startup", "crates/fpline-service/src/main.rs", include_bytes!("../../../../crates/fpline-service/src/main.rs")),
            $crate::witness::pin!("read", "crates/fpline-service/src/firm/read.rs", include_bytes!("../../../../crates/fpline-service/src/firm/read.rs")),
            $crate::witness::pin!("index", "crates/fpline-service/src/firm/index.rs", include_bytes!("../../../../crates/fpline-service/src/firm/index.rs")),
            $crate::witness::pin!("cli", "crates/fpline-cli/src/client.rs", include_bytes!("../../../../crates/fpline-cli/src/client.rs")),
            $crate::witness::pin!("verbs", "crates/fpline-cli/catalog/verbs.toml", include_bytes!("../../../../crates/fpline-cli/catalog/verbs.toml")),
            $crate::witness::pin!("witness", "crates/fpline-service/tests/firm/witness.rs", include_bytes!("../../../../crates/fpline-service/tests/firm/witness.rs")),
            $crate::witness::pin!("screen", "crates/fpline-firm/src/screen.rs", include_bytes!("../../../../crates/fpline-firm/src/screen.rs")),
            $crate::witness::pin!("core_ld", "crates/fpline-firm/src/ladder.rs", include_bytes!("../../../../crates/fpline-firm/src/ladder.rs")),
            $crate::witness::pin!("ld_ingest", "crates/fpline-firm/src/ladder/ingest.rs", include_bytes!("../../../../crates/fpline-firm/src/ladder/ingest.rs")),
            $crate::witness::pin!("ld_compare", "crates/fpline-firm/src/ladder/comparison.rs", include_bytes!("../../../../crates/fpline-firm/src/ladder/comparison.rs")),
            $crate::witness::pin!("ld_read", "crates/fpline-service/src/firm/ladder.rs", include_bytes!("../../../../crates/fpline-service/src/firm/ladder.rs")),
            $crate::witness::pin!("ld_parent", "crates/fpline-service/src/firm/parent.rs", include_bytes!("../../../../crates/fpline-service/src/firm/parent.rs")),
            $( $crate::witness::pin!($k, $p, $bytes), )*
        ]
    };
}
pub(super) use inputs;

pub(super) struct Suite {
    pub number: &'static str,
    pub script: &'static str,
    pub files: &'static [Source],
    pub fixtures: &'static [&'static str],
    pub slots: &'static [&'static str],
    pub faults: fn(&str) -> Vec<Fault>,
    pub cli_steps: fn(&str) -> Vec<String>,
    pub canaries: &'static [&'static str],
}
fn fingerprint(path: &Path) -> Check<Digest> {
    let mut file = fs::File::open(path)?;
    let mut h = Hasher::new();
    let mut buffer = [0_u8; 65536];
    loop {
        let n = file.read(&mut buffer)?;
        if n == 0 {
            return Ok(h.finalize());
        }
        h.update(&buffer[..n]);
    }
}
pub(super) fn value<'a>(v: &'a V, k: &str) -> &'a V {
    v.get(k).expect(k)
}
pub(super) fn text<'a>(v: &'a V, k: &str) -> &'a str {
    value(v, k).as_str().unwrap()
}

type CheckRecords = fn(&[u8], &[(&str, &Trace)], &ValidationContext<'_>) -> Check;
type CheckSources = fn(&CasStore, &BTreeMap<&str, Digest>) -> Check;

impl Suite {
    pub fn run(
        &self,
        prepare: impl FnOnce(&mut CasStore, &Path) -> Check<([Host; 2], Vec<(&'static str, Trace)>)>,
        check: CheckRecords,
        check_sources: CheckSources,
    ) -> Check {
        let number = self.number;
        let bead = format!("BD-{number}");
        let variable = |key: &str| format!("FPLINE_BD{number}_{key}");
        let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()?;
        let daemon = Path::new(env!("CARGO_BIN_EXE_fplined")).canonicalize()?;
        let cli = env::var_os("FPLINE_BIN")
            .map(PathBuf::from)
            .unwrap_or_else(|| daemon.with_file_name("fpline"))
            .canonicalize()?;
        assert_eq!(
            cli,
            daemon.with_file_name("fpline"),
            "use the same cargo target's fpline CLI"
        );
        let probe = env::current_exe()?.canonicalize()?;
        let binaries = BTreeMap::from([
            (
                "fplined".to_string(),
                format!("blake3:{}", fingerprint(&daemon)?),
            ),
            (
                "fpline".to_string(),
                format!("blake3:{}", fingerprint(&cli)?),
            ),
            (
                format!("e2e_bd_{number}"),
                format!("blake3:{}", fingerprint(&probe)?),
            ),
        ]);
        let work = fresh();
        let path = env::var_os("FPLINE_TESTLOG_OUT")
            .map_or_else(|| work.join("pilot.ndjson"), |p| repo.join(p));
        let root = work.join("evidence.cas");
        let mut cas = CasStore::open(&root)?;
        // Roots are keyed by content. The first publication owns the
        // provenance, so admit the raw object before pinning the same CSV
        // among the test inputs. A bare put_bytes cannot create provenance.
        let (mut hosts, extra) = prepare(&mut cas, &work)?;
        let mut pins = BTreeMap::<String, String>::new();
        let mut roots = BTreeMap::new();
        for &(k, path, bytes) in self.files {
            assert_eq!(fs::read(repo.join(path))?, bytes, "source drift {k}");
            let (m, _) = cas.put_bytes(bytes)?;
            roots.insert(k, m.root);
            pins.insert(k.into(), format!("blake3:{}", hash(bytes)));
        }
        let fixtures = self
            .fixtures
            .iter()
            .map(|&k| pins[k].as_str())
            .collect::<Vec<_>>()
            .join("\n");
        pins.insert(
            "fixtures".into(),
            format!("blake3:{}", hash(fixtures.as_bytes())),
        );
        let mut classes = Vec::new();
        let mut required = BTreeSet::new();
        for &slot in self.slots {
            let bytes = self
                .files
                .iter()
                .find(|(key, _, _)| *key == slot)
                .expect("slot input")
                .2;
            for (name, control, code) in (self.faults)(slot) {
                let class = format!("{slot}_{name}");
                let step = format!("fault.{class}");
                required.insert(step.clone());
                classes.push(MutationClassEntry {
                    class_id: class,
                    description: format!("Design {slot} {name}"),
                    kind: MutationKind::Deterministic,
                    trials: 1,
                    seed_rule: format!("lab {number}"),
                    applicability: format!("{bead} design records"),
                    fixture_digest: hash(bytes),
                    capture_record_id: format!("{bead}/design/v1/{slot}/{name}"),
                    inputs: vec![],
                    controls: vec![ControlId::new(control)],
                    ka_check: Some(step),
                    expected_refusal_code: Some(code),
                    in_gate_rb04_denominator: false,
                    owner_bead: bead.clone(),
                });
            }
        }
        let library = MutationLibrary::build(
            format!("bd{number}-firm-v1"),
            fingerprint(&probe)?,
            hash(include_bytes!("../../../../registries/gates.toml")),
            classes,
        )?;
        let reg = LibraryRegistry::new().register_in_cas(&mut cas, library)?;
        pins.insert("mutation_library".into(), reg.library.digest_prefixed());
        pins.insert("mutation_cas".into(), format!("blake3:{}", reg.cas_root));
        let mut ctx = ValidationContext {
            expected_inputs: pins,
            expected_bin_digests: binaries,
            fault_library: Some(&reg.library),
            require_fault_steps: required,
            require_exec_steps: std::iter::once("exec.help".into())
                .chain((self.cli_steps)("s01"))
                .chain((self.cli_steps)("s02"))
                .collect(),
            canaries: self.canaries.iter().copied().map(str::to_owned).collect(),
            ..ValidationContext::default()
        };
        let mut traces = Vec::new();
        for (slot, host) in ["s01", "s02"].into_iter().zip(&hosts) {
            traces.push((
                slot.to_owned(),
                V::Object(vec![
                    ("anchor".into(), V::string(&host.anchor)),
                    ("before".into(), V::string(&host.early)),
                    ("trace".into(), host.trace.value()),
                ]),
            ));
        }
        for &(slot, ref trace) in &extra {
            traces.push((
                slot.to_string(),
                V::Object(vec![("trace".into(), trace.value())]),
            ));
        }
        let encode = |obj: V| String::from_utf8(encode_sorted(&obj).unwrap()).unwrap();
        let names = V::Object(
            self.files
                .iter()
                .map(|(k, path, _)| (k.to_string(), V::string(*path)))
                .collect(),
        );
        let bins = V::Object(
            ctx.expected_bin_digests
                .iter()
                .map(|(k, d)| (k.to_string(), V::string(d)))
                .collect(),
        );
        let mut child = Command::new("bash")
            .arg(self.script)
            .current_dir(&repo)
            .env("FPLINED_BIN", &daemon)
            .env("FPLINE_BIN", &cli)
            .env(variable("PROBE"), &probe)
            .env(variable("FILES"), encode(names))
            .env(variable("BINS"), encode(bins))
            .env(variable("READS"), encode(V::Object(traces)))
            .env(variable("DIR"), &work)
            .env(variable("TRIALS"), reg.library.to_v10_json())
            .env(variable("CAS"), reg.cas_root.to_hex())
            .env("FPLINE_TESTLOG_OUT", &path)
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()?;
        let started = Timer::now();
        while child.try_wait()?.is_none() {
            let serve = hosts.iter_mut().try_for_each(Host::serve);
            if serve.is_err() || started.elapsed() > Duration::from_secs(420) {
                let _ = child.kill();
                let _ = child.wait();
                serve?;
                return Err(format!("bounded {bead} driver timed out").into());
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        let output = child.wait_with_output()?;
        assert!(
            output.status.success(),
            "{bead} driver failed in {}",
            work.display()
        );
        assert!(hosts.iter().all(|h| {
            h.policy.is_none()
                && h.value_only.is_none()
                && h.without_parent
                    .as_ref()
                    .is_none_or(|(_, state)| state.is_none())
        }));
        assert_eq!(
            ctx.expected_bin_digests["fpline"],
            format!("blake3:{}", fingerprint(&cli)?)
        );
        for (name, executable) in [("fplined", &daemon), (&format!("e2e_bd_{number}"), &probe)] {
            assert_eq!(
                ctx.expected_bin_digests[name],
                format!("blake3:{}", fingerprint(executable)?)
            );
        }
        let summary = json(&output.stdout)?;
        assert_eq!(text(&summary, "verdict"), "PASS");
        assert_eq!(value(&summary, "eligible"), &V::Bool(false));
        let mut traces = vec![("s01", &hosts[0].trace), ("s02", &hosts[1].trace)];
        traces.extend(extra.iter().map(|(slot, trace)| (*slot, trace)));
        let bytes = fs::read(&path)?;
        check(&bytes, &traces, &ctx)?;
        let receipt = append_validated_log(&bytes, &mut cas, &ctx)?;
        assert_eq!(text(&summary, "log_digest"), receipt.raw_log_digest);
        assert_eq!(text(&summary, "trace_digest"), receipt.trace_digest);
        assert_eq!(receipt.restore_verified(&cas, &ctx)?, bytes);
        // The initial release supports v1 only. Version 0 is an invalid
        // N-1 witness. Neither direction of drift can qualify a receipt.
        for version in ["fpline.testlog/0", "fpline.testlog/2"] {
            let bad = std::str::from_utf8(&bytes)?.replacen("fpline.testlog/1", version, 1);
            assert!(fpline_formats::testlog::decode(bad.as_bytes()).is_err());
            let report = validate_log_bytes(bad.as_bytes(), &mut ctx);
            assert_eq!(report.exit_code(), 8);
            assert!(
                report.failures[0]
                    .rule
                    .log_invalid_reason()
                    .starts_with("log_invalid:V-")
            );
            assert!(append_validated_log(bad.as_bytes(), &mut cas, &ctx).is_err());
        }
        let altered = std::str::from_utf8(&bytes)?.replacen(
            &ctx.expected_inputs["s01"],
            &format!("blake3:{}", hash(b"other")),
            1,
        );
        assert_ne!(altered.as_bytes(), bytes);
        assert!(append_validated_log(altered.as_bytes(), &mut cas, &ctx).is_err());
        drop(cas);
        CasStore::inspect_existing(&root, |store| -> Check {
            for &(k, _, source) in self.files {
                assert_eq!(store.get_verified(roots[k])?.1, source);
            }
            check_sources(store, &roots)?;
            check(&receipt.restore_verified(store, &ctx)?, &traces, &ctx)
        })??;
        println!(
            "{bead} design only, exec_steps={} faults={} log={} trace={} validation={} store={}",
            ctx.require_exec_steps.len(),
            ctx.require_fault_steps.len(),
            receipt.log_digest,
            receipt.trace_digest,
            receipt.validator_report_digest,
            root.display()
        );
        Ok(())
    }
}
