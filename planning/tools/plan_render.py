#!/usr/bin/env python3
"""plan_render.py: deterministic narrow pre-freeze registry-table renderer (BD-385; §0.7 rule 7).

Stdlib-only Python 3 tool owned by BD-009 and implemented by BD-385.
Renders and checks canonical Markdown tables bounded by exact markers:
    <!-- generated: <registry> <filter> -->
    ...
    <!-- end generated -->

Supported registry families:
    flags     - §6.5 hard-false flags (D-02)
    refusals  - §7.6 refusal codes and tombstones (IW-01)
    gates     - §52.3 gate register and filtered stage/section views (IW-07, C-32)
    open      - §54.2-§54.4 OPEN register, owner/lead queues, and section views (IW-11, L10-02)

Usage:
    plan_render.py check  --manifest PATH [--root DIR] [--dest-root DIR] [--json]
    plan_render.py render --manifest PATH [--root DIR] [--dest-root DIR] [--out-dir DIR] [--json]
    plan_render.py --self-test [--root DIR] [--json]

Exit codes:
    0  clean pass (check, render, or self-test succeeded with zero diagnostics)
    1  one or more structured renderer diagnostics detected
    2  usage, I/O, or malformed input error
"""

from __future__ import annotations

import argparse
import copy
import json
import pathlib
import posixpath
import random
import re
import shutil
import struct
import sys
import tempfile
import tomllib
from dataclasses import dataclass
from typing import Any

MANIFEST_SCHEMA = "fpline.plan_render_manifest/1"
RENDERER_VERSION = "1"
VALID_SOURCE_MODES = frozenset({"fixture", "authored"})
VALID_REGISTRIES = frozenset({"flags", "refusals", "gates", "open"})
VALID_MILESTONES = frozenset({"M0", "M1", "M2", "M3", "M4", "M5", "M6"})
VALID_REFUSAL_FAMILIES = frozenset({"1xx", "2xx", "3xx", "4xx", "5xx", "6xx", "7xx"})
VALID_GATE_KINDS = frozenset({"K", "P", "R", "F", "D"})
VALID_OPEN_QUEUES = frozenset({"owner", "lead", "section"})

OPEN_MARKER_RE = re.compile(r"^<!--\s*generated:\s*([a-z]+)\s+(\S+)\s*-->$")
LOOSE_OPEN_RE = re.compile(r"^<!--\s*generated:.*-->$")
CLOSE_MARKER_RE = re.compile(r"^<!--\s*end\s+generated\s*-->$")
OPEN_FENCE_RE = re.compile(r"^ {0,3}(`{3,}|~{3,})(.*)$")
HEADING_SECTION_RE = re.compile(r"^#{1,6}\s+(?:§)?(\d+(?:\.\d+)*)\b")
SECTION_TOKEN_RE = re.compile(r"^§(\d+(?:\.\d+)*)$")
BLAKE3_RE = re.compile(r"^blake3:[0-9a-f]{64}$")


def _norm_rel_path(raw: str) -> str:
    """Normalize a repo-relative POSIX path (collapsing `./`, `//`, and `a/../b`)."""
    cleaned = raw.replace("\\", "/").strip()
    if not cleaned:
        return ""
    return posixpath.normpath(cleaned)


def _is_valid_rel_path(norm: str) -> bool:
    return bool(norm) and norm != "." and not norm.startswith("..") and not posixpath.isabs(norm)

HERE = pathlib.Path(__file__).resolve().parent
DEFAULT_REPO_ROOT = HERE.parent.parent
DEFAULT_MANIFEST = HERE / "plan_render_manifest.json"
FIXTURE_DOC_ROOT = "data/fixtures/bd-385/docs"
# The pre-freeze roster is independent of both manifest view arrays. Paths here
# are relative to FIXTURE_DOC_ROOT. Authored registry views have their own roster.
FIXTURE_VIEW_ROSTER = {
    "flags.sec_6_5": ("sec_06_flags.md", "§6.5", "flags", "all"),
    "refusals.sec_7_6_live": ("sec_07_refusals.md", "§7.6", "refusals", "live"),
    "refusals.sec_7_6_tombstones": ("sec_07_refusals.md", "§7.6", "refusals", "tombstones"),
    "gates.sec_52_3_all": ("sec_52_gates.md", "§52.3", "gates", "all"),
    "gates.sec_52_3_stage_m0": ("sec_52_gates.md", "§52.3.1", "gates", "stage:M0"),
    "gates.sec_6_13": ("sec_06_combined_views.md", "§6.13", "gates", "section:§6"),
    "open.sec_54_2_owner": ("sec_54_open.md", "§54.2", "open", "queue:owner"),
    "open.sec_54_4_all": ("sec_54_open.md", "§54.4", "open", "all"),
    "open.sec_6_14": ("sec_06_combined_views.md", "§6.14", "open", "section:§6"),
}

# ---------------------------------------------------------------------------
# Standalone pure-Python BLAKE3 (standard unkeyed 32-byte digest)
# ---------------------------------------------------------------------------

_B3_IV = [
    0x6A09E667, 0xBB67AE85, 0x3C6EF372, 0xA54FF53A,
    0x510E527F, 0x9B05688C, 0x1F83D9AB, 0x5BE0CD19,
]
_B3_PERM = [2, 6, 3, 10, 7, 0, 4, 13, 1, 11, 12, 5, 9, 14, 15, 8]
_M32 = 0xFFFFFFFF


def _rotr(x: int, n: int) -> int:
    return ((x >> n) | (x << (32 - n))) & _M32


def _g(st: list[int], a: int, b: int, c: int, d: int, mx: int, my: int) -> None:
    st[a] = (st[a] + st[b] + mx) & _M32
    st[d] = _rotr(st[d] ^ st[a], 16)
    st[c] = (st[c] + st[d]) & _M32
    st[b] = _rotr(st[b] ^ st[c], 12)
    st[a] = (st[a] + st[b] + my) & _M32
    st[d] = _rotr(st[d] ^ st[a], 8)
    st[c] = (st[c] + st[d]) & _M32
    st[b] = _rotr(st[b] ^ st[c], 7)


def _compress(
    cv: list[int], block_words: list[int], counter: int, block_len: int, flags: int
) -> list[int]:
    st = list(cv) + _B3_IV[:4] + [counter & _M32, (counter >> 32) & _M32, block_len, flags]
    m = list(block_words)
    for r in range(7):
        _g(st, 0, 4, 8, 12, m[0], m[1])
        _g(st, 1, 5, 9, 13, m[2], m[3])
        _g(st, 2, 6, 10, 14, m[4], m[5])
        _g(st, 3, 7, 11, 15, m[6], m[7])
        _g(st, 0, 5, 10, 15, m[8], m[9])
        _g(st, 1, 6, 11, 12, m[10], m[11])
        _g(st, 2, 7, 8, 13, m[12], m[13])
        _g(st, 3, 4, 9, 14, m[14], m[15])
        if r < 6:
            m = [m[i] for i in _B3_PERM]
    for i in range(8):
        st[i] ^= st[i + 8]
        st[i + 8] ^= cv[i]
    return st


def _chunk_output(data: bytes, chunk_counter: int) -> tuple[list[int], list[int], int, int, int]:
    cv = list(_B3_IV)
    blocks_compressed = 0
    pos = 0
    n = len(data)
    while n - pos > 64:
        blk = data[pos : pos + 64]
        fl = 1 if blocks_compressed == 0 else 0
        cv = _compress(cv, list(struct.unpack("<16I", blk)), chunk_counter, 64, fl)[:8]
        blocks_compressed += 1
        pos += 64
    rem = data[pos:]
    blk = rem + b"\x00" * (64 - len(rem))
    fl = (1 if blocks_compressed == 0 else 0) | 2
    return cv, list(struct.unpack("<16I", blk)), chunk_counter, len(rem), fl


