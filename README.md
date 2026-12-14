# cli-shell

An interactive and scriptable POSIX-style command-line shell in Rust supporting quoted tokenization, multi-stage process pipelines (`|`), file I/O redirection (`<`, `>`, `>>`), core builtins (`cd`, `pwd`, `history`, `exit`), and `-c` one-shot execution.

---

## Architecture

```text
  REPL / -c / stdin --> [ tokenize() ] (single/double quotes, escapes, | < > >>)
                                |
                                v
                        [ parse_pipeline() ] -> Pipeline { Vec<SimpleCommand> }
                                |
           +--------------------+--------------------+
           | Single Builtin                          | External / Piped Commands
           v                                         v
  In-Process Dispatch                       OS Process Spawner (std::process::Command)
  cd | pwd | history | exit                 Connects child[i].stdout -> child[i+1].stdin
                                            Applies < / > / >> via Stdio::from(File)
                                            Waits for all children -> returns last exit code
```

---

## Module Responsibilities

| File | Responsibility |
| --- | --- |
| `src/lib.rs` | Lexer (`tokenize`), pipeline AST parser (`parse_pipeline`), builtin handlers, and OS process pipeline executor. |
| `src/main.rs` | Interactive TTY prompt loop, `-c` command mode, history tracking, and exit code propagation. |
| `tests/cli.rs` | Integration tests verifying `-c` execution, `pwd` builtin, and non-interactive script execution. |

---

## Design Decisions & Trade-Offs

- **In-Process Builtins:** `cd`, `exit`, `pwd`, and `history` run inside the shell process itself—crucial because spawning `cd` in a child process would mutate only the child's working directory and immediately discard it.
- **TTY-Aware Prompting (`IsTerminal`):** Suppresses the `cli-shell> ` prompt when stdin is piped so `cli-shell` can execute scripts cleanly without polluting stdout.
- **Zero-Copy Pipe Chaining:** Hands each `ChildStdout` file descriptor directly into the next `Command::stdin(Stdio::from(...))`, letting the OS kernel stream pipe buffers between processes with zero userspace copying.

---

## Complexity & Performance Profile

| Metric | Complexity / Value | Notes |
| --- | --- | --- |
| Lex / Parse Time | `O(L)` | Single linear scan over command line length `L`. |
| Pipe Overhead | Zero-copy kernel pipe | Direct OS file-descriptor handoff between child processes. |

---

## Usage & Testing

```bash
cargo build --release
./target/release/cli-shell
./target/release/cli-shell -c 'ls -la | grep Cargo'

make test && make lint
```

---

## Key Engineering Learnings

- **Why `cd` Must Be a Builtin:** Every OS process maintains its own working directory; only an in-process `env::set_current_dir` persists across subsequent commands.
- **Reaping All Pipeline Children:** Waiting on every spawned child in the pipeline (not just the last process) prevents zombie processes from accumulating during long interactive sessions.
