//! Local registry inspection CLI module (`fpline_registry::run_cli`).
//!
//! This file is compiled as the `fpline-registry` library's `cli` module via
//! `#[path = "bin/registry-check.rs"]` (with `autobins = false` in `Cargo.toml`,
//! so no standalone binary is built under D-32 until the `fpline` CLI lands).
//! It is kept at this path under the workspace no-delete rule until the owner
//! relocates it.
//!
//! This entry point reads one explicit file; it does not collect data, mutate
//! registries or grant access.
use crate::{MAX_REGISTRY_BYTES, Registry};
use fpline_core::Digest;
use std::{
    ffi::OsString,
    fs::File,
    io::{Read, Write},
    path::PathBuf,
};

struct Failure {
    code: u8,
    message: String,
}
impl Failure {
    fn usage(message: impl Into<String>) -> Self {
        Self {
            code: 2,
            message: message.into(),
        }
    }
}
const USAGE: &str = "registry-check <file.toml> [--canonical | --digest] [--expect-digest <blake3>] [--expect-epoch <epoch>] [--tolerance <id> --expect-rule <blake3>]\n\nLoads and validates one registry. Default output is canonical TOML with a digest comment.\n--digest prints the BLAKE3 of the canonical bytes only. --expect-digest refuses a mismatch.\n--tolerance requires registry digest and epoch pins. A resolved rule requires its own canonical row digest. An absent ID returns FPLINE-REF-187/exit 3.\n";

fn run(args: &[OsString], out: &mut dyn Write) -> Result<(), Failure> {
    let mut iter = args.iter();
    let first = iter.next().ok_or_else(|| Failure::usage(USAGE))?;
    if matches!(first.to_str(), Some("--help" | "-h")) {
        if iter.next().is_some() {
            return Err(Failure::usage("help takes no arguments"));
        }
        return output(out, USAGE);
    }
    let path = PathBuf::from(first);
    let mut digest_only = false;
    let mut output_option = false;
    let mut expected = None;
    let mut expected_epoch = None;
    let mut expected_rule = None;
    let mut tolerance = None;
    fn text<'a>(value: Option<&'a OsString>, option: &str) -> Result<&'a str, Failure> {
        value
            .and_then(|v| v.to_str())
            .ok_or_else(|| Failure::usage(format!("{option} needs a UTF-8 value")))
    }
    while let Some(arg) = iter.next() {
        match arg.to_str() {
            Some(flag @ ("--digest" | "--canonical")) => {
                if output_option {
                    return Err(Failure::usage("output option specified more than once"));
                }
                output_option = true;
                digest_only = flag == "--digest";
            }
            Some(flag @ ("--expect-digest" | "--expect-rule")) => {
                let pin = if flag == "--expect-digest" { &mut expected } else { &mut expected_rule };
                if pin.is_some() {
                    return Err(Failure::usage(format!("{flag} specified more than once")));
                }
                let value = text(iter.next(), flag)?;
                *pin = Some(
                    value
                        .parse::<Digest>()
                        .map_err(|e| Failure::usage(e.to_string()))?,
                );
            }
            Some("--expect-epoch") => {
                if expected_epoch.is_some() {
                    return Err(Failure::usage("--expect-epoch specified more than once"));
                }
                expected_epoch = Some(text(iter.next(), "--expect-epoch")?.parse::<u64>()
                    .map_err(|_| Failure::usage("--expect-epoch needs an unsigned integer"))?);
            }
            Some("--tolerance") => {
                if tolerance.is_some() {
                    return Err(Failure::usage("--tolerance specified more than once"));
                }
                tolerance = Some(text(iter.next(), "--tolerance")?.to_owned());
            }
            _ => return Err(Failure::usage("unknown option; use registry-check --help")),
        }
    }
    if tolerance.is_some() && (expected.is_none() || expected_epoch.is_none()) {
        return Err(Failure::usage("--tolerance requires --expect-digest and --expect-epoch"));
    }
    if expected_rule.is_some() && tolerance.is_none() {
        return Err(Failure::usage("--expect-rule requires --tolerance"));
    }
    let file = File::open(&path).map_err(|e| Failure::usage(format!("{}: {e}", path.display())))?;
    let mut bytes = Vec::new();
    file.take((MAX_REGISTRY_BYTES + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|e| Failure::usage(format!("{}: {e}", path.display())))?;
    if bytes.len() > MAX_REGISTRY_BYTES {
        return Err(Failure::usage("registry exceeds the 4 MiB bound"));
    }
    let text = std::str::from_utf8(&bytes).map_err(|_| Failure::usage("registry is not UTF-8"))?;
    let registry = Registry::load(&path.display().to_string(), text)
        .map_err(|e| Failure::usage(e.to_string()))?;
    if expected.is_some_and(|digest| digest != registry.digest()) {
        return Err(Failure::usage(format!(
            "canonical digest mismatch: observed {}",
            registry.digest()
        )));
    }
    if expected_epoch.is_some_and(|epoch| epoch != registry.epoch()) {
        return Err(Failure::usage(format!("registry epoch mismatch: observed {}", registry.epoch())));
    }
    if let Some(id) = tolerance {
        let row = registry.tolerance(&id).map_err(|e| Failure {
            code: e.exit_code(),
            message: e.to_string(),
        })?;
        let expected_rule = expected_rule.ok_or_else(|| Failure::usage("resolved tolerance requires --expect-rule"))?;
        if expected_rule != row.content_digest() {
            return Err(Failure::usage(format!("tolerance {id} canonical row digest mismatch: observed {}", row.content_digest())));
        }
    }
    if digest_only {
        output(out, &format!("{}\n", registry.digest()))
    } else {
        let header = format!("# canonical_blake3 = \"{}\"\n", registry.digest());
        let canonical = registry.canonical_toml();
        if header.len() + canonical.len() > MAX_REGISTRY_BYTES {
            return Err(Failure::usage("canonical output with digest header exceeds the 4 MiB replay bound"));
        }
        out.write_all(header.as_bytes())
            .map_err(|e| Failure::usage(format!("output: {e}")))?;
        output(out, canonical)
    }
}

fn output(out: &mut dyn Write, text: &str) -> Result<(), Failure> {
    out.write_all(text.as_bytes())
        .and_then(|()| out.flush())
        .map_err(|e| Failure::usage(format!("output: {e}")))
}

/// Executes the `registry-check` CLI entry point against `args` (without program name),
/// writing accepted output to `out` and diagnostics to `err`.
///
/// Exit codes match the original command contract:
/// - `0` on valid registry inspection or `--help`
/// - `2` on usage, I/O, malformed input, unsupported schema, or digest mismatch
/// - `3` on missing tolerance (`FPLINE-REF-187`)
pub fn run_cli(args: &[OsString], out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    match run(args, out) {
        Ok(()) => 0,
        Err(error) => {
            let _ = writeln!(err, "{}", error.message);
            i32::from(error.code)
        }
    }
}