def blake3_hex(data: bytes) -> str:
    cv_stack: list[list[int]] = []
    chunks = max(1, (len(data) + 1023) // 1024)
    for idx in range(chunks - 1):
        chunk = data[idx * 1024 : (idx + 1) * 1024]
        ocv, obw, octr, olen, ofl = _chunk_output(chunk, idx)
        new_cv = _compress(ocv, obw, octr, olen, ofl)[:8]
        total = idx + 1
        while (total & 1) == 0:
            left_cv = cv_stack.pop()
            new_cv = _compress(list(_B3_IV), left_cv + new_cv, 0, 64, 4)[:8]
            total >>= 1
        cv_stack.append(new_cv)
    last_idx = chunks - 1
    last_chunk = data[last_idx * 1024 :] if data else b""
    ocv, obw, octr, olen, ofl = _chunk_output(last_chunk, last_idx)
    while cv_stack:
        right_cv = _compress(ocv, obw, octr, olen, ofl)[:8]
        left_cv = cv_stack.pop()
        ocv, obw, octr, olen, ofl = list(_B3_IV), left_cv + right_cv, 0, 64, 4
    root_words = _compress(ocv, obw, octr, olen, ofl | 8)[:8]
    return struct.pack("<8I", *root_words).hex()


def blake3_bytes(data: bytes) -> str:
    return "blake3:" + blake3_hex(data)


def blake3_file(path: pathlib.Path) -> str:
    return blake3_bytes(path.read_bytes())


def canonical_json(obj: Any) -> str:
    return json.dumps(obj, ensure_ascii=False, sort_keys=True, separators=(",", ":"))


# ---------------------------------------------------------------------------
# Diagnostics and data structures
# ---------------------------------------------------------------------------


@dataclass
class Diagnostic:
    id: str
    destination: str | None
    section: str | None
    registry: str | None
    filter: str | None
    detail: str
    line: int | None = None
    first_divergent_row: int | None = None
    row_id: str | None = None
    expected_line: str | None = None
    observed_line: str | None = None

    def to_dict(self) -> dict[str, Any]:
        d: dict[str, Any] = {
            "id": self.id,
            "destination": self.destination,
            "section": self.section,
            "registry": self.registry,
            "filter": self.filter,
            "detail": self.detail,
        }
        if self.line is not None:
            d["line"] = self.line
        if self.first_divergent_row is not None:
            d["first_divergent_row"] = self.first_divergent_row
        if self.row_id is not None:
            d["row_id"] = self.row_id
        if self.expected_line is not None:
            d["expected_line"] = self.expected_line
        if self.observed_line is not None:
            d["observed_line"] = self.observed_line
        return d


@dataclass
class MarkerSpan:
    registry: str
    filter: str
    open_line: int       # 1-based line of `<!-- generated: ... -->`
    close_line: int      # 1-based line of `<!-- end generated -->`
    body_lines: list[str]
    active_section: str | None

    @property
    def body_bytes(self) -> bytes:
        if not self.body_lines:
            return b""
        return ("\n".join(self.body_lines) + "\n").encode("utf-8")


# ---------------------------------------------------------------------------
# Markdown marker & section parser
# ---------------------------------------------------------------------------


def parse_markdown_spans(
    text: str, dest_label: str
) -> tuple[list[MarkerSpan], list[Diagnostic]]:
    """Parse exact `<!-- generated: <registry> <filter> -->` .. `<!-- end generated -->` spans."""
    if "\r" in text:
        return [], [
            Diagnostic(
                id="NON_LF_LINE_ENDINGS",
                destination=dest_label,
                section=None,
                registry=None,
                filter=None,
                detail="destination file must use LF line endings only",
            )
        ]
    lines = text.split("\n")
    # Trailing newline yields empty element at end; ignore that sentinel when scanning lines
    if lines and lines[-1] == "":
        lines = lines[:-1]

    spans: list[MarkerSpan] = []
    diags: list[Diagnostic] = []
    fence_state: tuple[str, int] | None = None
    active_section: str | None = None
    open_state: tuple[str, str, int, str | None, list[str]] | None = None

    for idx, line in enumerate(lines):
        lineno = idx + 1
        if fence_state is None:
            fm = OPEN_FENCE_RE.match(line)
            if fm:
                marker, info = fm.group(1), fm.group(2)
                # CommonMark: backtick fence info strings may not contain backticks.
                if marker[0] == "~" or "`" not in info:
                    fence_state = (marker[0], len(marker))
                    if open_state is not None:
                        open_state[4].append(line)
                    continue
        else:
            fchar, flen = fence_state
            if re.match(rf"^ {{0,3}}{re.escape(fchar)}{{{flen},}}[ \t]*$", line):
                fence_state = None
            if open_state is not None:
                open_state[4].append(line)
            continue
        if fence_state is None:
            stripped = line.strip()
            hm = HEADING_SECTION_RE.match(line)
            if hm and open_state is None:
                active_section = f"§{hm.group(1)}"

            om = OPEN_MARKER_RE.match(stripped)
            if om:
                reg, flt = om.group(1), om.group(2)
                if open_state is not None:
                    prev_reg, prev_flt, prev_line, prev_sec, _ = open_state
                    diags.append(
                        Diagnostic(
                            id="MARKER_OVERLAPPING",
                            destination=dest_label,
                            section=prev_sec,
                            registry=prev_reg,
                            filter=prev_flt,
                            line=lineno,
                            detail=(
                                f"nested/overlapping opening marker `<!-- generated: {reg} {flt} -->` "
                                f"at line {lineno} before closing `{prev_reg} {prev_flt}` opened at line {prev_line}"
                            ),
                        )
                    )
                    # Reset open_state to new marker to continue scanning cleanly
                    open_state = (reg, flt, lineno, active_section, [])
                else:
                    open_state = (reg, flt, lineno, active_section, [])
                continue

            if LOOSE_OPEN_RE.match(stripped):
                diags.append(
                    Diagnostic(
                        id="MARKER_MALFORMED",
                        destination=dest_label,
                        section=active_section,
                        registry=None,
                        filter=None,
                        line=lineno,
                        detail=f"malformed generated opening marker at line {lineno}: {stripped!r}",
                    )
                )
                continue

            if CLOSE_MARKER_RE.match(stripped):
                if open_state is None:
                    diags.append(
                        Diagnostic(
                            id="MARKER_UNMATCHED_END",
                            destination=dest_label,
                            section=active_section,
                            registry=None,
                            filter=None,
                            line=lineno,
                            detail=f"closing `<!-- end generated -->` at line {lineno} has no matching opening marker",
                        )
                    )
                else:
                    reg, flt, oline, osec, body = open_state
                    spans.append(
                        MarkerSpan(
                            registry=reg,
                            filter=flt,
                            open_line=oline,
                            close_line=lineno,
                            body_lines=body,
                            active_section=osec,
                        )
                    )
                    open_state = None
                continue

        if open_state is not None:
            open_state[4].append(line)

    if open_state is not None:
        reg, flt, oline, osec, _ = open_state
        diags.append(
            Diagnostic(
                id="MARKER_UNCLOSED",
                destination=dest_label,
                section=osec,
                registry=reg,
                filter=flt,
                line=oline,
                detail=f"unclosed `<!-- generated: {reg} {flt} -->` opened at line {oline} reached EOF without `<!-- end generated -->`",
            )
        )

    return spans, diags


# ---------------------------------------------------------------------------
# Filter parsing, scope validation, sorting, and canonical table rendering
# ---------------------------------------------------------------------------


def _major_section(sec: str) -> str | None:
    m = SECTION_TOKEN_RE.match(sec)
    if not m:
        return None
    return "§" + m.group(1).split(".", 1)[0]


def _section_matches_prefix(candidate: str, prefix: str) -> bool:
    """True when candidate section (e.g. '§6.5' or '§6, §32') falls under prefix (e.g. '§6')."""
    for token in re.split(r"[,;/]\s*", candidate):
        tok = token.strip()
        if tok == prefix or tok.startswith(prefix + "."):
            return True
    return False


def validate_filter_and_scope(
    registry: str, flt: str, section: str, destination: str
) -> Diagnostic | None:
    """Validate filter syntax for `registry` and scope agreement with declared `section`."""
    if not SECTION_TOKEN_RE.match(section):
        return Diagnostic(
            id="FILTER_SCOPE_MISMATCH",
            destination=destination,
            section=section,
            registry=registry,
            filter=flt,
            detail=f"malformed destination section {section!r} for {registry} {flt}",
        )

    if registry == "flags":
        if flt != "all":
            return Diagnostic(
                id="FILTER_SCOPE_INVALID",
                destination=destination,
                section=section,
                registry=registry,
                filter=flt,
                detail=f"flags registry only permits filter 'all', got {flt!r}",
            )
        if not _section_matches_prefix(section, "§6.5"):
            return Diagnostic(
                id="FILTER_SCOPE_MISMATCH",
                destination=destination,
                section=section,
                registry=registry,
                filter=flt,
                detail=f"flags filter 'all' requires §6.5 destination section, got {section}",
            )
        return None

    if registry == "refusals":
        valid_ref_flt = flt in ("live", "tombstones") or (
            flt.startswith("family:") and flt.split(":", 1)[1] in VALID_REFUSAL_FAMILIES
        )
        if not valid_ref_flt:
            return Diagnostic(
                id="FILTER_SCOPE_INVALID",
                destination=destination,
                section=section,
                registry=registry,
                filter=flt,
                detail=f"invalid refusals filter {flt!r} (expected live, tombstones, or family:1xx..7xx)",
            )
        if not _section_matches_prefix(section, "§7.6"):
            return Diagnostic(
                id="FILTER_SCOPE_MISMATCH",
                destination=destination,
                section=section,
                registry=registry,
                filter=flt,
                detail=f"refusals filter {flt!r} requires §7.6 destination section, got {section}",
            )
        return None

    if registry == "gates":
        if flt == "all":
            if not _section_matches_prefix(section, "§52.3"):
                return Diagnostic(
                    id="FILTER_SCOPE_MISMATCH",
                    destination=destination,
                    section=section,
                    registry=registry,
                    filter=flt,
                    detail=f"gates filter 'all' requires §52.3 destination section, got {section}",
                )
            return None
        if flt.startswith("stage:"):
            ms = flt.split(":", 1)[1]
            if ms not in VALID_MILESTONES:
                return Diagnostic(
                    id="FILTER_SCOPE_INVALID",
                    destination=destination,
                    section=section,
                    registry=registry,
                    filter=flt,
                    detail=f"unknown milestone {ms!r} in gates stage filter {flt!r}",
                )
            if not _section_matches_prefix(section, "§52.3"):
                return Diagnostic(
                    id="FILTER_SCOPE_MISMATCH",
                    destination=destination,
                    section=section,
                    registry=registry,
                    filter=flt,
                    detail=f"gates stage filter {flt!r} requires §52.3 destination section, got {section}",
                )
            return None
        if flt.startswith("milestone:"):
            ms = flt.split(":", 1)[1]
            if ms not in VALID_MILESTONES:
                return Diagnostic(
                    id="FILTER_SCOPE_INVALID",
                    destination=destination,
                    section=section,
                    registry=registry,
                    filter=flt,
                    detail=f"unknown milestone {ms!r} in gates milestone filter {flt!r}",
                )
            if not _section_matches_prefix(section, "§52.3"):
                return Diagnostic(
                    id="FILTER_SCOPE_MISMATCH",
                    destination=destination,
                    section=section,
                    registry=registry,
                    filter=flt,
                    detail=f"gates milestone filter {flt!r} requires §52.3 destination section, got {section}",
                )
            return None
        if flt.startswith("kind:"):
            kd = flt.split(":", 1)[1]
            if kd not in VALID_GATE_KINDS:
                return Diagnostic(
                    id="FILTER_SCOPE_INVALID",
                    destination=destination,
                    section=section,
                    registry=registry,
                    filter=flt,
                    detail=f"unknown gate kind {kd!r} in filter {flt!r}",
                )
            if not _section_matches_prefix(section, "§52.3"):
                return Diagnostic(
                    id="FILTER_SCOPE_MISMATCH",
                    destination=destination,
                    section=section,
                    registry=registry,
                    filter=flt,
                    detail=f"gates kind filter {flt!r} requires §52.3 destination section, got {section}",
                )
            return None
        if flt.startswith("section:"):
            target_sec = flt.split(":", 1)[1]
            if not SECTION_TOKEN_RE.match(target_sec):
                return Diagnostic(
                    id="FILTER_SCOPE_INVALID",
                    destination=destination,
                    section=section,
                    registry=registry,
                    filter=flt,
                    detail=f"malformed section token {target_sec!r} in filter {flt!r}",
                )
            if not _section_matches_prefix(section, target_sec):
                return Diagnostic(
                    id="FILTER_SCOPE_MISMATCH",
                    destination=destination,
                    section=section,
                    registry=registry,
                    filter=flt,
                    detail=(
                        f"filter {flt!r} targets {target_sec}, which disagrees with "
                        f"destination section {section}"
                    ),
                )
            return None
        return Diagnostic(
            id="FILTER_SCOPE_INVALID",
            destination=destination,
            section=section,
            registry=registry,
            filter=flt,
            detail=f"unsupported gates filter {flt!r}",
        )

    if registry == "open":
        if flt in ("all", "open_only"):
            if not _section_matches_prefix(section, "§54.4"):
                return Diagnostic(
                    id="FILTER_SCOPE_MISMATCH",
                    destination=destination,
                    section=section,
                    registry=registry,
                    filter=flt,
                    detail=f"OPEN filter {flt!r} requires §54.4 destination section, got {section}",
                )
            return None
        if flt.startswith("queue:"):
            q = flt.split(":", 1)[1]
            if q not in VALID_OPEN_QUEUES:
                return Diagnostic(
                    id="FILTER_SCOPE_INVALID",
                    destination=destination,
                    section=section,
                    registry=registry,
                    filter=flt,
                    detail=f"unknown OPEN queue {q!r} in filter {flt!r}",
                )
            if _major_section(section) != "§54":
                return Diagnostic(
                    id="FILTER_SCOPE_MISMATCH",
                    destination=destination,
                    section=section,
                    registry=registry,
                    filter=flt,
                    detail=f"OPEN queue filter {flt!r} requires a §54 destination section, got {section}",
                )
            return None
        if flt.startswith("section:"):
            target_sec = flt.split(":", 1)[1]
            if not SECTION_TOKEN_RE.match(target_sec):
                return Diagnostic(
                    id="FILTER_SCOPE_INVALID",
                    destination=destination,
                    section=section,
                    registry=registry,
                    filter=flt,
                    detail=f"malformed section token {target_sec!r} in filter {flt!r}",
                )
            if not _section_matches_prefix(section, target_sec):
                return Diagnostic(
                    id="FILTER_SCOPE_MISMATCH",
                    destination=destination,
                    section=section,
                    registry=registry,
                    filter=flt,
                    detail=(
                        f"filter {flt!r} targets {target_sec}, which disagrees with "
                        f"destination section {section}"
                    ),
                )
            return None
        return Diagnostic(
            id="FILTER_SCOPE_INVALID",
            destination=destination,
            section=section,
            registry=registry,
            filter=flt,
            detail=f"unsupported open filter {flt!r}",
        )

    return Diagnostic(
        id="FILTER_SCOPE_INVALID",
        destination=destination,
        section=section,
        registry=registry,
        filter=flt,
        detail=f"unknown registry {registry!r}",
    )


def _cell(val: Any) -> str:
    return str(val).replace("\r", " ").replace("\n", " ").replace("|", "\\|").strip()


def _format_table(headers: list[str], rows: list[list[str]]) -> bytes:
    lines = [
        "| " + " | ".join(headers) + " |",
        "|" + "|".join(["---"] * len(headers)) + "|",
    ]
    for r in rows:
        lines.append("| " + " | ".join(_cell(c) for c in r) + " |")
    return ("\n".join(lines) + "\n").encode("utf-8")


def _sort_rows_by_order_key(
    rows: list[dict[str, Any]],
    order_key: str,
    allowed_fields: set[str],
    *,
    destination: str,
    section: str,
    registry: str,
    flt: str,
) -> tuple[list[dict[str, Any]], Diagnostic | None]:
    keys = [k.strip() for k in order_key.split(",") if k.strip()]
    if not keys:
        return [], Diagnostic(
            id="ORDER_KEY_MISSING",
            destination=destination,
            section=section,
            registry=registry,
            filter=flt,
            detail="manifest view entry must declare a non-empty order_key",
        )
    for k in keys:
        if k not in allowed_fields:
            return [], Diagnostic(
                id="ORDER_KEY_INVALID",
                destination=destination,
                section=section,
                registry=registry,
                filter=flt,
                detail=f"order_key field {k!r} is not valid for {registry} {flt} (allowed: {sorted(allowed_fields)})",
            )

    keyed: list[tuple[tuple[Any, ...], dict[str, Any]]] = []
    seen: dict[tuple[Any, ...], dict[str, Any]] = {}
    for row in rows:
        vals: list[Any] = []
        for k in keys:
            if k not in row or row[k] is None or row[k] == "":
                return [], Diagnostic(
                    id="ORDER_KEY_INVALID",
                    destination=destination,
                    section=section,
                    registry=registry,
                    filter=flt,
                    detail=f"row {row.get('id') or row.get('flag') or row.get('code')} missing order_key field {k!r}",
                )
            v = row[k]
            if isinstance(v, bool) or not isinstance(v, (int, str)):
                return [], Diagnostic(
                    id="ORDER_KEY_INVALID",
                    destination=destination,
                    section=section,
                    registry=registry,
                    filter=flt,
                    detail=f"order_key field {k!r} must be int or str, got {type(v).__name__}",
                )
            vals.append(v)
        ktuple = tuple(vals)
        if ktuple in seen:
            first_id = str(
                seen[ktuple].get("id")
                or seen[ktuple].get("flag")
                or seen[ktuple].get("stage")
                or seen[ktuple].get("code")
            )
            dup_id = str(
                row.get("id")
                or row.get("flag")
                or row.get("stage")
                or row.get("code")
            )
            return [], Diagnostic(
                id="ORDER_KEY_COLLISION",
                destination=destination,
                section=section,
                registry=registry,
                filter=flt,
                row_id=dup_id,
                detail=(
                    f"duplicate order_key {order_key!r} value {ktuple!r} shared by "
                    f"rows {first_id!r} and {dup_id!r}"
                ),
            )
        seen[ktuple] = row
        keyed.append((ktuple, row))

    keyed.sort(key=lambda pair: pair[0])
    return [r for _, r in keyed], None


def render_view_bytes(
    registry: str,
    flt: str,
    order_key: str,
    doc: dict[str, Any],
    *,
    destination: str,
    section: str,
) -> tuple[bytes, list[str], Diagnostic | None]:
    """Render one canonical view table; returns `(bytes, row_ids, diagnostic_or_none)`."""
    if registry == "flags":
        raw_rows = list(doc.get("flag", []))
        allowed = {"ordinal", "flag"}
        ordered, diag = _sort_rows_by_order_key(
            raw_rows, order_key, allowed,
            destination=destination, section=section, registry=registry, flt=flt,
        )
        if diag:
            return b"", [], diag
        headers = ["Flag", "The act it refuses to claim", "Anchor", "Accountable human"]
        table_rows = [
            [
                f"`{r['flag']}`",
                r["refuses_to_claim"],
                r["anchor"],
                r["accountable_human"],
            ]
            for r in ordered
        ]
        row_ids = [f"`{r['flag']}`" for r in ordered]
        return _format_table(headers, table_rows), row_ids, None

    if registry == "refusals":
        if flt == "tombstones":
            raw_rows = list(doc.get("tombstone", []))
            allowed = {"code", "id"}
            ordered, diag = _sort_rows_by_order_key(
                raw_rows, order_key, allowed,
                destination=destination, section=section, registry=registry, flt=flt,
            )
            if diag:
                return b"", [], diag
            headers = ["Code", "Retired meanings", "Use instead"]
            table_rows = [[r["id"], r["retired_meanings"], r["use_instead"]] for r in ordered]
            row_ids = [r["id"] for r in ordered]
            return _format_table(headers, table_rows), row_ids, None

        raw_rows = list(doc.get("refusal", []))
        if flt.startswith("family:"):
            fam = flt.split(":", 1)[1]
            raw_rows = [r for r in raw_rows if r.get("family") == fam]
        allowed = {"code", "id", "name", "family", "owner"}
        ordered, diag = _sort_rows_by_order_key(
            raw_rows, order_key, allowed,
            destination=destination, section=section, registry=registry, flt=flt,
        )
        if diag:
            return b"", [], diag
        headers = ["Code", "Family", "Exit", "Name", "Meaning", "Owner"]
        table_rows = [
            [r["id"], r["family"], str(r["exit"]), r["name"], r["meaning"], r["owner"]]
            for r in ordered
        ]
        row_ids = [r["id"] for r in ordered]
        return _format_table(headers, table_rows), row_ids, None

    if registry == "gates":
        raw_gates = list(doc.get("gate", []))
        if flt.startswith("stage:"):
            ms = flt.split(":", 1)[1]
            stage_rows: list[dict[str, Any]] = []
            for g in raw_gates:
                for st in g.get("stages", []):
                    parts = st.split("/")
                    if len(parts) >= 2 and parts[1] == ms:
                        stage_rows.append(
                            {
                                "id": g["id"],
                                "stage": st,
                                "ordinal": g.get("ordinal"),
                                "owner": g["owner"],
                                "certifies": g["certifies"],
                                "pass_rule": g["pass_rule"],
                                "fallback": g["fallback"],
                            }
                        )
            allowed = {"stage", "id", "ordinal", "owner"}
            ordered, diag = _sort_rows_by_order_key(
                stage_rows, order_key, allowed,
                destination=destination, section=section, registry=registry, flt=flt,
            )
            if diag:
                return b"", [], diag
            headers = ["ID", "Stage", "Owner", "Certifies", "Pass rule", "Fallback"]
            table_rows = [
                [r["id"], f"`{r['stage']}`", r["owner"], r["certifies"], r["pass_rule"], r["fallback"]]
                for r in ordered
            ]
            row_ids = [r["stage"] for r in ordered]
            return _format_table(headers, table_rows), row_ids, None

        filtered = raw_gates
        if flt.startswith("section:"):
            sec_prefix = flt.split(":", 1)[1]
            filtered = [g for g in raw_gates if _section_matches_prefix(g.get("owner", ""), sec_prefix)]
        elif flt.startswith("milestone:"):
            ms = flt.split(":", 1)[1]
            filtered = [
                g for g in raw_gates
                if ms in [tok.strip() for tok in re.split(r"[;,]", g.get("milestone", ""))]
            ]
        elif flt.startswith("kind:"):
            kd = flt.split(":", 1)[1]
            filtered = [g for g in raw_gates if g.get("kind") == kd]

        allowed = {"ordinal", "id", "owner", "milestone"}
        ordered, diag = _sort_rows_by_order_key(
            filtered, order_key, allowed,
            destination=destination, section=section, registry=registry, flt=flt,
        )
        if diag:
            return b"", [], diag
        headers = ["ID", "Owner", "Certifies", "Oracle or evidence", "Pass rule", "Milestone", "Stages", "Fallback"]
        table_rows = [
            [
                r["id"],
                r["owner"],
                r["certifies"],
                r["oracle"],
                r["pass_rule"],
                r["milestone"],
                ", ".join(f"`{s}`" for s in r.get("stages", [])),
                r["fallback"],
            ]
            for r in ordered
        ]
        row_ids = [r["id"] for r in ordered]
        return _format_table(headers, table_rows), row_ids, None

    if registry == "open":
        raw_open = list(doc.get("open", []))
        if flt == "queue:owner":
            filtered = [r for r in raw_open if r.get("queue") == "owner" and r.get("status") == "Open"]
            allowed = {"ordinal", "id", "needed_by", "owner"}
            ordered, diag = _sort_rows_by_order_key(
                filtered, order_key, allowed,
                destination=destination, section=section, registry=registry, flt=flt,
            )
            if diag:
                return b"", [], diag
            headers = ["ID [aliases]", "Question", "Owner", "Default until decided", "Blocks", "Needed by"]
            table_rows = []
            for r in ordered:
                aliases = r.get("aliases", [])
                id_col = f"{r['id']} [{', '.join(aliases)}]" if aliases else r["id"]
                table_rows.append([id_col, r["question"], r["owner"], r["default"], r["blocks"], r["needed_by"]])
            row_ids = [r["id"] for r in ordered]
            return _format_table(headers, table_rows), row_ids, None

        filtered = raw_open
        if flt == "open_only":
            filtered = [r for r in raw_open if r.get("status") == "Open"]
        elif flt.startswith("queue:"):
            q = flt.split(":", 1)[1]
            filtered = [r for r in raw_open if r.get("queue") == q and r.get("status") == "Open"]
        elif flt.startswith("section:"):
            sec_prefix = flt.split(":", 1)[1]
            filtered = [
                r for r in raw_open
                if r.get("status") == "Open" and _section_matches_prefix(r.get("section", ""), sec_prefix)
            ]

        allowed = {"ordinal", "id", "needed_by", "owner", "section"}
        ordered, diag = _sort_rows_by_order_key(
            filtered, order_key, allowed,
            destination=destination, section=section, registry=registry, flt=flt,
        )
        if diag:
            return b"", [], diag
        headers = ["ID", "Question", "Owner", "Decided by", "Default until decided", "Needed by", "Status"]
        table_rows = [
            [r["id"], r["question"], r["owner"], r["decided_by"], r["default"], r["needed_by"], r["status"]]
            for r in ordered
        ]
        row_ids = [r["id"] for r in ordered]
        return _format_table(headers, table_rows), row_ids, None

    return b"", [], Diagnostic(
        id="FILTER_SCOPE_INVALID",
        destination=destination,
        section=section,
        registry=registry,
        filter=flt,
        detail=f"unknown registry {registry!r}",
    )


# ---------------------------------------------------------------------------
# Diff helpers (extract first divergent row + ID with exact line numbers)
# ---------------------------------------------------------------------------


def _table_first_col(line: str) -> str | None:
    s = line.strip()
    if not s.startswith("|"):
        return None
    parts = [p.strip() for p in s.strip("|").split("|")]
    return parts[0] if parts else None


def _row_ids_from_table_lines(lines: list[str]) -> list[str]:
    if len(lines) < 2:
        return []
    out: list[str] = []
    for ln in lines[2:]:
        c0 = _table_first_col(ln)
        if c0 is not None:
            out.append(c0)
    return out


def _first_divergence(
    expected_bytes: bytes, observed_bytes: bytes
) -> tuple[int | None, int | None, str | None, str | None, str | None, bool]:
    """Return `(0-based line_offset, 1-based data row or 0 for header/sep, row_id, exp_line, obs_line, same_ids)`."""
    if expected_bytes == observed_bytes:
        return None, None, None, None, None, False
    exp_lines = expected_bytes.decode("utf-8").splitlines()
    obs_lines = observed_bytes.decode("utf-8").splitlines()
    same_ids = (
        len(exp_lines) >= 2
        and len(obs_lines) >= 2
        and exp_lines[:2] == obs_lines[:2]
        and _row_ids_from_table_lines(exp_lines) == _row_ids_from_table_lines(obs_lines)
        and len(exp_lines) == len(obs_lines)
    )
    max_len = max(len(exp_lines), len(obs_lines))
    for i in range(max_len):
        el = exp_lines[i] if i < len(exp_lines) else None
        ol = obs_lines[i] if i < len(obs_lines) else None
        if el != ol:
            data_row = (i - 1) if i >= 2 else 0
            rid = _table_first_col(el or ol or "") if i >= 2 else None
            return i, data_row, rid, el, ol, same_ids
    return None, None, None, None, None, False


# ---------------------------------------------------------------------------
# Manifest loading, validation, checking, and rendering
# ---------------------------------------------------------------------------


def _load_manifest(manifest_path: pathlib.Path) -> tuple[dict[str, Any], str]:
    raw = manifest_path.read_bytes()
    doc = json.loads(raw.decode("utf-8"))
    if not isinstance(doc, dict):
        raise ValueError("manifest root must be a JSON object")
    if doc.get("schema") != MANIFEST_SCHEMA:
        raise ValueError(f"unsupported manifest schema {doc.get('schema')!r}, expected {MANIFEST_SCHEMA!r}")
    mode = doc.get("source_mode")
    if mode not in VALID_SOURCE_MODES:
        raise ValueError(f"manifest source_mode must be in {sorted(VALID_SOURCE_MODES)}, got {mode!r}")
    return doc, blake3_bytes(raw)


def _check_required_views(
    manifest: dict[str, Any], views: list[dict[str, Any]]
) -> list[Diagnostic]:
    diags: list[Diagnostic] = []
    present = {
        (v.get("registry"), v.get("filter"), v.get("section"))
        for v in views
        if isinstance(v, dict)
    }
    present_rf = {
        (v.get("registry"), v.get("filter"))
        for v in views
        if isinstance(v, dict)
    }
    fixture_roster = FIXTURE_VIEW_ROSTER if manifest.get("source_mode") == "fixture" else {}
    fixture_keys = {(r, f, s) for _, s, r, f in fixture_roster.values()}
    ids = {v.get("id") for v in views if isinstance(v, dict)}
    for vid, (name, sec, reg, flt) in fixture_roster.items():
        if vid not in ids:
            diags.append(Diagnostic(
                id="MISSING_REQUIRED_VIEW",
                destination=f"{FIXTURE_DOC_ROOT}/{name}",
                section=sec,
                registry=reg,
                filter=flt,
                detail=f"required fixture view {vid!r} is missing from manifest views[]",
            ))

    # 1. Explicit requirements in addition to the pinned fixture roster.
    for req in manifest.get("required_views", []):
        r_reg, r_flt, r_sec = req.get("registry"), req.get("filter"), req.get("section")
        key = (r_reg, r_flt, r_sec)
        if key not in fixture_keys and key not in present:
            diags.append(
                Diagnostic(
                    id="MISSING_REQUIRED_VIEW",
                    destination=None,
                    section=r_sec,
                    registry=r_reg,
                    filter=r_flt,
                    detail=f"required view ({r_reg}, {r_flt}, {r_sec}) is missing from manifest views[]",
                )
            )

    # 2. Normative §0.7 rule 7 four-family floor (cannot be bypassed by deleting required_views)
    if ("flags", "all") not in present_rf:
        if not any(d.registry == "flags" and d.filter == "all" for d in diags):
            diags.append(
                Diagnostic(
                    id="MISSING_REQUIRED_VIEW",
                    destination=None,
                    section="§6.5",
                    registry="flags",
                    filter="all",
                    detail="§0.7 rule 7 requires flags (§6.5) view in manifest",
                )
            )
    if ("refusals", "live") not in present_rf:
        if not any(d.registry == "refusals" and d.filter == "live" for d in diags):
            diags.append(
                Diagnostic(
                    id="MISSING_REQUIRED_VIEW",
                    destination=None,
                    section="§7.6",
                    registry="refusals",
                    filter="live",
                    detail="§0.7 rule 7 requires live refusals (§7.6) view in manifest",
                )
            )
    if ("gates", "all") not in present_rf or not any(r == "gates" and f != "all" for r, f in present_rf):
        if not any(d.registry == "gates" for d in diags):
            diags.append(
                Diagnostic(
                    id="MISSING_REQUIRED_VIEW",
                    destination=None,
                    section="§52.3",
                    registry="gates",
                    filter="all+filtered",
                    detail="§0.7 rule 7 requires full gate register (§52.3) and at least one filtered gate view",
                )
            )
    if ("open", "all") not in present_rf or not any(r == "open" and f != "all" for r, f in present_rf):
        if not any(d.registry == "open" for d in diags):
            diags.append(
                Diagnostic(
                    id="MISSING_REQUIRED_VIEW",
                    destination=None,
                    section="§54.4",
                    registry="open",
                    filter="all+filtered",
                    detail="§0.7 rule 7 requires full OPEN register (§54.4) and at least one filtered OPEN view",
                )
            )
    return diags


def _check_fixture_view_targets(manifest: dict[str, Any], diags: list[Diagnostic]) -> None:
    if manifest.get("source_mode") != "fixture":
        return
    # A more specific error at either destination already rejects the view.
    invalid = {d.destination for d in diags}
    for view in manifest.get("views", []):
        vid = view.get("id")
        if vid not in FIXTURE_VIEW_ROSTER:
            continue
        name, sec, reg, flt = FIXTURE_VIEW_ROSTER[vid]
        expected = (f"{FIXTURE_DOC_ROOT}/{name}", sec, reg, flt)
        actual = (_norm_rel_path(str(view.get("destination", ""))), view.get("section"),
                  view.get("registry"), view.get("filter"))
        if actual != expected and invalid.isdisjoint((actual[0], expected[0])):
            diags.append(Diagnostic(
                id="REQUIRED_VIEW_TARGET_MISMATCH",
                destination=expected[0],
                section=sec,
                registry=reg,
                filter=flt,
                detail=f"required fixture view {vid!r} targets {actual!r}; expected {expected!r}",
            ))


def _load_sources(
    manifest: dict[str, Any], root: pathlib.Path
) -> tuple[dict[str, dict[str, Any]], dict[str, str], list[Diagnostic]]:
    parsed: dict[str, dict[str, Any]] = {}
    digests: dict[str, str] = {}
    diags: list[Diagnostic] = []
    sources = manifest.get("sources", {})
    if not isinstance(sources, dict):
        diags.append(
            Diagnostic(
                id="SOURCE_INVALID",
                destination=None,
                section=None,
                registry=None,
                filter=None,
                detail="manifest sources must be an object",
            )
        )
        return parsed, digests, diags

    for reg, spec in sorted(sources.items()):
        if reg not in VALID_REGISTRIES:
            diags.append(
                Diagnostic(
                    id="SOURCE_INVALID",
                    destination=None,
                    section=None,
                    registry=reg,
                    filter=None,
                    detail=f"unknown registry family {reg!r} in sources",
                )
            )
            continue
        spath = root / spec["path"]
        if not spath.is_file():
            diags.append(
                Diagnostic(
                    id="SOURCE_MISSING",
                    destination=spec["path"],
                    section=None,
                    registry=reg,
                    filter=None,
                    detail=f"registry source file missing: {spec['path']}",
                )
            )
            continue
        raw = spath.read_bytes()
        actual = blake3_bytes(raw)
        digests[reg] = actual
        expected = spec.get("blake3")
        if expected != actual:
            diags.append(
                Diagnostic(
                    id="SOURCE_DIGEST_MISMATCH",
                    destination=spec["path"],
                    section=None,
                    registry=reg,
                    filter=None,
                    detail=f"registry source {spec['path']} digest {actual} != pinned {expected}",
                )
            )
        try:
            doc = tomllib.loads(raw.decode("utf-8"))
        except Exception as exc:  # noqa: BLE001
            diags.append(
                Diagnostic(
                    id="SOURCE_PARSE_ERROR",
                    destination=spec["path"],
                    section=None,
                    registry=reg,
                    filter=None,
                    detail=f"failed parsing TOML {spec['path']}: {exc}",
                )
            )
            continue
        if doc.get("schema") != 1 or doc.get("registry") != reg:
            diags.append(
                Diagnostic(
                    id="SOURCE_INVALID",
                    destination=spec["path"],
                    section=None,
                    registry=reg,
                    filter=None,
                    detail=f"{spec['path']} must declare schema=1 and registry={reg!r}",
                )
            )
            continue
        parsed[reg] = doc
    return parsed, digests, diags


def _is_fixture_path(norm_path: str) -> bool:
    return norm_path.startswith("data/fixtures/") or "/fixtures/" in f"/{norm_path}"


def _derive_source_mode(
    manifest: dict[str, Any], parsed_sources: dict[str, dict[str, Any]]
) -> tuple[str, list[Diagnostic]]:
    """Derive actual source_mode from source paths, TOML versions, and destinations."""
    declared = str(manifest.get("source_mode", ""))
    sources = manifest.get("sources", {})
    diags: list[Diagnostic] = []
    if not isinstance(sources, dict) or not sources:
        return "unknown", diags

    src_kinds: dict[str, str] = {}
    reasons: list[str] = []
    for reg, spec in sorted(sources.items()):
        if not isinstance(spec, dict) or not isinstance(spec.get("path"), str):
            src_kinds[reg] = "unknown"
            reasons.append(f"{reg}:missing-path")
            continue
        norm_p = _norm_rel_path(spec["path"])
        ver = str(parsed_sources.get(reg, {}).get("version", ""))
        fixture_path = _is_fixture_path(norm_p)
        fixture_ver = "fixture" in ver.lower()
        authored_path = norm_p.startswith("registries/") and not fixture_path
        if fixture_path or fixture_ver:
            src_kinds[reg] = "fixture"
            if declared == "authored":
                reasons.append(f"{reg}:{norm_p} (version={ver!r})")
        elif authored_path:
            src_kinds[reg] = "authored"
            if declared == "fixture":
                reasons.append(f"{reg}:{norm_p} (version={ver!r})")
        else:
            src_kinds[reg] = "unknown"
            reasons.append(f"{reg}:{norm_p} (unrecognized root; expected data/fixtures/... or registries/...)")

    dest_fixture_paths: list[str] = []
    for v in manifest.get("views", []):
        if isinstance(v, dict) and isinstance(v.get("destination"), str):
            nd = _norm_rel_path(v["destination"])
            if _is_fixture_path(nd):
                dest_fixture_paths.append(nd)

    kind_set = set(src_kinds.values())
    if kind_set == {"authored"} and not dest_fixture_paths:
        derived = "authored"
    elif kind_set == {"fixture"}:
        derived = "fixture"
    elif kind_set == {"authored"} and dest_fixture_paths:
        derived = "mixed"
        reasons.append(f"fixture destinations under authored sources: {sorted(set(dest_fixture_paths))[:3]}")
    else:
        derived = "mixed"

    if derived != declared:
        diags.append(
            Diagnostic(
                id="SOURCE_MODE_MISMATCH",
                destination=None,
                section=None,
                registry=None,
                filter=None,
                detail=(
                    f"manifest declares source_mode={declared!r} but actual sources/destinations "
                    f"derive source_mode={derived!r} ({'; '.join(reasons) or sorted(src_kinds.items())})"
                ),
            )
        )
    return derived, diags


def _render_all_views(
    manifest: dict[str, Any],
    root: pathlib.Path,
) -> tuple[str, dict[str, str], list[dict[str, Any]], list[Diagnostic]]:
    """Validate manifest + sources and render all declared views in memory."""
    diags: list[Diagnostic] = []
    views = manifest.get("views", [])
    if not isinstance(views, list):
        return str(manifest.get("source_mode", "unknown")), {}, [], [
            Diagnostic(
                id="MANIFEST_INVALID",
                destination=None,
                section=None,
                registry=None,
                filter=None,
                detail="manifest views must be a list",
            )
        ]

    diags.extend(_check_required_views(manifest, views))
    parsed_sources, source_digests, src_diags = _load_sources(manifest, root)
    diags.extend(src_diags)
    derived_source_mode, mode_diags = _derive_source_mode(manifest, parsed_sources)
    diags.extend(mode_diags)

    seen_ids: set[str] = set()
    seen_targets: set[tuple[str, str, str]] = set()
    rendered_entries: list[dict[str, Any]] = []

    for v in views:
        vid = str(v.get("id", ""))
        reg = str(v.get("registry", ""))
        flt = str(v.get("filter", ""))
        raw_dest = str(v.get("destination", ""))
        dest = _norm_rel_path(raw_dest)
        sec = str(v.get("section", ""))
        order_key = v.get("order_key")

        if not _is_valid_rel_path(dest):
            diags.append(
                Diagnostic(
                    id="DESTINATION_INVALID",
                    destination=raw_dest or None,
                    section=sec,
                    registry=reg,
                    filter=flt,
                    detail=f"manifest view {vid!r} has invalid destination path {raw_dest!r}",
                )
            )
            continue

        target_key = (dest, reg, flt)
        if target_key in seen_targets or (vid and vid in seen_ids):
            diags.append(
                Diagnostic(
                    id="DUPLICATE_VIEW_TARGET",
                    destination=dest,
                    section=sec,
                    registry=reg,
                    filter=flt,
                    detail=f"duplicate manifest entry targeting ({dest}, {reg}, {flt}) (id={vid!r})",
                )
            )
            continue
        if vid:
            seen_ids.add(vid)
        seen_targets.add(target_key)

        if not isinstance(order_key, str) or not order_key.strip():
            diags.append(
                Diagnostic(
                    id="ORDER_KEY_MISSING",
                    destination=dest,
                    section=sec,
                    registry=reg,
                    filter=flt,
                    detail=f"manifest view {vid!r} ({reg} {flt}) has no declared order_key",
                )
            )
            continue

        scope_diag = validate_filter_and_scope(reg, flt, sec, dest)
        if scope_diag is not None:
            diags.append(scope_diag)
            continue

        if reg not in parsed_sources:
            diags.append(
                Diagnostic(
                    id="SOURCE_MISSING",
                    destination=dest,
                    section=sec,
                    registry=reg,
                    filter=flt,
                    detail=f"manifest view {vid!r} references unavailable registry {reg!r}",
                )
            )
            continue

        rbytes, row_ids, rdiag = render_view_bytes(
            reg, flt, order_key, parsed_sources[reg], destination=dest, section=sec
        )
        if rdiag is not None:
            diags.append(rdiag)
            continue

        rendered_entries.append(
            {
                "id": vid,
                "registry": reg,
                "filter": flt,
                "destination": dest,
                "section": sec,
                "order_key": order_key,
                "input_digest": source_digests[reg],
                "rendered_bytes": rbytes,
                "rendered_digest": blake3_bytes(rbytes),
                "row_count": len(row_ids),
                "row_ids": row_ids,
                "expected_digest": v.get("expected_digest"),
                "expected_bytes_path": v.get("expected_bytes_path"),
            }
        )

    return derived_source_mode, source_digests, rendered_entries, diags


def check_manifest(
    manifest_path: pathlib.Path,
    *,
    root: pathlib.Path = DEFAULT_REPO_ROOT,
    dest_root: pathlib.Path | None = None,
) -> dict[str, Any]:
    """Run check mode against `manifest_path` and return a structured report."""
    effective_dest_root = dest_root if dest_root is not None else root
    manifest, manifest_digest = _load_manifest(manifest_path)
    derived_source_mode, source_digests, rendered_entries, diags = _render_all_views(manifest, root)

    # Group all declared view targets (including ones that failed earlier validation so we don't
    # spuriously flag MARKER_UNREGISTERED on a marker whose view already reported e.g. FILTER_SCOPE_MISMATCH)
    declared_by_dest: dict[str, set[tuple[str, str]]] = {}
    for v in manifest.get("views", []):
        norm_d = _norm_rel_path(str(v.get("destination", "")))
        if _is_valid_rel_path(norm_d):
            declared_by_dest.setdefault(norm_d, set()).add(
                (str(v.get("registry", "")), str(v.get("filter", "")))
            )
    if manifest["source_mode"] == "fixture":
        for name, _, reg, flt in FIXTURE_VIEW_ROSTER.values():
            declared_by_dest.setdefault(f"{FIXTURE_DOC_ROOT}/{name}", set()).add((reg, flt))

    entries_by_dest: dict[str, list[dict[str, Any]]] = {}
    for ent in rendered_entries:
        entries_by_dest.setdefault(ent["destination"], []).append(ent)

    view_results: list[dict[str, Any]] = []
    dest_digests: dict[str, str] = {}

    for dest in sorted(declared_by_dest.keys()):
        dpath = effective_dest_root / dest
        if not dpath.is_file():
            diags.append(
                Diagnostic(
                    id="DESTINATION_MISSING",
                    destination=dest,
                    section=None,
                    registry=None,
                    filter=None,
                    detail=f"declared destination file missing: {dest}",
                )
            )
            continue

        raw_dest = dpath.read_bytes()
        dest_digests[dest] = blake3_bytes(raw_dest)
        spans, span_diags = parse_markdown_spans(raw_dest.decode("utf-8"), dest)
        diags.extend(span_diags)

        # Index spans by (registry, filter)
        spans_by_key: dict[tuple[str, str], list[MarkerSpan]] = {}
        for sp in spans:
            spans_by_key.setdefault((sp.registry, sp.filter), []).append(sp)

        # Detect any generated block in the destination that is not declared in the manifest
        for (sreg, sflt), sps in sorted(spans_by_key.items()):
            if (sreg, sflt) not in declared_by_dest[dest]:
                diags.append(
                    Diagnostic(
                        id="MARKER_UNREGISTERED",
                        destination=dest,
                        section=sps[0].active_section,
                        registry=sreg,
                        filter=sflt,
                        line=sps[0].open_line,
                        detail=(
                            f"unregistered generated block `<!-- generated: {sreg} {sflt} -->` "
                            f"at line {sps[0].open_line} is absent from manifest"
                        ),
                    )
                )

        # Skip individual block content checks when the file had structural marker errors
        bad_file_markers = {
            (d.registry, d.filter)
            for d in span_diags
            if d.id in ("MARKER_UNCLOSED", "MARKER_OVERLAPPING")
        }

        for ent in entries_by_dest.get(dest, []):
            reg, flt, sec = ent["registry"], ent["filter"], ent["section"]
            if (reg, flt) in bad_file_markers:
                continue

            matched = spans_by_key.get((reg, flt), [])
            if len(matched) == 0:
                diags.append(
                    Diagnostic(
                        id="MARKER_MISSING",
                        destination=dest,
                        section=sec,
                        registry=reg,
                        filter=flt,
                        detail=f"missing marker `<!-- generated: {reg} {flt} -->` in {dest}",
                    )
                )
                continue
            if len(matched) > 1:
                lines_str = ", ".join(str(s.open_line) for s in matched)
                diags.append(
                    Diagnostic(
                        id="MARKER_AMBIGUOUS",
                        destination=dest,
                        section=sec,
                        registry=reg,
                        filter=flt,
                        line=matched[1].open_line,
                        detail=(
                            f"ambiguous duplicate marker `<!-- generated: {reg} {flt} -->` "
                            f"in {dest} at lines {lines_str}"
                        ),
                    )
                )
                continue

            span = matched[0]
            if span.active_section != sec:
                diags.append(
                    Diagnostic(
                        id="SECTION_MISMATCH",
                        destination=dest,
                        section=sec,
                        registry=reg,
                        filter=flt,
                        line=span.open_line,
                        detail=(
                            f"marker `<!-- generated: {reg} {flt} -->` at line {span.open_line} "
                            f"lies under heading {span.active_section!r}, expected declared section {sec!r}"
                        ),
                    )
                )
                continue

            rendered_bytes: bytes = ent["rendered_bytes"]
            rendered_digest: str = ent["rendered_digest"]
            exp_digest: str | None = ent["expected_digest"]
            exp_path_rel: str | None = ent["expected_bytes_path"]
            span_bytes = span.body_bytes
            span_digest = blake3_bytes(span_bytes)

            # Require a valid BLAKE3 expected_digest on every manifest view entry (385.1)
            exp_digest_ok = isinstance(exp_digest, str) and bool(BLAKE3_RE.match(exp_digest))
            if not exp_digest_ok:
                is_missing = exp_digest is None or (isinstance(exp_digest, str) and not exp_digest.strip())
                diags.append(
                    Diagnostic(
                        id="EXPECTED_DIGEST_MISSING" if is_missing else "EXPECTED_DIGEST_INVALID",
                        destination=dest,
                        section=sec,
                        registry=reg,
                        filter=flt,
                        line=span.open_line,
                        detail=(
                            f"manifest view {ent['id']!r} ({reg} {flt}) must declare a valid "
                            f"blake3:<64-hex> expected_digest, got {exp_digest!r}"
                        ),
                    )
                )

            # Optional independent golden bytes file check
            pinned_golden_bytes: bytes | None = None
            if exp_path_rel:
                ep = root / _norm_rel_path(exp_path_rel)
                if not ep.is_file():
                    diags.append(
                        Diagnostic(
                            id="GOLDEN_BYTES_MISSING",
                            destination=dest,
                            section=sec,
                            registry=reg,
                            filter=flt,
                            detail=f"pinned expected_bytes_path missing: {exp_path_rel}",
                        )
                    )
                else:
                    pinned_golden_bytes = ep.read_bytes()
                    if exp_digest_ok and blake3_bytes(pinned_golden_bytes) != exp_digest:
                        diags.append(
                            Diagnostic(
                                id="GOLDEN_BYTES_DIGEST_MISMATCH",
                                destination=dest,
                                section=sec,
                                registry=reg,
                                filter=flt,
                                detail=(
                                    f"pinned {exp_path_rel} digest {blake3_bytes(pinned_golden_bytes)} "
                                    f"!= manifest expected_digest {exp_digest}"
                                ),
                            )
                        )

            # Compare rendered output vs reviewed baseline (expected_digest and/or expected_bytes_path)
            baseline_drift = (exp_digest_ok and rendered_digest != exp_digest) or (
                not exp_digest_ok
                and pinned_golden_bytes is not None
                and pinned_golden_bytes != rendered_bytes
            )
            if baseline_drift:
                if pinned_golden_bytes is not None and pinned_golden_bytes != rendered_bytes:
                    baseline_bytes: bytes | None = pinned_golden_bytes
                elif span_bytes != rendered_bytes:
                    baseline_bytes = span_bytes
                else:
                    baseline_bytes = None

                if baseline_bytes is not None:
                    loff, drow, rid, eline, oline, same_ids = _first_divergence(
                        baseline_bytes, rendered_bytes
                    )
                    if loff is None or drow is None:
                        raise RuntimeError("baseline_bytes != rendered_bytes must yield a divergence")
                    diag_id = "RULE_DRIFT_SAME_ID" if same_ids else "MANIFEST_DIGEST_DRIFT"
                    div_line = span.open_line + 1 + loff
                    row_label = f"row {drow}" if drow > 0 else ("header" if loff == 0 else "separator")
                    diags.append(
                        Diagnostic(
                            id=diag_id,
                            destination=dest,
                            section=sec,
                            registry=reg,
                            filter=flt,
                            line=div_line,
                            first_divergent_row=drow,
                            row_id=rid,
                            expected_line=eline,
                            observed_line=oline,
                            detail=(
                                f"rendered {reg} {flt} ({rendered_digest}) disagrees with reviewed baseline "
                                f"({exp_digest or exp_path_rel}) in {dest} {sec}; "
                                f"{'same IDs with changed rule text' if same_ids else 'row set/digest changed'} "
                                f"at {row_label} ({rid or row_label})"
                            ),
                        )
                    )
                else:
                    diags.append(
                        Diagnostic(
                            id="MANIFEST_DIGEST_DRIFT",
                            destination=dest,
                            section=sec,
                            registry=reg,
                            filter=flt,
                            line=span.open_line,
                            detail=(
                                f"rendered {reg} {flt} ({rendered_digest}) disagrees with reviewed "
                                f"expected_digest ({exp_digest}) in {dest} {sec}; no independent "
                                f"expected_bytes_path baseline was supplied to diff row IDs"
                            ),
                        )
                    )

            # Independent check: destination span bytes MUST match rendered bytes (never masked by elif; 385.3)
            if span_bytes != rendered_bytes:
                loff, drow, rid, eline, oline, _ = _first_divergence(rendered_bytes, span_bytes)
                if loff is None or drow is None:
                    raise RuntimeError("span_bytes != rendered_bytes must yield a divergence")
                div_line = span.open_line + 1 + loff
                row_label = f"row {drow}" if drow > 0 else ("header" if loff == 0 else "separator")
                diags.append(
                    Diagnostic(
                        id="HAND_EDIT_DRIFT",
                        destination=dest,
                        section=sec,
                        registry=reg,
                        filter=flt,
                        line=div_line,
                        first_divergent_row=drow,
                        row_id=rid,
                        expected_line=eline,
                        observed_line=oline,
                        detail=(
                            f"hand edit / drift inside `<!-- generated: {reg} {flt} -->` in {dest} "
                            f"({sec}, line {div_line}, {row_label}, id={rid or row_label}): "
                            f"span {span_digest} != rendered {rendered_digest}"
                        ),
                    )
                )

            view_results.append(
                {
                    "id": ent["id"],
                    "registry": reg,
                    "filter": flt,
                    "destination": dest,
                    "section": sec,
                    "order_key": ent["order_key"],
                    "input_digest": ent["input_digest"],
                    "rendered_digest": rendered_digest,
                    "span_digest": span_digest,
                    "row_count": ent["row_count"],
                }
            )

    _check_fixture_view_targets(manifest, diags)
    verdict = "PASS" if not diags else "FAIL"
    return {
        "schema": "fpline.plan_render_report/1",
        "mode": "check",
        "source_mode": derived_source_mode,
        "declared_source_mode": manifest["source_mode"],
        "renderer_version": RENDERER_VERSION,
        "manifest_digest": manifest_digest,
        "sources": source_digests,
        "destinations": dest_digests,
        "views": view_results,
        "diagnostics": [d.to_dict() for d in diags],
        "verdict": verdict,
    }


def render_manifest(
    manifest_path: pathlib.Path,
    *,
    root: pathlib.Path = DEFAULT_REPO_ROOT,
    dest_root: pathlib.Path | None = None,
    out_dir: pathlib.Path | None = None,
) -> dict[str, Any]:
    """Render all declared blocks into `--out-dir` (or `--dest-root`), preserving surrounding prose."""
    effective_template_root = dest_root if dest_root is not None else root
    target_root = out_dir if out_dir is not None else effective_template_root
    manifest, manifest_digest = _load_manifest(manifest_path)
    derived_source_mode, source_digests, rendered_entries, diags = _render_all_views(manifest, root)
    _check_fixture_view_targets(manifest, diags)

    if diags:
        return {
            "schema": "fpline.plan_render_report/1",
            "mode": "render",
            "source_mode": derived_source_mode,
            "declared_source_mode": manifest["source_mode"],
            "renderer_version": RENDERER_VERSION,
            "manifest_digest": manifest_digest,
            "sources": source_digests,
            "destinations": {},
            "views": [],
            "diagnostics": [d.to_dict() for d in diags],
            "verdict": "FAIL",
        }

    entries_by_dest: dict[str, list[dict[str, Any]]] = {}
    for ent in rendered_entries:
        entries_by_dest.setdefault(ent["destination"], []).append(ent)

    dest_digests: dict[str, str] = {}
    view_results: list[dict[str, Any]] = []

    for dest in sorted(entries_by_dest.keys()):
        src_doc = effective_template_root / dest
        if not src_doc.is_file():
            diags.append(
                Diagnostic(
                    id="DESTINATION_MISSING",
                    destination=dest,
                    section=None,
                    registry=None,
                    filter=None,
                    detail=f"template destination missing: {dest}",
                )
            )
            continue

        orig_text = src_doc.read_text(encoding="utf-8")
        spans, span_diags = parse_markdown_spans(orig_text, dest)
        diags.extend(span_diags)
        if span_diags:
            continue

        spans_by_key: dict[tuple[str, str], list[MarkerSpan]] = {}
        for sp in spans:
            spans_by_key.setdefault((sp.registry, sp.filter), []).append(sp)

        ent_map: dict[tuple[str, str], dict[str, Any]] = {
            (e["registry"], e["filter"]): e for e in entries_by_dest[dest]
        }

        # Verify every declared entry resolves to exactly one marker in the matching section
        resolved_replacements: list[tuple[MarkerSpan, dict[str, Any]]] = []
        dest_ok = True
        for key, ent in ent_map.items():
            matched = spans_by_key.get(key, [])
            if len(matched) == 0:
                diags.append(
                    Diagnostic(
                        id="MARKER_MISSING",
                        destination=dest,
                        section=ent["section"],
                        registry=ent["registry"],
                        filter=ent["filter"],
                        detail=f"missing marker `<!-- generated: {ent['registry']} {ent['filter']} -->` in {dest}",
                    )
                )
                dest_ok = False
            elif len(matched) > 1:
                diags.append(
                    Diagnostic(
                        id="MARKER_AMBIGUOUS",
                        destination=dest,
                        section=ent["section"],
                        registry=ent["registry"],
                        filter=ent["filter"],
                        line=matched[1].open_line,
                        detail=f"ambiguous duplicate marker `<!-- generated: {ent['registry']} {ent['filter']} -->` in {dest}",
                    )
                )
                dest_ok = False
            elif matched[0].active_section != ent["section"]:
                diags.append(
                    Diagnostic(
                        id="SECTION_MISMATCH",
                        destination=dest,
                        section=ent["section"],
                        registry=ent["registry"],
                        filter=ent["filter"],
                        line=matched[0].open_line,
                        detail=f"marker at line {matched[0].open_line} under {matched[0].active_section!r} != {ent['section']!r}",
                    )
                )
                dest_ok = False
            else:
                resolved_replacements.append((matched[0], ent))

        for key, sps in sorted(spans_by_key.items()):
            if key not in ent_map:
                diags.append(
                    Diagnostic(
                        id="MARKER_UNREGISTERED",
                        destination=dest,
                        section=sps[0].active_section,
                        registry=key[0],
                        filter=key[1],
                        line=sps[0].open_line,
                        detail=f"unregistered marker `<!-- generated: {key[0]} {key[1]} -->` at line {sps[0].open_line}",
                    )
                )
                dest_ok = False

        if not dest_ok:
            continue

        # Splice generated bodies in reverse line order so line numbers remain exact
        trailing_nl = orig_text.endswith("\n")
        orig_lines = orig_text.split("\n")
        if trailing_nl:
            orig_lines = orig_lines[:-1]
        new_lines = list(orig_lines)
        resolved_replacements.sort(key=lambda pair: pair[0].open_line, reverse=True)
        for sp, ent in resolved_replacements:
            body_lines = ent["rendered_bytes"].decode("utf-8").splitlines()
            new_lines[sp.open_line : sp.close_line - 1] = body_lines

        out_text = "\n".join(new_lines) + ("\n" if trailing_nl else "")
        out_bytes = out_text.encode("utf-8")
        out_path = target_root / dest
        out_path.parent.mkdir(parents=True, exist_ok=True)
        out_path.write_bytes(out_bytes)
        dest_digests[dest] = blake3_bytes(out_bytes)

        for _, ent in sorted(resolved_replacements, key=lambda p: p[0].open_line):
            view_results.append(
                {
                    "id": ent["id"],
                    "registry": ent["registry"],
                    "filter": ent["filter"],
                    "destination": dest,
                    "section": ent["section"],
                    "order_key": ent["order_key"],
                    "input_digest": ent["input_digest"],
                    "rendered_digest": ent["rendered_digest"],
                    "row_count": ent["row_count"],
                }
            )

    verdict = "PASS" if not diags else "FAIL"
    return {
        "schema": "fpline.plan_render_report/1",
        "mode": "render",
        "source_mode": derived_source_mode,
        "declared_source_mode": manifest["source_mode"],
        "renderer_version": RENDERER_VERSION,
        "manifest_digest": manifest_digest,
        "sources": source_digests,
        "destinations": dest_digests,
        "views": view_results,
        "diagnostics": [d.to_dict() for d in diags],
        "verdict": verdict,
    }


# ---------------------------------------------------------------------------
# Built-in self-test suite (unit, property/metamorphic, golden, negatives)
# ---------------------------------------------------------------------------


def _serialize_toml_table_array(
    header_fields: dict[str, Any], array_name: str, rows: list[dict[str, Any]], extra_arrays: list[tuple[str, list[dict[str, Any]]]] | None = None
) -> str:
    """Serialize a fixture registry TOML deterministically for permutation property tests."""
    def fmt_val(v: Any) -> str:
        if isinstance(v, bool):
            return "true" if v else "false"
        if isinstance(v, int):
            return str(v)
        if isinstance(v, str):
            return json.dumps(v, ensure_ascii=False)
        if isinstance(v, list):
            return "[" + ", ".join(fmt_val(x) for x in v) + "]"
        raise TypeError(f"unsupported TOML value {type(v)}")

    lines: list[str] = []
    for k, v in header_fields.items():
        lines.append(f"{k} = {fmt_val(v)}")
    lines.append("")
    for r in rows:
        lines.append(f"[[{array_name}]]")
        for k, v in r.items():
            lines.append(f"{k} = {fmt_val(v)}")
        lines.append("")
    if extra_arrays:
        for ename, erows in extra_arrays:
            for r in erows:
                lines.append(f"[[{ename}]]")
                for k, v in r.items():
                    lines.append(f"{k} = {fmt_val(v)}")
                lines.append("")
    return "\n".join(lines)


def run_self_test(repo_root: pathlib.Path) -> dict[str, Any]:
    """Run unit, property/metamorphic, golden, and isolated negative checks."""
    manifest_path = repo_root / "planning/tools/plan_render_manifest.json"
    fdir = repo_root / "data/fixtures/bd-385"
    passed: list[str] = []
    failures: list[str] = []

    def check(name: str, cond: bool, msg: str = "") -> None:
        if cond:
            passed.append(name)
        else:
            failures.append(f"{name}: {msg}")

    # 1. BLAKE3 empty-input RFC / official test vector sanity check
    check(
        "unit.blake3_empty_vector",
        blake3_hex(b"") == "af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262",
        f"unexpected blake3(''): {blake3_hex(b'')}",
    )

    # 2. Unit: exact marker parser (nested/overlapping, unclosed, stray end, malformed)
    s_ov, d_ov = parse_markdown_spans(
        "### 6.5 Flags\n<!-- generated: flags all -->\n<!-- generated: open all -->\n<!-- end generated -->\n",
        "mem.md",
    )
    check(
        "unit.marker_overlapping_rejected",
        any(d.id == "MARKER_OVERLAPPING" for d in d_ov),
        f"got {[d.id for d in d_ov]}",
    )
    _, d_un = parse_markdown_spans(
        "### 6.5 Flags\n<!-- generated: flags all -->\n| a |\n", "mem.md"
    )
    check(
        "unit.marker_unclosed_rejected",
        len(d_un) == 1 and d_un[0].id == "MARKER_UNCLOSED",
        f"got {[d.id for d in d_un]}",
    )
    _, d_st = parse_markdown_spans("### 6.5 Flags\n<!-- end generated -->\n", "mem.md")
    check(
        "unit.marker_unmatched_end_rejected",
        len(d_st) == 1 and d_st[0].id == "MARKER_UNMATCHED_END",
        f"got {[d.id for d in d_st]}",
    )

    # 3. Golden: check mode over reviewed manifest & independently pinned golden blocks
    chk = check_manifest(manifest_path, root=repo_root)
    check(
        "golden.manifest_check_clean",
        chk["verdict"] == "PASS"
        and chk["source_mode"] == "fixture"
        and len(chk["views"]) == 9
        and len(chk["diagnostics"]) == 0,
        f"verdict={chk['verdict']} views={len(chk['views'])} diags={chk['diagnostics']}",
    )

    # 4. Unit: render a gate view and an OPEN view in the same file, verify both spans & surrounding prose
    with tempfile.TemporaryDirectory(prefix="bd385-selftest-") as td:
        td_path = pathlib.Path(td)
        out_a = td_path / "run_a"
        out_b = td_path / "run_b"
        rep_a = render_manifest(manifest_path, root=repo_root, out_dir=out_a)
        rep_b = render_manifest(manifest_path, root=repo_root, out_dir=out_b)
        check(
            "golden.double_render_byte_identical",
            rep_a["verdict"] == "PASS"
            and rep_b["verdict"] == "PASS"
            and rep_a["destinations"] == rep_b["destinations"]
            and rep_a["views"] == rep_b["views"]
            and len(rep_a["destinations"]) == 5,
            f"a={rep_a['destinations']} b={rep_b['destinations']}",
        )

        # Verify combined gate+OPEN file matches golden byte-for-byte
        comb_rel = "data/fixtures/bd-385/docs/sec_06_combined_views.md"
        check(
            "unit.same_file_gate_and_open_views",
            (out_a / comb_rel).read_bytes() == (repo_root / comb_rel).read_bytes(),
            "combined gate+OPEN file diverged from golden",
        )

        # Verify check mode passes on both clean rendered outputs
        chk_a = check_manifest(manifest_path, root=repo_root, dest_root=out_a)
        chk_b = check_manifest(manifest_path, root=repo_root, dest_root=out_b)
        check(
            "golden.check_both_clean_outputs",
            chk_a["verdict"] == "PASS" and chk_b["verdict"] == "PASS",
            f"chk_a={chk_a['diagnostics']} chk_b={chk_b['diagnostics']}",
        )

        # 5. Unit: changed refusal row and moved filtered stage report precise span/row
        moved_gates = (fdir / "registries/gates.toml").read_text(encoding="utf-8").replace(
            '"GATE-CORE-12/M0/internal"', '"GATE-CORE-12/M1/internal"'
        )
        m_stage_dir = td_path / "moved_stage"
        m_stage_reg = m_stage_dir / "data/fixtures/bd-385/registries/gates.toml"
        m_stage_reg.parent.mkdir(parents=True, exist_ok=True)
        m_stage_reg.write_text(moved_gates, encoding="utf-8")
        # Copy remaining sources
        for name in ("flags.toml", "refusals.toml", "open.toml"):
            shutil.copy2(fdir / "registries" / name, m_stage_reg.parent / name)
        shutil.copytree(fdir / "golden_blocks", m_stage_dir / "data/fixtures/bd-385/golden_blocks")
        m_stage_mf = copy.deepcopy(json.loads(manifest_path.read_text(encoding="utf-8")))
        m_stage_mf["sources"]["gates"]["blake3"] = blake3_file(m_stage_reg)
        m_stage_mf_path = m_stage_dir / "manifest.json"
        m_stage_mf_path.write_text(json.dumps(m_stage_mf, indent=2) + "\n", encoding="utf-8")
        # Re-render destination first so span_bytes == rendered_bytes isolates MANIFEST_DIGEST_DRIFT
        m_stage_out = td_path / "moved_stage_out"
        render_manifest(m_stage_mf_path, root=m_stage_dir, dest_root=repo_root, out_dir=m_stage_out)
        chk_moved = check_manifest(m_stage_mf_path, root=m_stage_dir, dest_root=m_stage_out)
        stage_diags = [d for d in chk_moved["diagnostics"] if d["filter"] == "stage:M0"]
        check(
            "unit.moved_filtered_stage_precise_span",
            len(stage_diags) == 1
            and stage_diags[0]["id"] == "MANIFEST_DIGEST_DRIFT"
            and stage_diags[0]["destination"] == "data/fixtures/bd-385/docs/sec_52_gates.md"
            and stage_diags[0]["section"] == "§52.3.1"
            and stage_diags[0]["first_divergent_row"] == 2
            and stage_diags[0]["row_id"] == "GATE-CORE-12",
            f"stage_diags={stage_diags}",
        )
        # On stale un-rendered destination, BOTH MANIFEST_DIGEST_DRIFT and HAND_EDIT_DRIFT must fire (385.3)
        chk_moved_stale = check_manifest(m_stage_mf_path, root=m_stage_dir, dest_root=repo_root)
        stale_stage_ids = sorted(d["id"] for d in chk_moved_stale["diagnostics"] if d["filter"] == "stage:M0")
        check(
            "unit.no_elif_masking_hand_edit_during_drift",
            stale_stage_ids == ["HAND_EDIT_DRIFT", "MANIFEST_DIGEST_DRIFT"],
            f"expected both HAND_EDIT_DRIFT and MANIFEST_DIGEST_DRIFT, got {stale_stage_ids}",
        )

        # 6. Property/metamorphic: outside-span prose edits leave check PASS and survive regeneration byte-for-byte
        prose_dir = td_path / "prose_edit"
        shutil.copytree(fdir / "docs", prose_dir / "data/fixtures/bd-385/docs")
        comb_edit = prose_dir / comb_rel
        orig_comb = comb_edit.read_text(encoding="utf-8")
        edited_comb = (
            orig_comb.replace(
                "Introductory prose before both section-filtered generated blocks.",
                "Introductory prose UPDATED before both section-filtered generated blocks.",
            )
            .replace(
                "Bridge prose between the §6 gate view and the §6 OPEN view.",
                "Bridge prose UPDATED between the §6 gate view and the §6 OPEN view.",
            )
            .replace(
                "Closing prose after both section-filtered generated blocks.",
                "Closing prose UPDATED after both section-filtered generated blocks.",
            )
        )
        prose_changed = edited_comb != orig_comb
        comb_edit.write_text(edited_comb, encoding="utf-8")
        chk_prose = check_manifest(manifest_path, root=repo_root, dest_root=prose_dir)
        regen_dir = td_path / "prose_regen"
        rep_regen = render_manifest(
            manifest_path, root=repo_root, dest_root=prose_dir, out_dir=regen_dir
        )
        check(
            "property.outside_span_prose_invariance",
            prose_changed
            and chk_prose["verdict"] == "PASS"
            and rep_regen["verdict"] == "PASS"
            and (regen_dir / comb_rel).read_text(encoding="utf-8") == edited_comb
            and [v["rendered_digest"] for v in chk_prose["views"]]
            == [v["rendered_digest"] for v in chk["views"]],
            f"chk_prose={chk_prose['diagnostics']} regen={rep_regen['diagnostics']}",
        )

        # 7. Property/metamorphic: 20 seeded permutations + reverse order across ALL 4 registries
        rng = random.Random(20261130)
        base_manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
        base_view_digests = {v["id"]: v["expected_digest"] for v in base_manifest["views"]}
        parsed_base = {
            name: tomllib.loads((fdir / "registries" / f"{name}.toml").read_text(encoding="utf-8"))
            for name in ("flags", "refusals", "gates", "open")
        }
        perm_ok = True
        perm_err = ""
        for trial in range(21):
            pdir = td_path / f"perm_{trial}"
            reg_out = pdir / "data/fixtures/bd-385/registries"
            reg_out.mkdir(parents=True, exist_ok=True)
            pmf = copy.deepcopy(base_manifest)

            for reg_name, arr_key, extra_key in [
                ("flags", "flag", None),
                ("refusals", "refusal", "tombstone"),
                ("gates", "gate", None),
                ("open", "open", None),
            ]:
                src_doc = parsed_base[reg_name]
                orig_rows = list(src_doc[arr_key])
                rows = list(orig_rows)
                if trial == 0:
                    rows.reverse()
                else:
                    rng.shuffle(rows)
                    if len(rows) > 1 and rows == orig_rows:
                        rows.reverse()
                extra_arrays = None
                if extra_key:
                    orig_erows = list(src_doc[extra_key])
                    erows = list(orig_erows)
                    if trial == 0:
                        erows.reverse()
                    else:
                        rng.shuffle(erows)
                        if len(erows) > 1 and erows == orig_erows:
                            erows.reverse()
                    extra_arrays = [(extra_key, erows)]
                toml_txt = _serialize_toml_table_array(
                    {
                        "schema": src_doc["schema"],
                        "registry": src_doc["registry"],
                        "version": src_doc["version"],
                    },
                    arr_key,
                    rows,
                    extra_arrays,
                )
                rpath = reg_out / f"{reg_name}.toml"
                rpath.write_text(toml_txt, encoding="utf-8")
                pmf["sources"][reg_name]["blake3"] = blake3_file(rpath)

            shutil.copytree(fdir / "golden_blocks", pdir / "data/fixtures/bd-385/golden_blocks")
            pmf_path = pdir / "manifest.json"
            pmf_path.write_text(json.dumps(pmf, indent=2) + "\n", encoding="utf-8")
            pchk = check_manifest(pmf_path, root=pdir, dest_root=repo_root)
            got_digests = {v["id"]: v["rendered_digest"] for v in pchk["views"]}
            if pchk["verdict"] != "PASS" or got_digests != base_view_digests:
                perm_ok = False
                perm_err = f"trial={trial} verdict={pchk['verdict']} diags={pchk['diagnostics']}"
                break
        check("property.input_row_permutation_invariance_21_trials", perm_ok, perm_err)

    # 8. Unit: golden_pins.json completeness + FILTER_SCOPE_INVALID, SECTION_MISMATCH, MARKER_UNREGISTERED, SOURCE_DIGEST_MISMATCH
    pins_path = fdir / "golden_pins.json"
    if pins_path.is_file():
        pins_doc = json.loads(pins_path.read_text(encoding="utf-8"))
        pinned_map = pins_doc.get("pinned_files", {})
        disk_files = {
            str(p.relative_to(repo_root))
            for p in fdir.rglob("*")
            if p.is_file() and p.name != "golden_pins.json"
        }
        disk_files.add("planning/tools/plan_render_manifest.json")
        pin_errs: list[str] = []
        for rel in sorted(disk_files - set(pinned_map.keys())):
            pin_errs.append(f"unpinned:{rel}")
        for rel, exp_dig in sorted(pinned_map.items()):
            fp = repo_root / rel
            if not fp.is_file():
                pin_errs.append(f"missing:{rel}")
            elif blake3_file(fp) != exp_dig:
                pin_errs.append(f"mismatch:{rel}")
        check(
            "golden.all_pinned_files_verified",
            not pin_errs and len(pinned_map) >= 38,
            f"pin_errs={pin_errs} count={len(pinned_map)}",
        )
    else:
        check("golden.all_pinned_files_verified", False, "golden_pins.json missing")

    inv_flt = validate_filter_and_scope("gates", "stage:M99", "§52.3.1", "mem.md")
    check(
        "unit.filter_scope_invalid_rejected",
        inv_flt is not None and inv_flt.id == "FILTER_SCOPE_INVALID",
        f"got {inv_flt}",
    )

    with tempfile.TemporaryDirectory(prefix="bd385-guards-") as gtd:
        gpath = pathlib.Path(gtd)
        # SECTION_MISMATCH: move flags block under heading ### 9.9
        bad_sec_dir = gpath / "bad_sec"
        shutil.copytree(fdir / "docs", bad_sec_dir / "data/fixtures/bd-385/docs")
        fl_doc = bad_sec_dir / "data/fixtures/bd-385/docs/sec_06_flags.md"
        fl_doc.write_text(
            fl_doc.read_text(encoding="utf-8").replace("### 6.5 Hard-false flags", "### 9.9 Wrong section"),
            encoding="utf-8",
        )
        r_sec = check_manifest(manifest_path, root=repo_root, dest_root=bad_sec_dir)
        check(
            "unit.section_mismatch_isolated",
            len(r_sec["diagnostics"]) == 1 and r_sec["diagnostics"][0]["id"] == "SECTION_MISMATCH",
            f"got {r_sec['diagnostics']}",
        )

        # MARKER_UNREGISTERED: inject undeclared generated block in sec_06_flags.md
        unreg_dir = gpath / "unreg"
        shutil.copytree(fdir / "docs", unreg_dir / "data/fixtures/bd-385/docs")
        u_doc = unreg_dir / "data/fixtures/bd-385/docs/sec_06_flags.md"
        u_doc.write_text(
            u_doc.read_text(encoding="utf-8") + "\n<!-- generated: open all -->\n| a |\n<!-- end generated -->\n",
            encoding="utf-8",
        )
        r_unreg = check_manifest(manifest_path, root=repo_root, dest_root=unreg_dir)
        check(
            "unit.marker_unregistered_isolated",
            len(r_unreg["diagnostics"]) == 1 and r_unreg["diagnostics"][0]["id"] == "MARKER_UNREGISTERED",
            f"got {r_unreg['diagnostics']}",
        )

        # SOURCE_DIGEST_MISMATCH: corrupt source digest pin in manifest
        bad_src_mf = copy.deepcopy(json.loads(manifest_path.read_text(encoding="utf-8")))
        bad_src_mf["sources"]["flags"]["blake3"] = "blake3:" + ("0" * 64)
        bad_src_path = gpath / "bad_src_manifest.json"
        bad_src_path.write_text(json.dumps(bad_src_mf, indent=2) + "\n", encoding="utf-8")
        r_src = check_manifest(bad_src_path, root=repo_root)
        check(
            "unit.source_digest_mismatch_isolated",
            len(r_src["diagnostics"]) == 1 and r_src["diagnostics"][0]["id"] == "SOURCE_DIGEST_MISMATCH",
            f"got {r_src['diagnostics']}",
        )

        # 385.2: fixture manifest claiming source_mode="authored" MUST FAIL with SOURCE_MODE_MISMATCH
        fake_auth_mf = copy.deepcopy(json.loads(manifest_path.read_text(encoding="utf-8")))
        fake_auth_mf["source_mode"] = "authored"
        fake_auth_path = gpath / "fake_authored_manifest.json"
        fake_auth_path.write_text(json.dumps(fake_auth_mf, indent=2) + "\n", encoding="utf-8")
        r_fake_auth = check_manifest(fake_auth_path, root=repo_root)
        check(
            "unit.source_mode_fixture_masquerade_rejected",
            r_fake_auth["verdict"] == "FAIL"
            and r_fake_auth["source_mode"] == "fixture"
            and r_fake_auth["declared_source_mode"] == "authored"
            and len(r_fake_auth["diagnostics"]) == 1
            and r_fake_auth["diagnostics"][0]["id"] == "SOURCE_MODE_MISMATCH",
            f"got mode={r_fake_auth.get('source_mode')} diags={r_fake_auth.get('diagnostics')}",
        )

        # 385.2: genuine authored-layout tree (registries/*.toml with non-fixture version, docs/*.md) PASSES as authored
        auth_root = gpath / "authored_tree"
        (auth_root / "registries").mkdir(parents=True, exist_ok=True)
        shutil.copytree(fdir / "docs", auth_root / "docs")
        shutil.copytree(fdir / "golden_blocks", auth_root / "golden_blocks")
        real_auth_mf = copy.deepcopy(json.loads(manifest_path.read_text(encoding="utf-8")))
        real_auth_mf["source_mode"] = "authored"
        for reg_name in ("flags", "refusals", "gates", "open"):
            src_txt = (fdir / "registries" / f"{reg_name}.toml").read_text(encoding="utf-8").replace(
                'version = "0.1.0-fixture"', 'version = "1.0.0"'
            )
            dst_reg = auth_root / "registries" / f"{reg_name}.toml"
            dst_reg.write_text(src_txt, encoding="utf-8")
            real_auth_mf["sources"][reg_name] = {
                "path": f"registries/{reg_name}.toml",
                "blake3": blake3_file(dst_reg),
            }
        for v in real_auth_mf["views"]:
            v["destination"] = v["destination"].replace("data/fixtures/bd-385/docs/", "docs/")
            v["expected_bytes_path"] = v["expected_bytes_path"].replace(
                "data/fixtures/bd-385/golden_blocks/", "golden_blocks/"
            )
        real_auth_path = auth_root / "manifest.json"
        real_auth_path.write_text(json.dumps(real_auth_mf, indent=2) + "\n", encoding="utf-8")
        r_real_auth = check_manifest(real_auth_path, root=auth_root)
        check(
            "unit.source_mode_authored_distinguished",
            r_real_auth["verdict"] == "PASS"
            and r_real_auth["source_mode"] == "authored"
            and r_real_auth["declared_source_mode"] == "authored"
            and len(r_real_auth["diagnostics"]) == 0,
            f"got mode={r_real_auth.get('source_mode')} verdict={r_real_auth.get('verdict')} diags={r_real_auth.get('diagnostics')}",
        )

        # 385.1: null/omitted expected_digest MUST FAIL with EXPECTED_DIGEST_MISSING AND still compare expected_bytes_path
        null_dig_mf = copy.deepcopy(
            json.loads((fdir / "negatives/manifests/changed_rule_same_id.json").read_text(encoding="utf-8"))
        )
        for v in null_dig_mf["views"]:
            if v["registry"] == "gates":
                v["destination"] = f"{FIXTURE_DOC_ROOT}/{FIXTURE_VIEW_ROSTER[v['id']][0]}"
            if v["id"] == "gates.sec_52_3_all":
                v["expected_digest"] = None
        null_dig_path = gpath / "null_digest_manifest.json"
        null_dig_path.write_text(json.dumps(null_dig_mf, indent=2) + "\n", encoding="utf-8")
        null_out = gpath / "null_digest_out"
        render_manifest(null_dig_path, root=repo_root, out_dir=null_out)
        r_null = check_manifest(null_dig_path, root=repo_root, dest_root=null_out)
        null_ids = sorted(d["id"] for d in r_null["diagnostics"])
        check(
            "unit.expected_digest_null_rejected_and_golden_compared",
            r_null["verdict"] == "FAIL"
            and "EXPECTED_DIGEST_MISSING" in null_ids
            and "RULE_DRIFT_SAME_ID" in null_ids,
            f"expected EXPECTED_DIGEST_MISSING + RULE_DRIFT_SAME_ID, got {null_ids}",
        )

        # 385.3: omitted expected_bytes_path + row deletion + re-render MUST emit MANIFEST_DIGEST_DRIFT (never self-compare to RULE_DRIFT_SAME_ID)
        del_dir = gpath / "deleted_row"
        del_reg = del_dir / "data/fixtures/bd-385/registries"
        del_reg.mkdir(parents=True, exist_ok=True)
        for name in ("flags.toml", "refusals.toml", "open.toml"):
            shutil.copy2(fdir / "registries" / name, del_reg / name)
        g_doc = tomllib.loads((fdir / "registries/gates.toml").read_text(encoding="utf-8"))
        g_rows = [r for r in g_doc["gate"] if r["id"] != "GATE-PHYS-THRU"]
        (del_reg / "gates.toml").write_text(
            _serialize_toml_table_array(
                {"schema": g_doc["schema"], "registry": g_doc["registry"], "version": g_doc["version"]},
                "gate",
                g_rows,
            ),
            encoding="utf-8",
        )
        shutil.copytree(fdir / "docs", del_dir / "data/fixtures/bd-385/docs")
        shutil.copytree(fdir / "golden_blocks", del_dir / "data/fixtures/bd-385/golden_blocks")
        del_mf = copy.deepcopy(json.loads(manifest_path.read_text(encoding="utf-8")))
        del_mf["sources"]["gates"]["blake3"] = blake3_file(del_reg / "gates.toml")
        for v in del_mf["views"]:
            if v["id"] == "gates.sec_52_3_all":
                v.pop("expected_bytes_path", None)
        del_mf_path = del_dir / "manifest.json"
        del_mf_path.write_text(json.dumps(del_mf, indent=2) + "\n", encoding="utf-8")
        del_out = gpath / "deleted_row_out"
        render_manifest(del_mf_path, root=del_dir, out_dir=del_out)
        r_del = check_manifest(del_mf_path, root=del_dir, dest_root=del_out)
        del_diags = [d for d in r_del["diagnostics"] if d["registry"] == "gates" and d["filter"] == "all"]
        check(
            "unit.omitted_expected_bytes_path_no_self_compare",
            len(del_diags) == 1
            and del_diags[0]["id"] == "MANIFEST_DIGEST_DRIFT"
            and del_diags[0].get("first_divergent_row") is None
            and del_diags[0].get("row_id") is None,
            f"expected MANIFEST_DIGEST_DRIFT without fake row 1, got {del_diags}",
        )

        # 385.3: header (offset 0) and separator (offset 1) divergence report row=0 and exact file lines
        hdr_dir = gpath / "hdr_sep"
        shutil.copytree(fdir / "docs", hdr_dir / "data/fixtures/bd-385/docs")
        f_doc = hdr_dir / "data/fixtures/bd-385/docs/sec_06_flags.md"
        orig_fl = f_doc.read_text(encoding="utf-8")
        f_doc.write_text(orig_fl.replace("|---|---|---|---|\n", "|---|:---:|---|---|\n", 1), encoding="utf-8")
        r_sep = check_manifest(manifest_path, root=repo_root, dest_root=hdr_dir)
        sep_d = r_sep["diagnostics"]
        check(
            "unit.header_separator_divergence_row_zero",
            len(sep_d) == 1
            and sep_d[0]["id"] == "HAND_EDIT_DRIFT"
            and sep_d[0]["first_divergent_row"] == 0
            and sep_d[0]["line"] == 9,
            f"expected HAND_EDIT_DRIFT row=0 line=9, got {sep_d}",
        )

        # 385.4: DUPLICATE_VIEW_TARGET catches normalized `./` path prefix
        dup_dot_mf = copy.deepcopy(json.loads(manifest_path.read_text(encoding="utf-8")))
        dup_entry = copy.deepcopy(dup_dot_mf["views"][0])
        dup_entry["id"] = "flags.sec_6_5_dot_alias"
        dup_entry["destination"] = "./" + dup_entry["destination"]
        dup_dot_mf["views"].append(dup_entry)
        dup_dot_path = gpath / "dup_dot_manifest.json"
        dup_dot_path.write_text(json.dumps(dup_dot_mf, indent=2) + "\n", encoding="utf-8")
        r_dup_dot = check_manifest(dup_dot_path, root=repo_root)
        check(
            "unit.duplicate_view_target_normalized_dot_slash",
            len(r_dup_dot["diagnostics"]) == 1
            and r_dup_dot["diagnostics"][0]["id"] == "DUPLICATE_VIEW_TARGET",
            f"got {r_dup_dot['diagnostics']}",
        )

        # 385.4: non-`section:` filters must enforce canonical home sections
        nonsec_ok = True
        nonsec_err = ""
        for reg_n, flt_n, bad_sec in [
            ("flags", "all", "§99.9"),
            ("refusals", "live", "§99.9"),
            ("refusals", "tombstones", "§99.9"),
            ("gates", "all", "§99.9"),
            ("gates", "stage:M0", "§99.9"),
            ("open", "all", "§99.9"),
        ]:
            d = validate_filter_and_scope(reg_n, flt_n, bad_sec, "mem.md")
            if d is None or d.id != "FILTER_SCOPE_MISMATCH":
                nonsec_ok = False
                nonsec_err = f"({reg_n}, {flt_n}, {bad_sec}) -> {d}"
                break
        check("unit.non_section_filters_enforce_home_section", nonsec_ok, nonsec_err)

        # 385.4: normative §0.7 four-family floor fires even when manifest required_views[] is emptied
        floor_ok = True
        floor_err = ""
        base_views = json.loads(manifest_path.read_text(encoding="utf-8"))["views"]
        for drop_label, keep_pred in [
            ("drop_flags", lambda v: not (v["registry"] == "flags" and v["filter"] == "all")),
            ("drop_refusals_live_keep_tombstones", lambda v: not (v["registry"] == "refusals" and v["filter"] == "live")),
            ("drop_gates_all", lambda v: not (v["registry"] == "gates" and v["filter"] == "all")),
            ("drop_gates_filtered", lambda v: not (v["registry"] == "gates" and v["filter"] != "all")),
            ("drop_open_all", lambda v: not (v["registry"] == "open" and v["filter"] == "all")),
            ("drop_open_filtered", lambda v: not (v["registry"] == "open" and v["filter"] != "all")),
        ]:
            f_diags = _check_required_views({"required_views": []}, [v for v in base_views if keep_pred(v)])
            if not any(d.id == "MISSING_REQUIRED_VIEW" for d in f_diags):
                floor_ok = False
                floor_err = f"{drop_label} produced {f_diags}"
                break
        check("unit.four_family_floor_without_required_views", floor_ok, floor_err)

        # Remove an entire destination from both manifest arrays. The checker
        # must still scan it and diagnose the two missing required views.
        combined = f"{FIXTURE_DOC_ROOT}/sec_06_combined_views.md"
        omitted = json.loads(manifest_path.read_text(encoding="utf-8"))
        omitted["views"] = [v for v in omitted["views"] if v["destination"] != combined]
        omitted["required_views"] = [v for v in omitted["required_views"] if v["section"] not in {"§6.13", "§6.14"}]
        omitted_manifest = gpath / "omitted_destination.json"
        omitted_manifest.write_text(canonical_json(omitted), encoding="utf-8")
        omitted_report = check_manifest(omitted_manifest, root=repo_root)
        expected_omissions = {
            ("MISSING_REQUIRED_VIEW", combined, "§6.13", "gates", "section:§6"),
            ("MISSING_REQUIRED_VIEW", combined, "§6.14", "open", "section:§6"),
        }
        diagnostic_fields = ("id", "destination", "section", "registry", "filter")
        omissions = [tuple(d[k] for k in diagnostic_fields) for d in omitted_report["diagnostics"]]
        check(
            "negative.omitted_pinned_views_and_destination",
            omitted_report["verdict"] == "FAIL"
            and omitted_report["destinations"].get(combined) == blake3_file(repo_root / combined)
            and len(omissions) == 2 and set(omissions) == expected_omissions,
            f"got {omitted_report}",
        )
        missing_root = gpath / "missing_pinned_destination"
        (missing_root / FIXTURE_DOC_ROOT).mkdir(parents=True)
        for name in chk["destinations"].keys() - {combined}:
            shutil.copy2(repo_root / name, missing_root / name)
        missing_report = check_manifest(omitted_manifest, root=repo_root, dest_root=missing_root)
        check(
            "negative.omitted_pinned_destination_is_required_on_disk",
            missing_report["verdict"] == "FAIL"
            and any(d["id"] == "DESTINATION_MISSING" and d["destination"] == combined
                    for d in missing_report["diagnostics"]),
            f"got {missing_report['diagnostics']}",
        )
        relocated_root = gpath / "relocated_pin"
        shutil.copytree(fdir / "docs", relocated_root / FIXTURE_DOC_ROOT)
        relocated = f"{FIXTURE_DOC_ROOT}/renamed_combined.md"
        shutil.copy2(repo_root / combined, relocated_root / relocated)
        relocated_doc = json.loads(manifest_path.read_text(encoding="utf-8"))
        for view in relocated_doc["views"]:
            if view["destination"] == combined:
                view["destination"] = relocated
        relocated_manifest = gpath / "relocated_pin.json"
        relocated_manifest.write_text(canonical_json(relocated_doc), encoding="utf-8")
        relocated_report = check_manifest(relocated_manifest, root=repo_root, dest_root=relocated_root)
        relocated_expected = {("REQUIRED_VIEW_TARGET_MISMATCH", *d[1:]) for d in expected_omissions}
        relocated_found = [tuple(d[k] for k in diagnostic_fields) for d in relocated_report["diagnostics"]]
        check(
            "negative.pinned_views_cannot_move_to_identical_file",
            relocated_report["verdict"] == "FAIL"
            and len(relocated_found) == 2 and set(relocated_found) == relocated_expected,
            f"got {relocated_report['diagnostics']}",
        )

        # 385.4: CommonMark fence tracking (odd inner fence inside 4-backtick or tilde outer) never hides markers
        fence_ok = True
        fence_err = ""
        for fname, fpayload in [
            (
                "four_backtick_single_three",
                "\n````markdown\nSingle 3-backtick line inside 4-backtick fence:\n```\n````\n"
                "\n<!-- generated: open all -->\n| sneaky |\n<!-- end generated -->\n",
            ),
            (
                "tilde_single_backtick",
                "\n~~~text\nSingle backtick line inside tilde fence:\n```\n~~~\n"
                "\n<!-- generated: open all -->\n| sneaky |\n<!-- end generated -->\n",
            ),
        ]:
            f_sub = gpath / f"fence_{fname}"
            shutil.copytree(fdir / "docs", f_sub / "data/fixtures/bd-385/docs")
            f_doc_p = f_sub / "data/fixtures/bd-385/docs/sec_06_flags.md"
            f_doc_p.write_text(f_doc_p.read_text(encoding="utf-8") + fpayload, encoding="utf-8")
            r_fence = check_manifest(manifest_path, root=repo_root, dest_root=f_sub)
            if not (len(r_fence["diagnostics"]) == 1 and r_fence["diagnostics"][0]["id"] == "MARKER_UNREGISTERED"):
                fence_ok = False
                fence_err = f"{fname}: got {r_fence['diagnostics']}"
                break
        check("unit.fence_toggle_4_backticks_does_not_hide_marker", fence_ok, fence_err)

    # 9. Isolated pinned negative fixtures (each must trip ONLY its exact target diagnostic!)
    neg_manifest_path = fdir / "negatives/index.json"
    if neg_manifest_path.is_file():
        neg_index = json.loads(neg_manifest_path.read_text(encoding="utf-8"))
        for case in neg_index.get("cases", []):
            cid = case["id"]
            mf_rel = case["manifest"]
            root_rel = case.get("root", ".")
            dest_root_rel = case.get("dest_root", ".")
            exp_diag = case["expected_diagnostic"]
            exp_dest = case.get("expected_destination")
            exp_row_id = case.get("expected_row_id")
            rep = check_manifest(
                repo_root / mf_rel,
                root=repo_root / root_rel,
                dest_root=repo_root / dest_root_rel,
            )
            diags = rep["diagnostics"]
            ok = (
                rep["verdict"] == "FAIL"
                and len(diags) == 1
                and diags[0]["id"] == exp_diag
                and (exp_dest is None or diags[0].get("destination") == exp_dest)
                and (exp_row_id is None or diags[0].get("row_id") == exp_row_id)
            )
            check(
                f"negative.{cid}",
                ok,
                f"expected single {exp_diag} (dest={exp_dest}, row_id={exp_row_id}), got {diags}",
            )
    else:
        failures.append(f"negative.index_missing: {neg_manifest_path} not found")

    return {
        "check": "plan_render.self_test",
        "source_mode": "fixture",
        "cases_passed": len(passed),
        "cases_failed": len(failures),
        "passed": passed,
        "failures": failures,
        "verdict": "PASS" if not failures else "FAIL",
    }


# ---------------------------------------------------------------------------
# CLI entrypoint
# ---------------------------------------------------------------------------


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description="Deterministic pre-freeze registry-table renderer and checker (BD-385)."
    )
    parser.add_argument("--self-test", action="store_true", help="Run built-in unit, property, golden, and negative suite")
    parser.add_argument("--root", type=pathlib.Path, default=DEFAULT_REPO_ROOT, help="Repository / source root")
    parser.add_argument("--json", action="store_true", help="Emit canonical JSON report on stdout")

    sub = parser.add_subparsers(dest="cmd")
    for cmd_name in ("check", "render"):
        sp = sub.add_parser(cmd_name)
        sp.add_argument("--manifest", type=pathlib.Path, default=DEFAULT_MANIFEST)
        sp.add_argument("--root", type=pathlib.Path, default=DEFAULT_REPO_ROOT)
        sp.add_argument("--dest-root", type=pathlib.Path, default=None)
        if cmd_name == "render":
            sp.add_argument("--out-dir", type=pathlib.Path, default=None)
        sp.add_argument("--json", action="store_true")

    args = parser.parse_args(argv)
    try:
        if args.self_test:
            report = run_self_test(args.root.resolve())
            if args.json:
                print(canonical_json(report))
            else:
                print(
                    f"plan_render --self-test: {report['verdict']} "
                    f"(passed={report['cases_passed']}, failed={report['cases_failed']})"
                )
                for f in report["failures"]:
                    print(f"  FAIL: {f}", file=sys.stderr)
            return 0 if report["verdict"] == "PASS" else 1

        if args.cmd == "check":
            report = check_manifest(
                args.manifest.resolve(),
                root=args.root.resolve(),
                dest_root=args.dest_root.resolve() if args.dest_root else None,
            )
        elif args.cmd == "render":
            report = render_manifest(
                args.manifest.resolve(),
                root=args.root.resolve(),
                dest_root=args.dest_root.resolve() if args.dest_root else None,
                out_dir=args.out_dir.resolve() if args.out_dir else None,
            )
        else:
            parser.print_help(sys.stderr)
            return 2

        if args.json:
            print(canonical_json(report))
        else:
            print(
                f"plan_render {args.cmd} [source_mode={report['source_mode']}]: {report['verdict']} "
                f"(views={len(report['views'])}, diagnostics={len(report['diagnostics'])})"
            )
            for d in report["diagnostics"]:
                loc = f"{d.get('destination') or '-'}:{d.get('line') or '-'}"
                print(
                    f"  DIAG [{d['id']}] {loc} ({d.get('section') or '-'} "
                    f"{d.get('registry') or '-'} {d.get('filter') or '-'}): {d['detail']}",
                    file=sys.stderr,
                )
        return 0 if report["verdict"] == "PASS" else 1
    except Exception as exc:  # noqa: BLE001
        print(f"plan_render: input/usage error: {exc}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
