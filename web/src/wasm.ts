/**
 * `bun run wasm [engine|terminal|machines]`: builds web/engine (the bridge to the repository's own Rust kernels) and
 * web/machines (the moving machines, solved with FrankenSim) for wasm32-unknown-unknown, shrinks them with wasm-opt and
 * writes engine/dist/engine.wasm, engine/dist/terminal.wasm and machines/dist/machines.wasm, which are committed so that
 * a site build needs no Rust. machines/dist/frankensim.txt names the FrankenSim commit that machines.wasm was built from.
 *
 * Cargo always goes through rch when it is installed. rch may build on a worker and copy the artefact back, so the
 * script checks that the module it reads is newer than the bridge's sources.
 */
import { existsSync, mkdirSync, statSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

const web = resolve(import.meta.dir, "..");
const repo = resolve(web, "..");
const base = process.env.RCH_TARGET_BASE || process.env.TMPDIR || tmpdir();

async function sh(cmd: string[], env: Record<string, string> = {}, cwd = repo) {
  console.log("$ " + cmd.join(" "));
  const code = await Bun.spawn(cmd, { cwd, env: { ...process.env, ...env }, stdout: "inherit", stderr: "inherit" }).exited;
  if (code !== 0) throw Error(`${cmd[0]} exited with ${code}`);
}

const newest = (crate: string) =>
  Math.max(...[...new Bun.Glob("{Cargo.toml,src/*.rs,taxonomy/*}").scanSync({ cwd: join(web, crate), absolute: true })].map((f) => statSync(f).mtimeMs));
const opt = Bun.which("wasm-opt") ?? "/opt/homebrew/bin/wasm-opt";
// rustc's own defaults for this target, named one by one so that wasm-opt adds nothing the input did not need.
const features = ["bulk-memory", "bulk-memory-opt", "multivalue", "mutable-globals", "nontrapping-float-to-int", "reference-types", "sign-ext"];
const kb = (n: number) => (n / 1024).toFixed(0) + " KB";

/** The FrankenSim checkout next to this repository, with a mark if it holds uncommitted work. */
function frankensim() {
  const git = (...args: string[]) => {
    const run = Bun.spawnSync(["git", "-C", join(repo, "../frankensim"), ...args]);
    if (run.exitCode !== 0) throw Error(`git ${args[0]} failed in ../frankensim`);
    return run.stdout.toString().trim();
  };
  return git("rev-parse", "HEAD") + (git("status", "--porcelain", "--untracked-files=no", "--", "crates") ? " with uncommitted changes" : "");
}

/**
 * engine.wasm holds the figures' operations; terminal.wasm holds the command catalogue and loads with the terminal;
 * machines.wasm holds the machines and loads with the first scene.
 */
async function module(name: "engine" | "terminal" | "machines") {
  const crate = name === "machines" ? "machines" : "engine";
  const home = join(web, crate);
  const target = join(base, `rch_target_fpline_web_${name}`);
  const built = join(target, `wasm32-unknown-unknown/release/fpline_web_${crate}.wasm`);
  const out = join(web, `${crate}/dist/${name}.wasm`);
  const source = crate === "machines" ? frankensim() : "";
  if (!process.argv.includes("--no-build")) {
    const cargo = ["cargo", "build", "--release", "-j", "1", "--target", "wasm32-unknown-unknown", "--manifest-path", join(home, "Cargo.toml")];
    // From the crate's own folder, so that its .rch/config.toml holds for it and for nothing else here.
    if (name === "terminal") cargo.push("--features", "terminal");
    if (Bun.which("rch")) await sh(["rch", "exec", "--", "env", `CARGO_TARGET_DIR=${target}`, ...cargo], {}, home);
    else await sh(cargo, { CARGO_TARGET_DIR: target }, home);
  }
  if (!existsSync(built)) throw Error(`${built} is missing: did rch copy it back?`);
  if (statSync(built).mtimeMs < newest(crate)) throw Error(`${built} is older than its sources`);
  mkdirSync(join(web, crate, "dist"), { recursive: true });
  await sh([opt, "-Oz", ...features.map((f) => `--enable-${f}`), "--strip-debug", "--strip-producers", built, "-o", out]);
  const bytes = await Bun.file(out).bytes();
  const imports = WebAssembly.Module.imports(new WebAssembly.Module(bytes));
  if (imports.length) throw Error(`${name}.wasm must import nothing, but imports ${JSON.stringify(imports)}`);
  if (source) await Bun.write(join(web, crate, "dist/frankensim.txt"), source + "\n");
  console.log(`${name}.wasm: ${kb(statSync(built).size)} built, ${kb(bytes.length)} after wasm-opt, ${kb(Bun.gzipSync(bytes).length)} gzipped`);
}
const all = ["engine", "terminal", "machines"] as const;
const only = all.filter((name) => process.argv.includes(name));
for (const name of only.length ? only : all) await module(name);
