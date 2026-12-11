mod cli;
mod units;

use std::process::ExitCode;

fn main() -> ExitCode {
    let matches = cli::command().get_matches();
    let (command, sub) = matches.subcommand().unwrap_or((cli::ROOT, &matches));
    units::dispatch(command, sub).unwrap_or_else(|| {
        eprintln!("{}: no handler for `{command}`", cli::ROOT);
        ExitCode::from(2)
    })
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static NEXT_FIXTURE: AtomicUsize = AtomicUsize::new(0);

    fn run_source(extension: &str, source: &str) -> cli_rs::port::runner::CliResult {
        let id = NEXT_FIXTURE.fetch_add(1, Ordering::Relaxed);
        let root =
            std::env::temp_dir().join(format!("tenets-cli-polyglot-{}-{id}", std::process::id()));
        fs::create_dir_all(&root).expect("create isolated CLI fixture");
        let file = root.join(format!("sample.{extension}"));
        fs::write(&file, source).expect("write CLI fixture");

        let args = vec![
            file.to_string_lossy().into_owned(),
            "--format".into(),
            "json".into(),
        ];
        let result = cli_rs::port::runner::run_cli_sync(&args).expect("run CLI analyzer");
        fs::remove_dir_all(root).expect("remove isolated CLI fixture");
        result
    }

    #[test]
    fn cli_analyzes_python_files() {
        let result = run_source(
            "py",
            "def deep(a, b, c, d, e):\n    if a:\n        if b:\n            if c:\n                if d:\n                    if e:\n                        return 1\n    return 0\n",
        );

        assert_eq!(result.exit_code, 1);
        assert!(result.stdout.contains("kiss/nesting-depth"));
        assert!(result.stdout.contains("\"skippedFiles\":[]"));
    }

    #[test]
    fn cli_analyzes_go_files() {
        let result = run_source(
            "go",
            "package sample\nfunc Deep(a, b, c, d, e bool) int {\n if a {\n  if b {\n   if c {\n    if d {\n     if e { return 1 }\n    }\n   }\n  }\n }\n return 0\n}\n",
        );

        assert_eq!(result.exit_code, 1);
        assert!(result.stdout.contains("kiss/nesting-depth"));
        assert!(result.stdout.contains("\"skippedFiles\":[]"));
    }
}
