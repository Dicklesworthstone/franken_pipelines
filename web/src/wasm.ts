/**
 * `bun run wasm [engine|terminal|machines|flow]`: builds web/engine (the bridge to the repository's own Rust kernels),
 * web/machines (the moving machines, solved with FrankenSim) and web/flow (the national gas network, on FrankenSim's
 * sparse solver) for wasm32-unknown-unknown, shrinks them with wasm-opt and writes engine/dist/engine.wasm,
 * engine/dist/terminal.wasm, machines/dist/machines.wasm and flow/dist/flow.wasm, which are committed so that a site
 * build needs no Rust. The last two folders' frankensim.txt names the FrankenSim commit each was built from.
 *
 * Cargo always goes through rch when it is installed. rch may build on a worker and copy the artefact back, so the
 * script checks that the module it reads is newer than the bridge's sources.
 */
import { existsSync, mkdirSync, readFileSync, statSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { Engine, type Printed } from "./client/engine";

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
const enable = features.map((f) => `--enable-${f}`);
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

/** What machines.wasm offers the page. */
const MACHINES = ["memory", ...["names", "numbers", "open", "out", "room", "set", "shape", "step", "text", "text_len"].map((n) => `mc_${n}`)];
/**
 * Cuts machines.wasm loose from the browser. FrankenSim's executor links wasm-bindgen's glue, whose own tool would tidy
 * it away; the machines never use it. So only the page's own calls are kept, with what they need. One shim stays in the
 * table, for a callback from the browser that nothing here makes, and the three calls inside it become traps. Any other
 * import still needed is left in, and refused below.
 */
async function alone(built: string) {
  const at = (name: string) => join(base, `rch_target_fpline_web_machines/${name}`);
  await Bun.write(
    at("glue.wat"),
    `(module
  (func (export "__wbg___wbindgen_throw_4c88d8bf264fd984") (param i32 i32) unreachable)
  (func (export "__wbindgen_object_drop_ref") (param i32) unreachable))`,
  );
  await Bun.write(at("table.wat"), `(module (func (export "__wbindgen_externref_statics_end") (result i32) unreachable))`);
  await sh([join(dirname(opt), "wasm-merge"), ...enable, built, "machines", at("glue.wat"), "__wbindgen_placeholder__", at("table.wat"), "__wbindgen_externref_xform__", "-o", at("merged.wasm")]);
  await Bun.write(at("keep.json"), JSON.stringify([{ name: "page", root: true, reaches: MACHINES }, ...MACHINES.map((name) => ({ name, export: name }))]));
  await sh([join(dirname(opt), "wasm-metadce"), ...enable, at("merged.wasm"), "--quiet", "--graph-file", at("keep.json"), "-o", at("alone.wasm")]);
  return at("alone.wasm");
}

/** Starts the terminal and holds it to the catalog on disk. One was built that compiled well and then refused to start. */
async function lists(bytes: ArrayBuffer) {
  const { verbs } = (await Engine.fromBytes(bytes)).call<Printed>("fpline").body as { verbs: unknown[] };
  const listed = readFileSync(join(repo, "crates/fpline-cli/catalog/verbs.toml"), "utf8").match(/^\[\[verbs\]\]$/gm)?.length;
  if (verbs.length !== listed) throw Error(`terminal.wasm lists ${verbs.length} commands and the catalog ${listed}`);
}

/**
 * engine.wasm holds the figures' operations; terminal.wasm holds the command catalogue and loads with the terminal;
 * machines.wasm holds the machines and loads with the first scene; flow.wasm solves the gas network for the map.
 */
async function module(name: "engine" | "terminal" | "machines" | "flow") {
  const crate = name === "terminal" ? "engine" : name;
  const home = join(web, crate);
  const target = join(base, `rch_target_fpline_web_${name}`);
  const built = join(target, `wasm32-unknown-unknown/release/fpline_web_${crate}.wasm`);
  const out = join(web, `${crate}/dist/${name}.wasm`);
  const source = crate === "engine" ? "" : frankensim();
  if (!process.argv.includes("--no-build")) {
    const cargo = ["cargo", "build", "--release", "-j", "1", "--target", "wasm32-unknown-unknown", "--manifest-path", join(home, "Cargo.toml")];
    if (name === "terminal") cargo.push("--features", "terminal");
    // The machines and the network from their own folders, for their .rch/config.toml. The engine from the repository's: it reads files of
    // crates it does not depend on, and rch sends a worker those only when the whole repository is the project.
    if (Bun.which("rch")) await sh(["rch", "exec", "--", "env", `CARGO_TARGET_DIR=${target}`, ...cargo], {}, crate === "engine" ? repo : home);
    else await sh(cargo, { CARGO_TARGET_DIR: target }, home);
  }
  if (!existsSync(built)) throw Error(`${built} is missing: did rch copy it back?`);
  if (statSync(built).mtimeMs < newest(crate)) throw Error(`${built} is older than its sources`);
  // A worker once built the terminal from last night's copy of the command list, and nothing said so.
  if (name === "terminal" && !readFileSync(built).includes(readFileSync(join(repo, "crates/fpline-cli/catalog/verbs.toml")))) throw Error(`${built} holds another version of the command catalog than crates/fpline-cli`);
  const small = join(target, `${name}.wasm`);
  await sh([opt, "-Oz", ...enable, "--strip-debug", "--strip-producers", crate === "machines" ? await alone(built) : built, "-o", small]);
  const bytes = await Bun.file(small).bytes();
  const imports = WebAssembly.Module.imports(new WebAssembly.Module(bytes));
  if (imports.length) throw Error(`${name}.wasm must import nothing, but imports ${JSON.stringify(imports)}`);
  if (name === "terminal") await lists(bytes.buffer);
  mkdirSync(join(web, crate, "dist"), { recursive: true });
  await Bun.write(out, bytes);
  if (source) await Bun.write(join(web, crate, "dist/frankensim.txt"), source + "\n");
  console.log(`${name}.wasm: ${kb(statSync(built).size)} built, ${kb(bytes.length)} after wasm-opt, ${kb(Bun.gzipSync(bytes).length)} gzipped`);
}
const all = ["engine", "terminal", "machines", "flow"] as const;
const only = all.filter((name) => process.argv.includes(name));
for (const name of only.length ? only : all) await module(name);
