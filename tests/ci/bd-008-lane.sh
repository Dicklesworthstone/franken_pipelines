#!/usr/bin/env bash
set -euo pipefail

if [[ $# != 4 ]]; then
    echo 'Usage: bd-008-lane.sh TARGET MODE OPERATOR MODEL_FAMILY' >&2
    exit 2
fi
target=$1
mode=$2
operator=$3
model_family=$4
if [[ -z "$operator" || -z "$model_family" ]]; then
    echo 'BD-008 requires an explicit runner operator and model family' >&2
    exit 2
fi
case "$target/$mode" in
    x86_64-unknown-linux-gnu/debug) lane=L1 ;;
    x86_64-unknown-linux-gnu/release) lane=L2 ;;
    aarch64-apple-darwin/debug) lane=L3 ;;
    aarch64-apple-darwin/release) lane=L4 ;;
    *) echo "Unsupported lane: $target/$mode" >&2; exit 2 ;;
esac
case "$target/$(uname -s)/$(uname -m)" in
    x86_64-unknown-linux-gnu/Linux/x86_64|aarch64-apple-darwin/Darwin/arm64) ;;
    *) echo "BD-008 requires a native $target host" >&2; exit 1 ;;
esac

cd "$(dirname "$0")/../.." || exit 1
candidate=$(git rev-parse --verify HEAD)
# dsr's snapshot has the candidate's Git index, but its copy always leaves out
# .beads and *.log, tracked or not. Put back only those, only where missing.
# checkout-index never overwrites a file, and any other difference is refused.
if [[ -n ${DSR_TARGET_TRIPLE:-} ]]; then
    git ls-files --deleted -z -- .beads ':(glob)**/*.log' | git checkout-index -z --stdin
fi
checkout_status=$(git status --porcelain --untracked-files=all --ignore-submodules=none)
# Cargo reads checkout configuration even when Git ignores the file.
cargo_config_status=$(git status --porcelain --untracked-files=all --ignored -- .cargo)
if [[ -n "$checkout_status" || -n "$cargo_config_status" ]]; then
    echo 'BD-008 requires a clean checkout with no untracked build inputs' >&2
    exit 1
fi
# DSR stages a Git checkout. An inherited build selector must agree with this lane.
if [[ ${CARGO_BUILD_TARGET:-$target} != "$target" ]]; then
    echo "CARGO_BUILD_TARGET differs from the selected lane $target" >&2
    exit 1
fi
# The tests run python3 by name, and dsr's PATH on macOS finds Apple's Python 3.9.
if [[ "$target" == aarch64-apple-darwin ]]; then export PATH="/opt/homebrew/bin:$PATH"; fi
if ! python3 -c 'import sys; sys.exit(sys.version_info < (3, 11))'; then
    echo 'BD-008 requires python3 to be Python 3.11 or later' >&2
    exit 1
