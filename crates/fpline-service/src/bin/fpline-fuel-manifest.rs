#![forbid(unsafe_code)]

fn main() -> std::process::ExitCode {
    match fpline_service::fuel_manifest::run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            std::process::ExitCode::FAILURE
        }
    }
}
