use std::collections::BTreeMap;

use wasm_bindgen::prelude::*;

use crate::{parse_pipeline, tokenize};

fn escape_json(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out
}

fn default_vfs() -> BTreeMap<String, String> {
    let mut fs = BTreeMap::new();
    fs.insert(
        "/home/demo/notes.txt".to_string(),
        "rust wasm shell\nalpha line\nbeta line\nalpha line\nerror 404\n".to_string(),
    );
    fs.insert(
        "/home/demo/readme.md".to_string(),
        "# cli-shell sandbox\nSupports pipelines (|) and redirections (<, >, >>).\n".to_string(),
    );
    fs.insert("/etc/hostname".to_string(), "jmjlabs-wasm\n".to_string());
    fs
}

/// Parses a shell command with `cli-shell::tokenize` + `parse_pipeline` and simulates execution over an in-memory VFS.
#[wasm_bindgen]
pub fn run_shell_command(line: &str) -> String {
    let tokens = match tokenize(line) {
        Ok(t) => t,
        Err(e) => {
            return format!("{{\"ok\":false,\"error\":\"{}\"}}", escape_json(&e));
        }
    };
    let pipeline = match parse_pipeline(line) {
        Ok(Some(p)) => p,
        Ok(None) => {
            return "{\"ok\":true,\"tokens\":0,\"stages\":0,\"ast\":\"\",\"output\":\"\"}"
                .to_string();
        }
        Err(e) => {
            return format!("{{\"ok\":false,\"error\":\"{}\"}}", escape_json(&e));
        }
    };

    let mut vfs = default_vfs();
    let mut stdin_buf = String::new();
    let mut ast_lines = Vec::new();
    let mut trace = Vec::new();

    for (idx, cmd) in pipeline.commands.iter().enumerate() {
        ast_lines.push(format!(
            "stage[{idx}]: prog={:?} args={:?} in={:?} out={:?}",
            cmd.program, cmd.args, cmd.stdin_file, cmd.stdout_file
        ));

        if let Some(in_file) = &cmd.stdin_file {
            let resolved = if in_file.starts_with('/') {
                in_file.clone()
            } else {
                format!("/home/demo/{in_file}")
            };
            stdin_buf = vfs.get(&resolved).cloned().unwrap_or_default();
        }

        let out = match cmd.program.as_str() {
            "echo" => format!("{}\n", cmd.args.join(" ")),
            "pwd" => "/home/demo\n".to_string(),
            "ls" => {
                let mut entries: Vec<&String> = vfs.keys().collect();
                entries.sort();
                format!(
                    "{}\n",
                    entries
                        .iter()
                        .map(|s| s.as_str())
                        .collect::<Vec<_>>()
                        .join("\n")
                )
            }
            "cat" => {
                if cmd.args.is_empty() {
                    stdin_buf.clone()
                } else {
                    let mut buf = String::new();
                    for a in &cmd.args {
                        let path = if a.starts_with('/') {
                            a.clone()
                        } else {
                            format!("/home/demo/{a}")
                        };
                        if let Some(content) = vfs.get(&path) {
                            buf.push_str(content);
                        } else {
                            buf.push_str(&format!("cat: {a}: No such file (virtual FS)\n"));
                        }
                    }
                    buf
                }
            }
            "grep" => {
                let needle = cmd.args.first().map(|s| s.as_str()).unwrap_or("");
                let matched: Vec<&str> = stdin_buf.lines().filter(|l| l.contains(needle)).collect();
                if matched.is_empty() {
                    String::new()
                } else {
                    format!("{}\n", matched.join("\n"))
                }
            }
            "sort" => {
                let mut lines: Vec<&str> = stdin_buf.lines().collect();
                lines.sort_unstable();
                if lines.is_empty() {
                    String::new()
                } else {
                    format!("{}\n", lines.join("\n"))
                }
            }
            "uniq" => {
                let mut out_lines: Vec<&str> = Vec::new();
                for l in stdin_buf.lines() {
                    if out_lines.last().copied() != Some(l) {
                        out_lines.push(l);
                    }
                }
                if out_lines.is_empty() {
                    String::new()
                } else {
                    format!("{}\n", out_lines.join("\n"))
                }
            }
            "wc" => {
                let l = stdin_buf.lines().count();
                let w = stdin_buf.split_whitespace().count();
                let b = stdin_buf.len();
                format!("{l} {w} {b}\n")
            }
            "head" => {
                let n = cmd
                    .args
                    .first()
                    .and_then(|s| s.parse::<usize>().ok())
                    .unwrap_or(5);
                let taken: Vec<&str> = stdin_buf.lines().take(n).collect();
                if taken.is_empty() {
                    String::new()
                } else {
                    format!("{}\n", taken.join("\n"))
                }
            }
            "history" => {
                "   1  ls\n   2  cat notes.txt | sort | uniq\n   3  echo \"hello | world\"\n"
                    .to_string()
            }
            "cd" => {
                let target = cmd.args.first().map(|s| s.as_str()).unwrap_or("/home/demo");
                format!("[simulated] cwd -> {target}\n")
            }
            "exit" => {
                let code = cmd
                    .args
                    .first()
                    .and_then(|s| s.parse::<i32>().ok())
                    .unwrap_or(0);
                format!("[simulated] exit({code})\n")
            }
            other => format!("[simulated] exec {other} {}\n", cmd.args.join(" ")),
        };

        if let Some((out_file, append)) = &cmd.stdout_file {
            let resolved = if out_file.starts_with('/') {
                out_file.clone()
            } else {
                format!("/home/demo/{out_file}")
            };
            if *append {
                vfs.entry(resolved.clone()).or_default().push_str(&out);
            } else {
                vfs.insert(resolved.clone(), out.clone());
            }
            trace.push(format!(
                "redirected {} -> {resolved}",
                if *append { ">>" } else { ">" }
            ));
            stdin_buf.clear();
        } else {
            stdin_buf = out;
        }
    }

    let mut report = String::new();
    report.push_str(&format!("$ {line}\n"));
    if !stdin_buf.is_empty() {
        report.push_str(&stdin_buf);
    }
    if !trace.is_empty() {
        report.push_str(&format!("\n[vfs] {}\n", trace.join("; ")));
    }
    report.push_str("\n--- parsed pipeline AST ---\n");
    report.push_str(&ast_lines.join("\n"));

    format!(
        "{{\"ok\":true,\"tokens\":{},\"stages\":{},\"output\":\"{}\"}}",
        tokens.len(),
        pipeline.commands.len(),
        escape_json(&report)
    )
}
