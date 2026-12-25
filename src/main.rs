//! Process entry point for ryvz.

fn main() -> std::process::ExitCode {
    ryvz::run(std::env::args_os())
}
