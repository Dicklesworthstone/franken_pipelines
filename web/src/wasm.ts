/**
 * `bun run wasm [engine|terminal]`: builds web/engine (the bridge to the repository's own Rust kernels) for
 * wasm32-unknown-unknown, shrinks it with wasm-opt and writes engine/dist/engine.wasm and engine/dist/terminal.wasm,
 * which are committed so that a site build needs no Rust.
 *
 * Cargo always goes through rch when it is installed. rch may build on a worker and copy the artefact back, so the
 * script checks that the module it reads is newer than the bridge's sources.
 */
import { existsSync, statSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

const web = resolve(import.meta.dir, "..");
const repo = resolve(web, "..");
const base = process.env.RCH_TARGET_BASE || process.env.TMPDIR || tmpdir();

async function sh(cmd: string[], env: Record<string, string> = {}) {
  console.log("$ " + cmd.join(" "));
  const code = await Bun.spawn(cmd, { cwd: repo, env: { ...process.env, ...env }, stdout: "inherit", stderr: "inherit" }).exited;
  if (code !== 0) throw Error(`${cmd[0]} exited with ${code}`);
}

const newest = Math.max(
  ...[...new Bun.Glob("{Cargo.toml,src/*.rs,taxonomy/*}").scanSync({ cwd: join(web, "engine"), absolute: true })].map((f) => statSync(f).mtimeMs),
);
const opt = Bun.which("wasm-opt") ?? "/opt/homebrew/bin/wasm-opt";
// rustc's own defaults for this target, named one by one so that wasm-opt adds nothing the input did not need.
const features = ["bulk-memory", "bulk-memory-opt", "multivalue", "mutable-globals", "nontrapping-float-to-int", "reference-types", "sign-ext"];
const kb = (n: number) => (n / 1024).toFixed(0) + " KB";

/** engine.wasm holds the figures' operations; terminal.wasm holds the command catalogue and loads with the terminal. */
async function module(name: "engine" | "terminal") {
  const target = join(base, `rch_target_fpline_web_${name}`);
  const built = join(target, "wasm32-unknown-unknown/release/fpline_web_engine.wasm");
  const out = join(web, `engine/dist/${name}.wasm`);
  if (!process.argv.includes("--no-build")) {
    const cargo = ["cargo", "build", "--release", "-j", "2", "--target", "wasm32-unknown-unknown", "--manifest-path", "web/engine/Cargo.toml"];
    if (name === "terminal") cargo.push("--features", "terminal");
    if (Bun.which("rch")) await sh(["rch", "exec", "--", "env", `CARGO_TARGET_DIR=${target}`, ...cargo]);
    else await sh(cargo, { CARGO_TARGET_DIR: target });
  }
  if (!existsSync(built)) throw Error(`${built} is missing: did rch copy it back?`);
  if (statSync(built).mtimeMs < newest) throw Error(`${built} is older than the bridge's sources`);
  await sh([opt, "-Oz", ...features.map((f) => `--enable-${f}`), "--strip-debug", "--strip-producers", built, "-o", out]);
  const bytes = await Bun.file(out).bytes();
  const imports = WebAssembly.Module.imports(new WebAssembly.Module(bytes));
  if (imports.length) throw Error(`${name}.wasm must import nothing, but imports ${JSON.stringify(imports)}`);
  console.log(`${name}.wasm: ${kb(statSync(built).size)} built, ${kb(bytes.length)} after wasm-opt, ${kb(Bun.gzipSync(bytes).length)} gzipped`);
}
const only = (["engine", "terminal"] as const).filter((name) => process.argv.includes(name));
for (const name of only.length ? only : (["engine", "terminal"] as const)) await module(name);
