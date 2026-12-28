//! `arrc-loop [FILE]`: reads an ARRC input as JSON from FILE or stdin, writes the outcome as JSON.
//!
//! Exits 0 with an outcome, whatever its decision, and 1 when the input can't be read.

use std::error::Error;
use std::io::{self, Write};
use std::process::ExitCode;

use arrc_loop::{Input, run_arrc};

fn run() -> Result<(), Box<dyn Error>> {
    let text = match std::env::args_os().nth(1) {
        Some(path) => std::fs::read_to_string(&path)
            .map_err(|e| format!("cannot read {}: {e}", path.to_string_lossy()))?,
        None => io::read_to_string(io::stdin()).map_err(|e| format!("cannot read stdin: {e}"))?,
    };
    let input: Input = serde_json::from_str(&text).map_err(|e| format!("invalid input: {e}"))?;
    let mut json = serde_json::to_string_pretty(&run_arrc(&input))?;
    json.push('\n');
    io::stdout().write_all(json.as_bytes())?;
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("arrc-loop: {e}");
            ExitCode::FAILURE
        }
    }
}
