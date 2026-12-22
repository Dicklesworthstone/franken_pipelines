//! D-20 custodian. It never runs inside the gateway invocation.
#![forbid(unsafe_code)]
use std::process::ExitCode;

fn main() -> ExitCode {
    match fpline_service::scored::serve(std::env::args_os().skip(1)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("fpline-scored: {error}");
            ExitCode::from(if error.refusal().is_some() { 7 } else { 5 })
        }
    }
}
