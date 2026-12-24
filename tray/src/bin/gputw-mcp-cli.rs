use gputw_mcp::cli;
use std::env;
use std::process::ExitCode;

fn main() -> ExitCode {
    #[cfg(windows)]
    if let Err(error) = gputw_mcp::win::harden_dll_search() {
        eprintln!("gputw-mcp-cli: {error}");
        return ExitCode::FAILURE;
    }
    ExitCode::from(cli::main(env::args_os().skip(1).collect()))
}
