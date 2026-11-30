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
const USAGE: &str = "registry-check <file.toml> [--canonical | --digest] [--expect-digest <blake3>] [--tolerance <id>]\n\nLoads and validates one registry. Default output is canonical TOML with a digest comment.\n--digest prints the BLAKE3 of the canonical bytes only. --expect-digest refuses a mismatch.\n--tolerance requires a registered tolerance and returns FPLINE-REF-187/exit 3 if absent.\n";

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
            Some("--expect-digest") => {
                if expected.is_some() {
                    return Err(Failure::usage("--expect-digest specified more than once"));
                }
                let value = text(iter.next(), "--expect-digest")?;
                expected = Some(
                    value
                        .parse::<Digest>()
                        .map_err(|e| Failure::usage(e.to_string()))?,
                );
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
    if let Some(id) = tolerance {
        registry.tolerance(&id).map_err(|e| Failure {
            code: e.exit_code(),
            message: e.to_string(),
        })?;
    }
    if digest_only {
        output(out, &format!("{}\n", registry.digest()))
    } else {
        output(
            out,
            &format!(
                "# canonical_blake3 = \"{}\"\n{}",
                registry.digest(),
                registry.canonical_toml()
            ),
        )
    }
}

fn output(out: &mut dyn Write, text: &str) -> Result<(), Failure> {
    out.write_all(text.as_bytes())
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
