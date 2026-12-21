/** Counts and records read from the repository when the site is built, so the page cannot drift from it. */
import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";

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
export const refusals = toml<{ refusal: Refusal[] }>("registries/refusals.toml").refusal;
export const flags = toml<{ flag: { flag: string; refuses_to_claim: string; accountable_human: string }[] }>("registries/flags.toml").flag;
export const questions = toml<{ question: { id: string; reader: string; question: string; milestone: string; status: string }[] }>(
  "registries/questions.toml",
).question;
export const sources = toml<{ sources: { publisher: string }[] }>("registries/sources.toml").sources;
export const crates = toml<{ workspace: { members: string[] } }>("Cargo.toml").workspace.members.filter((m) => m.startsWith("crates/"));

const golden = (name: string) => JSON.parse(text(`fixtures/golden/envelope/v1/${name}.ndjson`).trim().split("\n").at(-1)!);
export const envelopes = { result: golden("result"), refusal: golden("refusal"), plan: golden("plan_example") };

for (const [name, list] of Object.entries({ refusals, flags, questions, sources, crates })) {
  if (!list?.length) throw Error(`The repository has no ${name}: has its registry moved?`);
}
