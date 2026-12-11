//! Glue from the front door to `cli-rs`: forwards argv to `cli_rs::port::runner::run_cli_sync`,
//! writes stdout, and returns the exit code.

use std::ffi::OsString;
use std::io::{self, Write};
use std::process::ExitCode;

use clap::ArgMatches;

pub fn run(command: &str, matches: &ArgMatches) -> ExitCode {
    let mut argv: Vec<String> = Vec::new();
    if command != crate::cli::ROOT {
        argv.push(command.to_string());
    }
    if let Some(rest) = matches.get_many::<OsString>("args") {
        argv.extend(rest.map(|s| s.to_string_lossy().into_owned()));
    }

    match cli_rs::port::runner::run_cli_sync(&argv) {
        Ok(res) => {
            let _ = io::stdout().write_all(res.stdout.as_bytes());
            ExitCode::from(res.exit_code.clamp(0, 255) as u8)
        }
        Err(err) => {
            eprintln!("{err}");
            ExitCode::from(1)
        }
    }
}
