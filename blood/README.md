# ARRC Loop in Blood

A port of the ARRC runtime in `../src` to [Blood](https://github.com/anomalyco/blood) 0.0.26. Blood is early pre-alpha, and its authors say not to use it in production.

- `arrc/` is the library: `arrc.run_arrc(input) -> Outcome`. It has no dependencies, cannot fail, and declares `caps: []`, so the compiler refuses any access to files, the network or the clock.
- `cli/` is `arrc-loop [FILE]`, which reads an input as JSON from a file or stdin and prints the outcome as JSON.
- `parity/` compares the port with the TypeScript package.

```sh
cd blood
blood test && blood check && blood lint
blood build -o arrc-loop arrc_cli.main
echo '{"draft":"Deploys always succeed.","metadata":{"highStakes":true}}' | ./arrc-loop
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

From the repository root, after `npm run build` and the build above:

```sh
node blood/parity/compare.mjs 5000 1   # number of random inputs, seed
```

It runs the cases of the `verify-arrc-loop` skill and random drafts through both versions and compares whole outcomes. The drafts are built from the phrases in the TypeScript patterns, so run it after any change to either version.
