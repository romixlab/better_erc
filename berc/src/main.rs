//! The `berc` program; its commands are in [`berc::cli`].

fn main() -> std::process::ExitCode {
    berc::cli::run()
}
