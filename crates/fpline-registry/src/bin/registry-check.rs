//! Local registry inspection. This command reads one explicit file; it does not
//! collect data, mutate registries or grant access.
use fpline_core::Digest;
use fpline_registry::{MAX_REGISTRY_BYTES, Registry};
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
fn run() -> Result<(), Failure> {
    let mut args = std::env::args_os().skip(1);
    let first = args.next().ok_or_else(|| Failure::usage(USAGE))?;
    if first == "--help" || first == "-h" {
        if args.next().is_some() {
            return Err(Failure::usage("help takes no arguments"));
        }
        return output(USAGE);
    }
    let path = PathBuf::from(first);
    let mut digest_only = false;
    let mut output_option = false;
    let mut expected = None;
    let mut tolerance = None;
    fn text(value: Option<OsString>, option: &str) -> Result<String, Failure> {
        value
            .and_then(|v| v.into_string().ok())
            .ok_or_else(|| Failure::usage(format!("{option} needs a UTF-8 value")))
    }
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--digest" | "--canonical") => {
                if output_option {
                    return Err(Failure::usage("output option specified more than once"));
                }
                output_option = true;
                digest_only = arg == "--digest";
            }
            Some("--expect-digest") => {
                if expected.is_some() {
                    return Err(Failure::usage("--expect-digest specified more than once"));
                }
                let value = text(args.next(), "--expect-digest")?;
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
                tolerance = Some(text(args.next(), "--tolerance")?);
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
        output(&format!("{}\n", registry.digest()))
    } else {
        output(&format!(
            "# canonical_blake3 = \"{}\"\n{}",
            registry.digest(),
            registry.canonical_toml()
        ))
    }
}
fn output(text: &str) -> Result<(), Failure> {
    std::io::stdout()
        .lock()
        .write_all(text.as_bytes())
        .map_err(|e| Failure::usage(format!("output: {e}")))
}
fn main() {
    if let Err(error) = run() {
        eprintln!("{}", error.message);
        std::process::exit(i32::from(error.code));
    }
}
