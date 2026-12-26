use std::env;
use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::path::Path;
use std::process::{Command, Stdio};

#[cfg(feature = "wasm")]
pub mod wasm;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SimpleCommand {
    pub program: String,
    pub args: Vec<String>,
    pub stdin_file: Option<String>,
    pub stdout_file: Option<(String, bool)>, // (path, append)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pipeline {
    pub commands: Vec<SimpleCommand>,
}

/// Tokenizes a shell command line with single/double quotes, backslash escapes, and operators.
pub fn tokenize(input: &str) -> Result<Vec<String>, String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut chars = input.chars().peekable();
    let mut in_single = false;
    let mut in_double = false;

    while let Some(ch) = chars.next() {
        if in_single {
            if ch == '\'' {
                in_single = false;
            } else {
                current.push(ch);
            }
            continue;
        }

        if in_double {
            match ch {
                '"' => in_double = false,
                '\\' => {
                    if let Some(next) = chars.next() {
                        current.push(next);
                    }
                }
                _ => current.push(ch),
            }
            continue;
        }

        match ch {
            '\'' => in_single = true,
            '"' => in_double = true,
            '\\' => {
                if let Some(next) = chars.next() {
                    current.push(next);
                }
            }
            c if c.is_whitespace() => {
                if !current.is_empty() {
                    tokens.push(std::mem::take(&mut current));
                }
            }
            '|' | '<' => {
                if !current.is_empty() {
                    tokens.push(std::mem::take(&mut current));
                }
                tokens.push(ch.to_string());
            }
            '>' => {
                if !current.is_empty() {
                    tokens.push(std::mem::take(&mut current));
                }
                if chars.peek() == Some(&'>') {
                    chars.next();
                    tokens.push(">>".to_string());
                } else {
                    tokens.push(">".to_string());
                }
            }
            _ => current.push(ch),
        }
    }

    if in_single || in_double {
        return Err("unterminated quote".to_string());
    }
    if !current.is_empty() {
        tokens.push(current);
    }
    Ok(tokens)
}

/// Parses tokens into a pipeline of commands with optional `<`, `>`, and `>>` redirections.
pub fn parse_pipeline(input: &str) -> Result<Option<Pipeline>, String> {
    let tokens = tokenize(input)?;
    if tokens.is_empty() {
        return Ok(None);
    }

    let mut commands = Vec::new();
    let mut i = 0;

    while i < tokens.len() {
        let mut words = Vec::new();
        let mut stdin_file = None;
        let mut stdout_file = None;

        while i < tokens.len() && tokens[i] != "|" {
            match tokens[i].as_str() {
                "<" => {
                    i += 1;
                    let target = tokens.get(i).ok_or("missing file after '<'")?;
                    stdin_file = Some(target.clone());
                }
                ">" => {
                    i += 1;
                    let target = tokens.get(i).ok_or("missing file after '>'")?;
                    stdout_file = Some((target.clone(), false));
                }
                ">>" => {
                    i += 1;
                    let target = tokens.get(i).ok_or("missing file after '>>'")?;
                    stdout_file = Some((target.clone(), true));
                }
                word => words.push(word.to_string()),
            }
            i += 1;
        }

        if words.is_empty() {
            return Err("empty command in pipeline".to_string());
        }

        let program = words.remove(0);
        commands.push(SimpleCommand {
            program,
            args: words,
            stdin_file,
            stdout_file,
        });

        if i < tokens.len() && tokens[i] == "|" {
            i += 1;
            if i == tokens.len() {
                return Err("trailing pipe '|'".to_string());
            }
        }
    }

    Ok(Some(Pipeline { commands }))
}

#[derive(Debug, PartialEq, Eq)]
pub enum ExecOutcome {
    Continue(i32),
    Exit(i32),
}

pub fn execute_pipeline(pipeline: &Pipeline, history: &[String]) -> io::Result<ExecOutcome> {
    // Handle single-command shell builtins directly in-process.
    if pipeline.commands.len() == 1 {
        let cmd = &pipeline.commands[0];
        match cmd.program.as_str() {
            "exit" => {
                let code = cmd
                    .args
                    .first()
                    .and_then(|s| s.parse::<i32>().ok())
                    .unwrap_or(0);
                return Ok(ExecOutcome::Exit(code));
            }
            "cd" => {
                let target = cmd
                    .args
                    .first()
                    .cloned()
                    .or_else(|| env::var("HOME").ok())
                    .unwrap_or_else(|| ".".to_string());
                if let Err(err) = env::set_current_dir(Path::new(&target)) {
                    eprintln!("cli-shell: cd: {target}: {err}");
                    return Ok(ExecOutcome::Continue(1));
                }
                return Ok(ExecOutcome::Continue(0));
            }
            "pwd" => {
                let cwd = env::current_dir()?;
                println!("{}", cwd.display());
                return Ok(ExecOutcome::Continue(0));
            }
            "history" => {
                let mut out = io::stdout().lock();
                for (idx, item) in history.iter().enumerate() {
                    writeln!(out, "{:>4}  {item}", idx + 1)?;
                }
                return Ok(ExecOutcome::Continue(0));
            }
            _ => {}
        }
    }

    // Spawn chained OS processes connected via stdout -> stdin pipes.
    let mut prev_stdout: Option<std::process::ChildStdout> = None;
    let mut children = Vec::with_capacity(pipeline.commands.len());
    let total = pipeline.commands.len();

    for (idx, cmd) in pipeline.commands.iter().enumerate() {
        let is_last = idx + 1 == total;
        let mut proc = Command::new(&cmd.program);
        proc.args(&cmd.args);

        if let Some(in_path) = &cmd.stdin_file {
            let file = File::open(in_path)?;
            proc.stdin(Stdio::from(file));
        } else if let Some(pipe_out) = prev_stdout.take() {
            proc.stdin(Stdio::from(pipe_out));
        }

        if let Some((out_path, append)) = &cmd.stdout_file {
            let file = if *append {
                OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(out_path)?
            } else {
                File::create(out_path)?
            };
            proc.stdout(Stdio::from(file));
        } else if !is_last {
            proc.stdout(Stdio::piped());
        }

        let mut child = proc.spawn()?;
        if !is_last && cmd.stdout_file.is_none() {
            prev_stdout = child.stdout.take();
        }
        children.push(child);
    }

    let mut last_code = 0;
    for mut child in children {
        let status = child.wait()?;
        last_code = status.code().unwrap_or(1);
    }
    Ok(ExecOutcome::Continue(last_code))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokenizes_quotes_and_operators() {
        let tokens = tokenize(r#"echo "hello | world" | grep 'world' >> out.txt"#).unwrap();
        assert_eq!(
            tokens,
            vec![
                "echo",
                "hello | world",
                "|",
                "grep",
                "world",
                ">>",
                "out.txt"
            ]
        );
    }

    #[test]
    fn parses_pipeline_with_redirections() {
        let pipe = parse_pipeline("cat < in.txt | sort | uniq > out.txt")
            .unwrap()
            .unwrap();
        assert_eq!(pipe.commands.len(), 3);
        assert_eq!(pipe.commands[0].stdin_file.as_deref(), Some("in.txt"));
        assert_eq!(
            pipe.commands[2].stdout_file,
            Some(("out.txt".to_string(), false))
        );
    }
}
