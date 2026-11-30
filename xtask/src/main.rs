use std::process::ExitCode;

// Subcommand modules: each bead owns its own module file under xtask/src/.
// Keep edits to this file to one-line module + COMMANDS registrations.

struct Command {
    name: &'static str,
    summary: &'static str,
    run: fn(&[String]) -> ExitCode,
}

const COMMANDS: &[Command] = &[
    // Register subcommands here, one line per subcommand.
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
