//! The Rust port of `src/cli/` (Wave 1: args, commands, formatters, runner).

#![forbid(unsafe_code)]

pub mod constants;
pub mod formatters;
pub mod runner;

use serde_json::Value;

use runner::{
    is_registered_subcommand, looks_like_subcommand_impl, parse_cli_args_typed, run_cli_sync,
    unknown_command_message_impl,
};

/// Port of `isSubcommand` (`src/cli/allowedCommands.ts:8`).
pub fn is_subcommand(command: Option<String>) -> Result<bool, String> {
    Ok(command.as_deref().is_some_and(is_registered_subcommand))
}

/// Port of `looksLikeSubcommand` (`src/cli/allowedCommands.ts:12`).
pub fn looks_like_subcommand(arg: String) -> Result<bool, String> {
    Ok(looks_like_subcommand_impl(&arg))
}

/// Port of `unknownCommandMessage` (`src/cli/allowedCommands.ts:16`).
pub fn unknown_command_message(command: String) -> Result<String, String> {
    Ok(unknown_command_message_impl(&command))
}

/// Port of `parseCliArgs` (`src/cli/args.ts:4`).
pub fn parse_cli_args(argv: Vec<String>) -> Result<Value, String> {
    let opts = parse_cli_args_typed(&argv);
    serde_json::to_value(opts).map_err(|e| e.to_string())
}

/// Port of `runCli` (`src/cli/run.ts:6`).
pub async fn run_cli(argv: Vec<String>) -> Result<Value, String> {
    let res = run_cli_sync(&argv)?;
    serde_json::to_value(res).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subcommand_detection_matches_node_rules() {
        assert!(is_subcommand(Some("install".into())).unwrap());
        assert!(!is_subcommand(Some("analyze".into())).unwrap());
        assert!(!is_subcommand(None).unwrap());
        assert!(looks_like_subcommand("install".into()).unwrap());
        assert!(looks_like_subcommand("bogus".into()).unwrap());
        assert!(!looks_like_subcommand("./src".into()).unwrap());
        assert!(!looks_like_subcommand("--help".into()).unwrap());
        assert!(!looks_like_subcommand("file.ts".into()).unwrap());
    }

    #[test]
    fn parse_args_defaults_and_flags() {
        let parsed = parse_cli_args(vec![
            "./src".into(),
            "--format=json".into(),
            "--fail-on".into(),
            "error".into(),
        ])
        .unwrap();
        assert_eq!(parsed["path"], "./src");
        assert_eq!(parsed["format"], "json");
        assert_eq!(parsed["failOn"], "error");
        assert_eq!(parsed["help"], false);
    }

    #[test]
    fn unknown_command_message_format() {
        let msg = unknown_command_message("foo".into()).unwrap();
        assert!(msg.contains("tenets: unknown command: foo"));
        assert!(msg.contains("Allowed commands are: install"));
    }
}
