/**
 * `bun run wasm`: builds web/engine (the bridge to the repository's own Rust kernels) for wasm32-unknown-unknown,
 * shrinks it with wasm-opt and writes engine/dist/engine.wasm, which is committed so that a site build needs no Rust.
 *
 * Cargo always goes through rch when it is installed. rch may build on a worker and copy the artefact back, so the
 * script checks that the module it reads is newer than the bridge's sources.
 */
import { existsSync, statSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

const web = resolve(import.meta.dir, "..");
const repo = resolve(web, "..");
const out = join(web, "engine/dist/engine.wasm");
const target = join(process.env.RCH_TARGET_BASE || process.env.TMPDIR || tmpdir(), "rch_target_fpline_web_engine");
const built = join(target, "wasm32-unknown-unknown/release/fpline_web_engine.wasm");

async function sh(cmd: string[], env: Record<string, string> = {}) {
  console.log("$ " + cmd.join(" "));
  const code = await Bun.spawn(cmd, { cwd: repo, env: { ...process.env, ...env }, stdout: "inherit", stderr: "inherit" }).exited;
  if (code !== 0) throw Error(`${cmd[0]} exited with ${code}`);
}

if (!process.argv.includes("--no-build")) {
  const cargo = ["cargo", "build", "--release", "-j", "2", "--target", "wasm32-unknown-unknown", "--manifest-path", "web/engine/Cargo.toml"];
  if (Bun.which("rch")) await sh(["rch", "exec", "--", "env", `CARGO_TARGET_DIR=${target}`, ...cargo]);
  else await sh(cargo, { CARGO_TARGET_DIR: target });
}
if (!existsSync(built)) throw Error(`${built} is missing: did rch copy it back?`);
const newest = Math.max(
  ...[...new Bun.Glob("{Cargo.toml,src/*.rs}").scanSync({ cwd: join(web, "engine"), absolute: true })].map((f) => statSync(f).mtimeMs),
);
if (statSync(built).mtimeMs < newest) throw Error(`${built} is older than the bridge's sources`);

const opt = Bun.which("wasm-opt") ?? "/opt/homebrew/bin/wasm-opt";
// rustc's own defaults for this target, named one by one so that wasm-opt adds nothing the input did not need.
const features = ["bulk-memory", "bulk-memory-opt", "multivalue", "mutable-globals", "nontrapping-float-to-int", "reference-types", "sign-ext"];
await sh([opt, "-Oz", ...features.map((f) => `--enable-${f}`), "--strip-debug", "--strip-producers", built, "-o", out]);

const bytes = await Bun.file(out).bytes();
const imports = WebAssembly.Module.imports(new WebAssembly.Module(bytes));
if (imports.length) throw Error("the engine must import nothing, but imports " + JSON.stringify(imports));
const kb = (n: number) => (n / 1024).toFixed(0) + " KB";
console.log(`engine.wasm: ${kb(statSync(built).size)} built, ${kb(bytes.length)} after wasm-opt, ${kb(Bun.gzipSync(bytes).length)} gzipped`);
