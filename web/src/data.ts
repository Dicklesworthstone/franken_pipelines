/** Counts and records read from the repository when the site is built, so the page cannot drift from it. */
import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { plain } from "./wording";

const repo = resolve(import.meta.dir, "../..");
const text = (path: string) => readFileSync(join(repo, path), "utf8");
const toml = <T>(path: string) => Bun.TOML.parse(text(path)) as T;

export interface Refusal {
  code: number;
  name: string;
  meaning: string;
  exit: number;
  family: string;
}
export const refusals = toml<{ refusal: Refusal[] }>("registries/refusals.toml").refusal.map((r) => ({ ...r, meaning: plain(r.meaning) }));
export const questions = toml<{
  question: { id: string; reader: string; question: string; milestone: string; status: string; recipe: (string | { verb: string })[]; expected_refusals: (number | string)[] }[];
}>("registries/questions.toml").question.map((q) => ({
  id: q.id,
  reader: q.reader,
  question: q.question,
  milestone: q.milestone,
  runs: q.status === "active",
  steps: [...new Set(q.recipe.map((r) => (typeof r === "string" ? r : r.verb)))],
  refuses: q.expected_refusals.map(Number),
}));
/* ---------- Crates ---------- */

const members = toml<{ workspace: { members: string[] } }>("Cargo.toml").workspace.members.filter((m) => m.startsWith("crates/"));
const planned = toml<{ crate: { crate: string; layer: string }[] }>("registries/budgets.toml").crate;
export interface Crate {
  name: string;
  layer: string;
  lines: number;
  tests: number;
  uses: string[];
}
/** Lines matching a pattern in a crate's Rust files at the last commit, so work in progress is not counted. */
function matching(pattern: string) {
  const files = Bun.spawnSync(["git", "grep", "-cE", pattern, "HEAD", "--", "*.rs"], { cwd: repo }).stdout.toString().trim().split("\n");
  return (path: string) => files.filter((f) => f.startsWith(`HEAD:${path}/`)).reduce((n, f) => n + Number(f.slice(f.lastIndexOf(":") + 1)), 0);
}
const [linesIn, testsIn] = [matching("^"), matching("#\\[([A-Za-z0-9_]+::)?test\\]")];
const layerOf = new Map(planned.map((p) => [p.crate, p.layer]));
export const crates: Crate[] = members.map((path) => {
  const manifest = toml<{ package: { name: string }; dependencies?: Record<string, unknown> }>(`${path}/Cargo.toml`);
  const [lines, tests] = [linesIn(path), testsIn(path)];
  if (!lines) throw Error(`No Rust found in ${path} at the last commit`);
  return {
    name: manifest.package.name,
    layer: layerOf.get(manifest.package.name) ?? "K",
    lines,
    tests,
    uses: Object.keys(manifest.dependencies ?? {}).filter((d) => d.startsWith("fpline-")),
  };
});
export const plannedCrates = planned.length;
export const totals = { lines: crates.reduce((n, c) => n + c.lines, 0), tests: crates.reduce((n, c) => n + c.tests, 0) };

/* ---------- Response fixtures ---------- */

const golden = (name: string) => JSON.parse(text(`fixtures/golden/envelope/v1/${name}.ndjson`).trim().split("\n").at(-1)!);
export const envelopes = { result: golden("result"), refusal: golden("refusal"), plan: golden("plan_example") };

/** The last commit to the engine or its registries, which is what the counts describe. */
const log = Bun.spawnSync(["git", "log", "-1", "--format=%h %cs", "--", "crates", "registries"], { cwd: repo }).stdout.toString().trim().split(" ");
export const revision = { hash: log[0] ?? "", date: log[1] ?? "" };

for (const [name, list] of Object.entries({ refusals, questions, crates })) {
  if (!list?.length) throw Error(`The repository has no ${name}: has its registry moved?`);
}
