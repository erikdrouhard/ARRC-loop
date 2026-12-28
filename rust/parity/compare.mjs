// Compares the Rust port with the TypeScript package on whole outcomes.
//
//   npm run build
//   node rust/parity/compare.mjs [CASES] [SEED]
//
// Two differences are intended, and the TypeScript outcome is adjusted for them first:
// - Offsets are UTF-8 bytes in Rust, UTF-16 units in TypeScript.
// - Where TypeScript clips text in the middle of an emoji, it leaves half a surrogate pair.
//   Rust leaves the emoji out.
import { spawnSync } from "node:child_process";
import { readdirSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { isDeepStrictEqual } from "node:util";
import { runARRC } from "../../dist/index.js";

const here = dirname(fileURLToPath(import.meta.url));
const count = Number(process.argv[2] ?? 20000);
let seed = Number(process.argv[3] ?? 1);

function random() {
  seed = (seed + 0x6d2b79f5) | 0;
  let t = Math.imul(seed ^ (seed >>> 15), 1 | seed);
  t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
}
const pick = (xs) => xs[Math.floor(random() * xs.length)];
const chance = (p) => random() < p;

// Words quoted in the TypeScript patterns, so that new patterns reach the generator unasked.
const sources = ["classifier", "challenger", "verifier", "reviser"].flatMap((dir) =>
  readdirSync(join(here, "../../src", dir)).map((f) => readFileSync(join(here, "../../src", dir, f), "utf8")),
);
const triggers = [...new Set(
  sources.flatMap((text) => [...text.matchAll(/\\b\(([^\n]*?)\)(?:\\b|\\s)/g)])
    .flatMap((m) => m[1].split("|"))
    .filter((w) => /^[a-zA-Z' ]+$/.test(w)),
)];
const plain = [
  "The API", "returns JSON", "deploys", "it", "a user", "guarantee", "guaranteed", "guarantees",
  "is simple because", "are  safe because", "is the best", "will the only", "if x then", "if then", "if  then", "if", "then",
  "99%", "99% of", "5%x", "3.5%a", "a5%b", "https://x.io", "http:", "_never", "always_", "never-ending",
  "café", "naïve", "日本語", "😀", "“must”", "ſo", "\"\"", "{a}", "$1", "$&",
];
const gaps = [" ", " ", " ", " ", " ", "  ", "\n", "\t", "\u00a0", "\ufeff", "\u0085", "\u2028", "\r\n", "-", ""];
const stops = [". ", ". ", ". ", "! ", "? ", ".", "...", ".\n", ".\u3000", ", ", ": "];
const flags = ["usedTools", "lowConfidence", "agentDisagreement", "highStakes", "hasStrictSchema",
  "requiresPersonaDurability", "userRequestedVerification"];

const cased = (w) => (chance(0.1) ? w.toUpperCase() : chance(0.2) ? w[0].toUpperCase() + w.slice(1) : w);
function sentence() {
  let s = "";
  for (let n = 1 + Math.floor(random() * 7); n > 0; n -= 1) s += cased(pick(chance(0.55) ? triggers : plain)) + pick(gaps);
  return s;
}
function draft() {
  const parts = Array.from({ length: Math.floor(random() * (chance(0.1) ? 25 : 5)) }, sentence);
  if (parts.length > 1 && chance(0.15)) parts.push(parts[0]);
  return (chance(0.1) ? pick(gaps) + pick(stops) : "") + parts.map((p) => p + pick(stops)).join("");
}
/** An absolute claim with an evidence word about 200 units away, where the verifier stops looking. */
function distantEvidence() {
  let filler = " ";
  const length = 185 + Math.floor(random() * 30);
  while (filler.length < length) filler += pick(["x", "é", "日", "😀", " "]);
  const [a, b] = chance(0.5) ? ["It never fails.", "tested"] : ["tested", "It never fails."];
  return `${a}${filler}. ${b}`;
}
/** About 500 units, where the classifier calls a draft long. That alone decides whether this one runs. */
function nearlyLong() {
  const text = "Fine. ".repeat(10) + "It never fails when tested. ";
  return text.padEnd(497 + Math.floor(random() * 8), "x");
}
function randomInput() {
  if (chance(0.01)) return { draft: nearlyLong() };
  if (chance(0.05)) return { draft: distantEvidence(), metadata: { requiresPersonaDurability: chance(0.5) } };
  const input = { draft: draft() };
  if (chance(0.8)) input.taskType = pick(["general", "reasoning", "persona", "policy", "schema", "support"]);
  if (chance(0.7)) input.metadata = Object.fromEntries(flags.filter(() => chance(0.25)).map((f) => [f, chance(0.8)]));
  if (chance(0.5)) input.maxRounds = Math.floor(random() * 5);
  if (chance(0.3)) input.rubric = Array.from({ length: 1 + Math.floor(random() * 3) }, () => sentence());
  return input;
}

const whole = (_, v) => (typeof v === "string" ? v.replace(/[\ud800-\udbff](?![\udc00-\udfff])/g, "") : v);
const bytes = (text, units) => Buffer.byteLength(text.slice(0, units));

/** Rewrites every offset in a TypeScript outcome from UTF-16 units to UTF-8 bytes. */
function toBytes(outcome, input) {
  let text = input.draft.trim();
  const keys = new Map();
  const span = (s, t) => ({ text: s.text, start: bytes(t, s.start), end: bytes(t, s.end) });
  const renamed = (key) => keys.get(key) ?? key;
  for (const round of outcome.rounds) {
    keys.clear();
    for (const c of round.challenges) {
      const target = span(c.target, text);
      c.id = c.id.replace(/\d+-\d+$/, `${target.start}-${target.end}`);
      const key = c.issueKey.replace(new RegExp(`:${c.target.start}$`), `:${target.start}`);
      keys.set(c.issueKey, key);
      c.issueKey = key;
      c.target = target;
    }
    if (!round.revision) continue;
    // Repairs apply in order, so each revised span is measured in the final text of the round.
    for (const change of round.revision.changes) {
      change.issueKey = renamed(change.issueKey);
      change.originalSpan = span(change.originalSpan, text);
      change.revisedSpan = span(change.revisedSpan, round.revision.output);
    }
    round.revision.unresolvable = round.revision.unresolvable.map(renamed);
    text = round.revision.output;
  }
  // Reasons repeat the verified keys, in round order.
  const verified = outcome.rounds.flatMap((r) => r.challenges.filter((_, i) => r.verifications[i].accepted));
  let next = 0;
  outcome.reasons = outcome.reasons.map((r) =>
    r.startsWith("Verified challenge [") ? r.replace(/^Verified challenge \[.*?\]/, () => `Verified challenge [${verified[next++].issueKey}]`) : r);
  return outcome;
}

const root = join(here, "../../.claude/skills/verify-arrc-loop/cases");
const fixed = readdirSync(root, { recursive: true }).filter((f) => f.endsWith(".json"))
  .map((f) => JSON.parse(readFileSync(join(root, f), "utf8")).input);
const inputs = [...fixed, ...Array.from({ length: count }, randomInput)];

const run = spawnSync("cargo", ["run", "--quiet", "--release", "--example", "batch"], {
  cwd: join(here, ".."),
  input: inputs.map((input) => JSON.stringify(input) + "\n").join(""),
  encoding: "utf8",
  maxBuffer: Infinity,
  stdio: ["pipe", "pipe", "inherit"],
});
if (run.status !== 0) throw new Error(`the Rust port stopped with status ${run.status}`);
const outcomes = run.stdout.trimEnd().split("\n");
if (outcomes.length !== inputs.length) throw new Error(`${outcomes.length} outcomes for ${inputs.length} inputs`);

const decisions = {};
let failures = 0;
inputs.forEach((input, i) => {
  const want = toBytes(JSON.parse(JSON.stringify(runARRC(input)), whole), input);
  const got = JSON.parse(outcomes[i]);
  decisions[want.decision] = (decisions[want.decision] ?? 0) + 1;
  if (isDeepStrictEqual(got, want)) return;
  failures += 1;
  if (failures <= 3) console.log(JSON.stringify({ input, want, got }, null, 1));
});
console.log(`${inputs.length - failures}/${inputs.length} outcomes agree; ${triggers.length} trigger phrases; decisions ${JSON.stringify(decisions)}`);
process.exit(failures === 0 ? 0 : 1);
