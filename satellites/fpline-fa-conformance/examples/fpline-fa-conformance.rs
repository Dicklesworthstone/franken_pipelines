//! Compile a signed synthetic outbox for comparison with the FA subprocess.
#![forbid(unsafe_code)]

fn main() -> Result<(), Box<dyn std::error::Error>> {
    fpline_fa_conformance::run_compiler()
}