fi
export RUSTUP_TOOLCHAIN=nightly-2026-08-31
export BD004_REQUIRE_CARGO_DENY=1
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-target}
case "$CARGO_TARGET_DIR" in
    /*) ;;
    *) CARGO_TARGET_DIR="$PWD/$CARGO_TARGET_DIR" ;;
esac
cargo_flags=(--locked --target "$target")
if [[ "$mode" == release ]]; then cargo_flags+=(--release); fi
products="$CARGO_TARGET_DIR/$target/$mode"
mkdir -p target/bd-008-receipts
receipts=$(mktemp -d "$PWD/target/bd-008-receipts/$lane.XXXXXX")
echo "BD-008 $lane evidence: $receipts"
checks="$receipts/$lane-checks.kv"
printf '# BD-008 %s %s\n' "$lane" "$candidate" > "$checks"
ka_digest=
verdict=PASS
diagnostic=

# xtask has no dependencies and is the only binary built before roster admission.
# dsr gives the build a private CARGO_HOME without rustup in it, where a self-update fails.
# A private home also holds no git checkouts: cargo's own git indexes asupersync's 1 GB pack on one core.
export CARGO_NET_GIT_FETCH_WITH_CLI=true
rustup toolchain install "$RUSTUP_TOOLCHAIN" --no-self-update --profile minimal --component rustfmt,clippy --target "$target"
cargo build "${cargo_flags[@]}" -p xtask
XTASK_BIN="$products/xtask"
test -x "$XTASK_BIN"

run_check() {
    local name=$1
    shift
    echo "=== $name ==="
    if "$@"; then
        printf '%s=PASS\n' "$name" >> "$checks"
        return 0
    fi
    printf '%s=FAIL\n' "$name" >> "$checks"
    verdict=FAIL
    diagnostic="${diagnostic:+$diagnostic, }$name"
    return 1
}

roster_gate() {
    "$XTASK_BIN" check-roster docs/delivery/roster.toml --json &&
    "$XTASK_BIN" check-ci --check-runner --workspace . --roster docs/delivery/roster.toml \
        --runner-operator "$operator" --runner-model-family "$model_family" \
        --declared-covered true --require-listed --require-ci --json
}

install_pinned_cargo_deny() {
    local version=0.20.2 archive_target expected tarball actual
    case "$target" in
        x86_64-unknown-linux-gnu)
            archive_target=x86_64-unknown-linux-musl
            expected=9f12ed4c49936e09b48bf862b595cde2fe64fcbd9d74dfacac6131ca824c8d5f ;;
        aarch64-apple-darwin)
            archive_target=aarch64-apple-darwin
            expected=fe67d82a10d8597a3549364cb733a3f9cc1bfff9031b7ae46384a9f2a72090c3 ;;
    esac
    tarball="cargo-deny-$version-$archive_target"
    curl -fsSL --retry 3 --proto '=https' --tlsv1.2 \
        "https://github.com/EmbarkStudios/cargo-deny/releases/download/$version/$tarball.tar.gz" \
        -o "$receipts/$tarball.tar.gz" || return
    if command -v sha256sum >/dev/null 2>&1; then
        actual=$(sha256sum "$receipts/$tarball.tar.gz") || return
    else
        actual=$(shasum -a 256 "$receipts/$tarball.tar.gz") || return
    fi
    if [[ ${actual%% *} != "$expected" ]]; then
        echo 'Pinned cargo-deny archive SHA-256 mismatch' >&2
        return 1
    fi
    local bin_dir
    bin_dir=$(mktemp -d "$CARGO_TARGET_DIR/bd008-deny.XXXXXX") || return
    tar -xOzf "$receipts/$tarball.tar.gz" "$tarball/cargo-deny" > "$bin_dir/cargo-deny" || return
    chmod 0755 "$bin_dir/cargo-deny" || return
    export PATH="$bin_dir:$PATH"
    [[ $(cargo-deny --version) == "cargo-deny $version" ]]
}

profile_dir="$receipts/$lane-profile-gates"
profile_check() {
    local name=$1
    shift
    "$XTASK_BIN" "$name" "$@" --json | tee "$profile_dir/$name.json"
}

dependency_gate() {
    local profile_rc=0
    profile_check check-deps --live-profiles --require-m0-pair || profile_rc=$?
    "$XTASK_BIN" check-deps --require-m0-pair --json || return
    cargo-deny --locked --config deny.toml check advisories licenses bans sources || return
    return "$profile_rc"
}

workspace_checks() {
    mkdir -p "$profile_dir" || return
    run_check check-contract "$XTASK_BIN" check-contract --json || :
    run_check check-budgets "$XTASK_BIN" check-budgets --json || :
    run_check check-layers profile_check check-layers --live || :
    run_check check-scope profile_check check-scope --live || :
    run_check check-deps dependency_gate || :
    run_check check-stack-lock profile_check check-stack-lock --verify --live || :
    run_check check-cx "$XTASK_BIN" check-cx --json || :
    run_check check-names "$XTASK_BIN" check-names --json || :
    run_check check-lifts "$XTASK_BIN" check-lifts --json || :
    run_check check-flags "$XTASK_BIN" check-flags --live --json || :
    run_check check-claims "$XTASK_BIN" check-claims --json || :
    run_check check-ci "$XTASK_BIN" check-ci --verify-all --json || :
    run_check check-security "$XTASK_BIN" check-security --scaffold-receipt --root . --json || :
    [[ "$verdict" == PASS ]]
}

foundation_contract_tests() {
    # BD-980 exercises the installed CLI against this lane's own M0 daemon.
    # Do not inherit a daemon (or its expected digest) from the build host.
    local daemon="$products/fplined" pin
    cargo build "${cargo_flags[@]}" -p fpline-service --bin fplined --features m0,projection-fsqlite || return
    test -x "$daemon" || return
    pin=$(python3 -B -c 'import sys; sys.path.insert(0, "tests/e2e"); import testlog_v1 as tl; print(tl.blake3_file(sys.argv[1]))' "$daemon") || return
    FPLINED_BIN="$daemon" FPLINED_BIN_BLAKE3="$pin" \
    cargo test "${cargo_flags[@]}" --no-fail-fast \
        -p fpline-registry -p fpline-envelope -p fpline-claim -p fpline-authz \
        -p fpline-forecast -p fpline-verbs -p fpline-cli -p fpline-xbrl -p fpline-harvest \
        -p fpline-filing -p fpline-cos -p fpline-tariff -p fpline-regscreen -p fpline-ratebase \
        -p fpline-crosswalk -p fpline-coupon --features fpline-coupon/m0-ratebase
}

fuzz_compile_checks() {
    local package
    for package in formats xbrl filing harvest; do
        cargo check --locked --manifest-path "crates/fpline-$package/fuzz/Cargo.toml" --all-targets || return
    done
}

core_determinism_tests() {
    local evidence="$receipts/$lane-bd012"
    local trace="$evidence/ka-sub-12.txt" ordered="$evidence/ka-sub-12.bin"
    unset FPLINE_KA_SUB_12_OUTPUT
    FPLINE_BD012_DSR_CANDIDATE="$candidate" FPLINE_BD012_DSR_LANE="$lane" \
        FPLINE_BD012_EVIDENCE_DIR="$evidence" cargo test "${cargo_flags[@]}" -p fpline-core || return
    test -s "$evidence/summary.json" && test -s "$evidence/testlog.ndjson" || return 1
    printf '# BD-008 %s %s\n' "$lane" "$candidate" > "$trace" || return
    FPLINE_KA_SUB_12_OUTPUT="$ordered" cargo test "${cargo_flags[@]}" -p fpline-core --test e2e_bd_012 \
        -- --exact bd012_probe_ka_sub_12 --ignored --nocapture | tee -a "$trace" || return
    # Bind the ordered bytes themselves. xtask checks both digests against
    # the golden manifest, first probe and independent rerun transcript.
    test -s "$ordered" || return
    ka_digest=$(python3 -B -c 'import sys; sys.path.insert(0, "tests/e2e"); import testlog_v1 as tl; print(tl.blake3_file(sys.argv[1]))' "$ordered")
}

formats_tests() {
    local evidence="$receipts/$lane-formats"
    FPLINE_FORMATS_LANE_ID="$lane" FPLINE_FORMATS_MODE="$mode" FPLINE_FORMATS_TARGET="$target" \
        FPLINE_FORMATS_TOOLCHAIN="$RUSTUP_TOOLCHAIN" FPLINE_LANE_RECEIPT_OUT="$evidence/receipt.json" \
        FPLINE_TESTLOG_OUT="$evidence/testlog.ndjson" cargo test "${cargo_flags[@]}" \
        -p fpline-formats --test e2e_bd_013 -- --exact e2e_bd_013_formats_codec || return
    test -s "$evidence/receipt.json" && test -s "$evidence/testlog.ndjson" && test -s "$evidence/testlog-summary.json"
}

xtask_tests() {
    test "$BD004_REQUIRE_CARGO_DENY" = 1 && command -v cargo-deny >/dev/null 2>&1 &&
    cargo test "${cargo_flags[@]}" -p xtask --no-fail-fast
}

if run_check check-roster roster_gate &&
    run_check check-scaffold "$XTASK_BIN" check-scaffold --allow-populated-lock --target "$target" --json &&
    run_check cargo-deny-pin install_pinned_cargo_deny; then
    # One failure fails the lane. The rest still runs, so that one run shows all that is wrong.
    run_check foundation-contract-tests foundation_contract_tests || :
    workspace_checks || verdict=FAIL
    run_check workspace-clippy cargo clippy --locked --workspace --all-targets -- -D warnings || :
    run_check fuzz-compile fuzz_compile_checks || :
    run_check core-determinism-tests core_determinism_tests || :
    run_check formats-tests formats_tests || :
    run_check xtask-tests xtask_tests || :
fi

"$XTASK_BIN" check-ci --emit-receipt "$receipts/$lane.json" \
    --lane "$lane" --target "$target" --mode "$mode" --candidate-rev "$candidate" \
    --runner-operator "$operator" --runner-model-family "$model_family" \
    --declared-covered true --require-listed --evidence-class live_ci \
    --dsr-config "docs/delivery/bd-008-dsr-$mode.yaml" \
    --checks-file "$checks" --ka-sub-12-digest "$ka_digest" \
    --verdict "$verdict" --diagnostic "$diagnostic" --json
"$XTASK_BIN" check-ci --validate-receipt "$receipts/$lane.json" --json
test -s "$receipts/$lane.json"
[[ "$verdict" == PASS ]]

# DSR collects the companion archive beside the xtask binary. Fresh, per-lane
# evidence directories prevent a rerun from picking up an earlier artifact.
cp "$receipts/$lane.json" "$products/$lane.json"
tar -czf "$products/$lane-ci-receipts.tar.gz" -C "$receipts" \
    "$lane.json" "$lane-profile-gates" "$lane-bd012" "$lane-formats" "$lane-checks.kv"
