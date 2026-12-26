use std::io::{self, BufRead, IsTerminal, Write};
use std::process::ExitCode;

use clap::Parser;
use cli_shell::{ExecOutcome, execute_pipeline, parse_pipeline};

#[derive(Parser, Debug)]
#[command(
    name = "cli-shell",
    version,
    about = "Interactive POSIX-style command-line shell"
)]
struct Cli {
    /// Execute a single command string and exit
    #[arg(short = 'c', long = "command")]
    command: Option<String>,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let mut history = Vec::new();

    if let Some(cmd_str) = cli.command {
        return run_line(&cmd_str, &mut history)
            .map(|c| ExitCode::from(c as u8))
            .unwrap_or(ExitCode::FAILURE);
    }

    let stdin = io::stdin();
    let interactive = stdin.is_terminal();
    let mut reader = stdin.lock();
    let mut line = String::new();
    let mut last_code = 0i32;

    loop {
        if interactive {
            print!("cli-shell> ");
            let _ = io::stdout().flush();
        }

        line.clear();
        match reader.read_line(&mut line) {
            Ok(0) => break,
            Ok(_) => {
                let trimmed = line.trim();
                if trimmed.is_empty() || trimmed.starts_with('#') {
                    continue;
                }
                history.push(trimmed.to_string());
                match parse_pipeline(trimmed) {
                    Ok(Some(pipeline)) => match execute_pipeline(&pipeline, &history) {
                        Ok(ExecOutcome::Continue(code)) => last_code = code,
                        Ok(ExecOutcome::Exit(code)) => return ExitCode::from(code as u8),
                        Err(err) => {
                            eprintln!("cli-shell: {err}");
                            last_code = 127;
                        }
                    },
                    Ok(None) => {}
                    Err(msg) => {
                        eprintln!("cli-shell: syntax error: {msg}");
                        last_code = 2;
                    }
                }
            }
            Err(err) => {
                eprintln!("cli-shell: read error: {err}");
                return ExitCode::FAILURE;
            }
        }
    }

    ExitCode::from(last_code as u8)
}

fn run_line(input: &str, history: &mut Vec<String>) -> Option<i32> {
    history.push(input.to_string());
    match parse_pipeline(input) {
        Ok(Some(pipeline)) => match execute_pipeline(&pipeline, history) {
            Ok(ExecOutcome::Continue(code)) | Ok(ExecOutcome::Exit(code)) => Some(code),
            Err(err) => {
                eprintln!("cli-shell: {err}");
                Some(127)
            }
        },
        Ok(None) => Some(0),
        Err(msg) => {
            eprintln!("cli-shell: syntax error: {msg}");
            Some(2)
        }
    }
}
