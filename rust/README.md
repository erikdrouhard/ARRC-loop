# ARRC Loop in Rust

A port of the ARRC runtime in `../src`, for Rust 1.85 and later. It is not published to crates.io.

```rust
use arrc_loop::{Input, TriggerContext, run_arrc};

let outcome = run_arrc(&Input {
    metadata: TriggerContext { high_stakes: true, ..Default::default() },
    ..Input::new("The API always returns JSON and never fails silently.")
});
assert_eq!(outcome.output.unwrap(), "The API usually returns JSON and rarely fails silently.");
```

The `arrc-loop [FILE]` command reads an input as JSON from a file or stdin and prints the outcome as JSON:

```sh
cd rust
echo '{"draft":"Deploys always succeed.","metadata":{"highStakes":true}}' | cargo run --release
cargo test && cargo clippy --all-targets && cargo fmt --check
```

## Differences from TypeScript

The JSON has the same shape and values, except:

- Span offsets, and the ids and issue keys that contain them, count UTF-8 bytes instead of UTF-16 units. They are equal for ASCII drafts.
- Text clipped in the middle of an emoji leaves the emoji out instead of keeping half of it.
- The command refuses JSON that doesn't fit the input type, such as an unknown `taskType` or a negative `maxRounds`.

Everything else is kept, including behavior that looks unintended. Fix these in both versions:

- The classifier counts 2 absolute terms in any draft that has at least one.
- `99%` counts as evidence only when a letter, digit or `_` follows the percent sign.
- A policy repair can add `(criteria to be specified)` more than once.
- When a sentence appears twice, both challenges point at the first copy.

## Parity

Run this from the repository root after a change to either version:

```sh
npm run build
node rust/parity/compare.mjs 20000 1   # number of random inputs, seed
```

It runs the cases of the `verify-arrc-loop` skill and random drafts through both versions and compares whole outcomes. The drafts are built from the phrases in the TypeScript patterns.

Patterns are the TypeScript ones, compiled by `text::compile` to match as JavaScript does. Copy a changed pattern across as it is, except that `.` and `[^…]` need a `(?u:…)` group.
