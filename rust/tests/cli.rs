//! The `arrc-loop` command, as a shell sees it.

use std::io::Write;
use std::process::{Command, Output, Stdio};

fn arrc_loop(args: &[&str], stdin: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_arrc-loop"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // The command does not read stdin when it is given a file, so the pipe may be closed.
    let _ = child.stdin.take().unwrap().write_all(stdin.as_bytes());
    child.wait_with_output().unwrap()
}

#[test]
fn reads_the_typescript_wire_format_and_writes_it_back() {
    let run = arrc_loop(
        &[],
        r#"{"draft":"Deploys always succeed.","taskType":"general","metadata":{"highStakes":true}}"#,
    );
    assert!(run.status.success());
    let outcome: serde_json::Value = serde_json::from_slice(&run.stdout).unwrap();
    assert_eq!(outcome["decision"], "narrow");
    assert_eq!(outcome["output"], "Deploys usually succeed.");
    assert_eq!(outcome["shouldShip"], true);
    assert_eq!(outcome["rounds"][0]["challenges"][0]["issueKey"], "factual:always:0");
}

#[test]
fn refuses_input_it_cannot_read() {
    for (args, stdin, message) in [
        (&[][..], r#"{"draft":"x","taskType":"nope"}"#, "invalid input: unknown variant `nope`"),
        (&[], r#"{"draft":"x","maxRounds":-1}"#, "invalid input: invalid value"),
        (&[], "", "invalid input: EOF"),
        (&["/no/such/file"], "", "cannot read /no/such/file"),
    ] {
        let run = arrc_loop(args, stdin);
        let stderr = String::from_utf8_lossy(&run.stderr);
        assert_eq!(run.status.code(), Some(1));
        assert!(run.stdout.is_empty());
        assert!(stderr.starts_with("arrc-loop: ") && stderr.contains(message), "{stderr}");
    }
}
