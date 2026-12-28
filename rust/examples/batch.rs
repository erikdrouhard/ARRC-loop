//! Runs one JSON input per line of stdin and writes one JSON outcome per line.
//! `parity/compare.mjs` drives it.

use std::io::{self, BufWriter, Write};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut out = BufWriter::new(io::stdout().lock());
    for line in io::stdin().lines() {
        let outcome = arrc_loop::run_arrc(&serde_json::from_str(&line?)?);
        serde_json::to_writer(&mut out, &outcome)?;
        out.write_all(b"\n")?;
    }
    Ok(out.flush()?)
}
