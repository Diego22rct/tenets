use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;

use serde::{Deserialize, Serialize};
use tenets_core::adapter::resolve_path;
use tenets_core::engine::analyze_path;

use super::constants::{AGENT_RULE, HELP_TEXT, severity_rank};
use super::formatters::format_result;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CliOptions {
    pub path: String,
    pub format: String,
    pub fail_on: String,
    pub help: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CliResult {
    pub exit_code: i32,
    pub stdout: String,
}

pub fn is_registered_subcommand(name: &str) -> bool {
    name == "install"
}

fn node_extname(arg: &str) -> &str {
    let base = arg.rsplit(['/', '\\']).next().unwrap_or(arg);
    if base.is_empty() || base == "." || base == ".." {
        return "";
    }
    match base.rfind('.') {
        Some(idx) if idx > 0 => &base[idx..],
        _ => "",
    }
}

pub fn looks_like_subcommand_impl(arg: &str) -> bool {
    if is_registered_subcommand(arg) {
        return true;
    }
    if arg.starts_with('-')
        || arg.starts_with('.')
        || arg.contains('/')
        || arg.contains('\\')
        || !node_extname(arg).is_empty()
    {
        return false;
    }
    if Path::new(arg).exists() {
        return false;
    }
    true
}

pub fn unknown_command_message_impl(command: &str) -> String {
    format!(
        "tenets: unknown command: {command}\nAllowed commands are: install\nRun '@diego22rct/tenets --help' for usage information.\n"
    )
}

fn is_valid_format(v: &str) -> bool {
    matches!(v, "terminal" | "json")
}

fn is_valid_severity(v: &str) -> bool {
    matches!(v, "info" | "warning" | "error")
}

pub fn parse_cli_args_typed(argv: &[String]) -> CliOptions {
    let mut target_path = ".".to_string();
    let mut format = "terminal".to_string();
    let mut fail_on = "warning".to_string();
    let mut help = false;

    let mut i = 0;
    while i < argv.len() {
        let arg = &argv[i];
        if arg.is_empty() {
            i += 1;
            continue;
        }
        if arg == "--help" || arg == "-h" {
            help = true;
        } else if arg == "--format" {
            i += 1;
            if let Some(next) = argv.get(i)
                && !next.is_empty()
                && is_valid_format(next)
            {
                format = next.clone();
            }
        } else if let Some(value) = arg.strip_prefix("--format=") {
            if is_valid_format(value) {
                format = value.to_string();
            }
        } else if arg == "--fail-on" {
            i += 1;
            if let Some(next) = argv.get(i)
                && !next.is_empty()
                && is_valid_severity(next)
            {
                fail_on = next.clone();
            }
        } else if let Some(value) = arg.strip_prefix("--fail-on=") {
            if is_valid_severity(value) {
                fail_on = value.to_string();
            }
        } else if !arg.starts_with('-') {
            target_path = arg.clone();
        }
        i += 1;
    }

    CliOptions {
        path: target_path,
        format,
        fail_on,
        help,
    }
}

pub fn execute_install(argv: &[String]) -> Result<CliResult, String> {
    let target_path = argv.first().map_or(".", String::as_str);
    let resolved = resolve_path(target_path);

    for filename in ["AGENTS.md", "CLAUDE.md"] {
        let file_path = resolved.join(filename);
        write_agent_rule(&file_path)?;
    }

    Ok(CliResult {
        exit_code: 0,
        stdout: "tenets: installed agent guidance in AGENTS.md, CLAUDE.md\n".into(),
    })
}

fn write_agent_rule(file_path: &Path) -> Result<(), String> {
    if !file_path.exists() {
        fs::write(file_path, AGENT_RULE).map_err(|_| {
            format!(
                "Error: ENOENT: no such file or directory, open '{}'",
                file_path.display()
            )
        })?;
        return Ok(());
    }
    let existing = fs::read_to_string(file_path).map_err(|e| format!("Error: {e}"))?;
    if existing.contains("npx @diego22rct/tenets") {
        return Ok(());
    }
    let mut f = OpenOptions::new()
        .append(true)
        .open(file_path)
        .map_err(|e| format!("Error: {e}"))?;
    f.write_all(format!("\n{AGENT_RULE}").as_bytes())
        .map_err(|e| format!("Error: {e}"))?;
    Ok(())
}

pub fn execute_analyze(argv: &[String]) -> CliResult {
    let options = parse_cli_args_typed(argv);
    if options.help {
        return CliResult {
            exit_code: 0,
            stdout: HELP_TEXT.into(),
        };
    }

    let result = match analyze_path(&options.path) {
        Ok(r) => r,
        Err(err) => {
            let msg = err.strip_prefix("Error: ").unwrap_or(&err);
            return CliResult {
                exit_code: 2,
                stdout: format!("tenets: failed to analyze '{}': {msg}\n", options.path),
            };
        }
    };

    let stdout = format_result(&result, &options.format);
    let threshold = severity_rank(&options.fail_on);
    let failing = result
        .findings
        .iter()
        .any(|f| severity_rank(&f.severity) >= threshold);

    CliResult {
        exit_code: if failing { 1 } else { 0 },
        stdout,
    }
}

pub fn run_cli_sync(argv: &[String]) -> Result<CliResult, String> {
    if argv.iter().any(|a| a == "--help" || a == "-h") {
        return Ok(CliResult {
            exit_code: 0,
            stdout: HELP_TEXT.into(),
        });
    }

    if let Some(first) = argv.first()
        && !first.is_empty()
        && looks_like_subcommand_impl(first)
    {
        if is_registered_subcommand(first) {
            return execute_install(&argv[1..]);
        }
        return Ok(CliResult {
            exit_code: 2,
            stdout: unknown_command_message_impl(first),
        });
    }

    Ok(execute_analyze(argv))
}
