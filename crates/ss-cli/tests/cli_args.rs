use std::process::Command;

fn run(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_striker-slate"))
        .args(args)
        .output()
        .expect("run striker-slate")
}

#[test]
fn help_flags_print_usage_and_succeed() {
    for arg in ["--help", "-h", "help"] {
        let output = run(&[arg]);
        assert!(output.status.success(), "{arg}: {}", String::from_utf8_lossy(&output.stderr));
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(stdout.contains("Subcommands:"), "{stdout}");
        assert!(output.stderr.is_empty(), "{}", String::from_utf8_lossy(&output.stderr));
    }
}

#[test]
fn invalid_numeric_flags_are_rejected() {
    let output = run(&["play", "--plies", "nope"]);
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("invalid value for --plies: nope"), "{stderr}");

    let missing = run(&["play", "--plies"]);
    assert!(!missing.status.success());
    let stderr = String::from_utf8_lossy(&missing.stderr);
    assert!(stderr.contains("missing value for --plies"), "{stderr}");
}

#[test]
fn unknown_options_are_rejected() {
    let output = run(&["doctor", "--not-a-flag"]);
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("unknown option"), "{stderr}");
}
