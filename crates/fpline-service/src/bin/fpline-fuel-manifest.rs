//! Offline subcommand of fplined. Keep the process exit convention separate
//! from the service library and the evidence it returns.
#![forbid(unsafe_code)]

pub(super) fn run(args: &[String]) -> std::process::ExitCode {
    match fpline_service::fuel_manifest::run(args) {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            std::process::ExitCode::FAILURE
        }
    }
}
