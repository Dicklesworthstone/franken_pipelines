#!/usr/bin/env bash
# BD-313 (`IW-06` / `GATE-SEC-TEXT-01` precursor): Offline real-parser E2E verification
# for M1 regulatory and filing `UntrustedText` parser-exit wiring, dual provenance,
# fail-closed quarantine/CEII/lane/firewall refusals, zero confidential span logging,
# and `BD-182` adapter coverage manifest emission.
#
# Never runs `cargo build` when BD313_PROBE_BIN is provided (e.g. from
# `crates/fpline-filing/tests/e2e_bd_313_untrusted_ingest.rs`).
set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)"
REPO_ROOT="$(cd -- "${SCRIPT_DIR}/../.." && pwd -P)"

OUT_LOG="${1:-${FPLINE_TESTLOG_OUT:-}}"
TMP_LOG=""
if [[ -z "${OUT_LOG}" ]]; then
  TMP_LOG="$(mktemp "${TMPDIR:-/tmp}/.bd313_untrusted_ingest.XXXXXX")"
  OUT_LOG="${TMP_LOG}"
fi

MANIFEST_OUT="${FPLINE_BD182_MANIFEST_OUT:-}"
TMP_MANIFEST=""
if [[ -z "${MANIFEST_OUT}" ]]; then
  TMP_MANIFEST="$(mktemp "${TMPDIR:-/tmp}/.bd182_adapter_manifest.XXXXXX")"
  MANIFEST_OUT="${TMP_MANIFEST}"
fi

PROBE_BIN="${BD313_PROBE_BIN:-}"
if [[ -z "${PROBE_BIN}" ]]; then
  echo "error: BD313_PROBE_BIN must be set to the compiled e2e_bd_313_untrusted_ingest test binary (no local cargo build)" >&2
  exit 2
fi
if [[ ! -x "${PROBE_BIN}" ]]; then
  echo "error: BD313_PROBE_BIN is not executable: ${PROBE_BIN}" >&2
  exit 2
fi

cleanup() {
  local rc="$?"
  # Preserve TMP_LOG on failure so diagnostics are never discarded.
  if [[ "${rc}" -eq 0 && -n "${TMP_LOG}" ]]; then
    rm -f -- "${TMP_LOG}"
  fi
  if [[ "${rc}" -eq 0 && -n "${TMP_MANIFEST}" ]]; then
    rm -f -- "${TMP_MANIFEST}"
  fi
}
trap cleanup EXIT

PYTHONPATH="${SCRIPT_DIR}${PYTHONPATH:+:${PYTHONPATH}}" \
  python3 "${SCRIPT_DIR}/ingest_untrusted_text_round_trip.py" \
  "${REPO_ROOT}" "${OUT_LOG}" "${PROBE_BIN}" "${MANIFEST_OUT}"
