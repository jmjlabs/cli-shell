use assert_cmd::Command;
use predicates::prelude::*;

#[test]
fn executes_builtin_pwd_and_command_flag() {
    Command::cargo_bin("cli-shell")
        .unwrap()
        .args(["-c", "pwd"])
        .assert()
        .success()
        .stdout(predicate::str::is_empty().not());
}

#[test]
fn exits_cleanly_from_non_interactive_script() {
    Command::cargo_bin("cli-shell")
        .unwrap()
        .write_stdin("pwd\nexit 0\n")
        .assert()
        .success();
}
