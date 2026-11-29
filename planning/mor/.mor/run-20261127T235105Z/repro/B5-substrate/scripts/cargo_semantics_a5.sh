#!/bin/zsh
# Synthetic Cargo-resolution probe (auditor-A5). No compilation: `cargo metadata` only.
# Models frankensim's layout: a git repo whose crates/leaf has no deps and whose
# crates/exec has `path = "../../../rt"` (outside the repo), plus a consumer that
# takes them as git deps; and a path-consumer that mixes a path `rt 0.7.0` with a
# registry-style requirement to see whether two package ids appear.
set -u
BASE="$1"   # scratch root, e.g. .../scratchpad/mor_audit/cargo_probe
mkdir -p "$BASE"
export CARGO_HOME="$BASE/cargo_home"
export CARGO_TARGET_DIR="$BASE/target"
export CARGO_NET_GIT_FETCH_WITH_CLI=true
mkdir -p "$CARGO_HOME"

# --- sibling "rt" (stands in for asupersync 0.7.0), living beside the sim repo
mkdir -p "$BASE/rt/src"
print -r -- '[package]
name = "rt"
version = "0.7.0"
edition = "2021"' > "$BASE/rt/Cargo.toml"
print -r -- 'pub struct Cx;' > "$BASE/rt/src/lib.rs"

# --- the "sim" git repo
SIM="$BASE/sim"
mkdir -p "$SIM/crates/leaf/src" "$SIM/crates/exec/src"
print -r -- '[workspace]
resolver = "2"
members = ["crates/leaf", "crates/exec"]
[workspace.package]
version = "0.0.1"
edition = "2021"
[patch.crates-io]
rt = { path = "../rt" }' > "$SIM/Cargo.toml"
print -r -- '[package]
name = "leaf"
version.workspace = true
edition.workspace = true' > "$SIM/crates/leaf/Cargo.toml"
print -r -- 'pub fn f() {}' > "$SIM/crates/leaf/src/lib.rs"
print -r -- '[package]
name = "exec"
version.workspace = true
edition.workspace = true
[target.'"'"'cfg(not(target_arch = "wasm32"))'"'"'.dependencies]
rt = { path = "../../../rt" }' > "$SIM/crates/exec/Cargo.toml"
print -r -- 'pub fn g() {}' > "$SIM/crates/exec/src/lib.rs"
( cd "$SIM" && git init -q && git add -A && git -c user.email=probe@example.invalid -c user.name=probe commit -q -m probe )
REV=$(git -C "$SIM" rev-parse HEAD)

run_case() {
  local name="$1"; local deps="$2"
  local d="$BASE/consumer_$name"
  mkdir -p "$d/src"
  print -r -- "[package]
name = \"consumer_$name\"
version = \"0.1.0\"
edition = \"2021\"
[dependencies]
$deps" > "$d/Cargo.toml"
  print -r -- '' > "$d/src/lib.rs"
  echo "=== CASE $name"
  ( cd "$d" && cargo metadata --format-version 1 >"$d/meta.json" 2>"$d/err.txt"; echo "exit=$?" )
  tail -n 6 "$d/err.txt"
  if [ -s "$d/meta.json" ]; then
    python3 -I -c 'import json,sys; m=json.load(open(sys.argv[1])); print("packages:", sorted((p["name"], p["version"], (p.get("source") or "path")[:40]) for p in m["packages"]))' "$d/meta.json"
  fi
}

# (1) git dependency on the leaf only
run_case git_leaf "leaf = { git = \"file://$SIM\", rev = \"$REV\" }"
# (2) git dependency on the crate whose path dep leaves the repo
run_case git_exec "exec = { git = \"file://$SIM\", rev = \"$REV\" }"
