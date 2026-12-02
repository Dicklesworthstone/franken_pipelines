#!/usr/bin/env python3
"""plan_lint.py: lint the franken_pipelines plan, drafts, registries, and docs/ (BD-009; IW-01).

Usage:
    plan_lint.py [--source auto|bootstrap|toml] [--registry PATH] [--toml-dir DIR]
                 [--plan PATH] [--spine PATH] [--no-spine] [--remap-applied KEYS]
                 [--check-remaps] [--render-manifest PATH] [--render-root DIR]
                 [--render-dest-root DIR] [--require-lmeaning] [--require-reg-parity]
                 [--list-lmeaning] [--all-numbers] [--quiet] FILE [FILE ...]
    plan_lint.py --check-scope SCOPE_TOML [--root DIR] [--json]
    plan_lint.py --self-test [--root DIR] [--json]

Output is NDJSON on stdout. Each finding is one line:
    {"check": "...", "severity": "error|warning", "file": "...", "line": N, "msg": "...", ...}
The last line is {"summary": {...}} with source_mode, input_digests, canonical_codes,
sec76_codes, lmeaning_pairs, warning_baseline, and counts by check, severity and file.

Exit status: 0 when no error-class finding exists, 1 when at least one does, 2 on a usage or input error.

Checks (severity):
    REF-UNKNOWN         error    FPLINE-REF-nnn / REF-nnn not in the canonical refusal table
    REF-TOMBSTONED      error    a retired code is cited (names its replacement)
    REF-REMAP           error    a code requiring per-file renumbering under the REMAP table
    REF-DUP-DEF         error    a refusal code defined more than once
    ID-DUP-DEF          error    a GATE-/KILL-/KA-/INV-/OPEN- id defined more than once
    WORD-BANNED         error    S1 banned words ("robustness" is a warning)
    FPIPE               error    `fpipe`/`FPIPE` leftovers (warning inside a path or D-32 clash/ban note)
    ADMIN-MINT          error    `fpline admin token mint` (canonical verb is `fpline auth mint`)
    KEY-GRAMMAR         error    non-canonical `fpline1:` key, legacy `fpl1:`, retired `post` / `already_recorded`
    XREF-BROKEN         error    a §N reference that is not a heading in the file set (nor in spine)
    XREF-NOT-IN-SET     warning  a §N reference to a planned spine section not in this file set
    NUM-UNLABELLED      warning  heuristic: unlabelled numbers without [FACT]/[DESIGN]/[HYP]/[TARGET]/[OPEN]
    VERB-NONCANON       error    non-canonical `fpline ...` verb form (non-suppressible)
    CRATE-NONCANON      error    `fpline-*` crate name outside the 75 canonical crates (non-suppressible)
    FLAG-NONCANON       error    hard-false flag spelling outside the ten D-02 flags (non-suppressible)
    LMEANING-UNDECIDED  error    L-MEANING pair lacking a dated §0.8 disposition or parent link (non-suppressible)
    GEN-HAND-EDIT       error    generated marker block drift/hand-edit via plan_render.py (non-suppressible)
    OWNER-DRIFT         error    restated owning statement diverging from its owner (non-suppressible)
    REG-PARITY          error    per-code number/name/exit mismatch between active source and §7.6 (non-suppressible)
    REG-DUP-CODE        error    duplicate refusal code row in active registry or §7.6 (non-suppressible)
    SCOPE-UNCLASSIFIED  error    markdown file under covered roots matched neither include nor exclude (non-suppressible)

Suppression: `<!-- plan-lint: allow CHECK[,CHECK] -->` applies only to legacy checks,
NEVER to the BD-009 error checks above.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import pathlib
import re
import sys
import tempfile
import tomllib
from collections import Counter, defaultdict
from typing import Any

HERE = os.path.dirname(os.path.abspath(__file__))
REPO_ROOT = os.path.normpath(os.path.join(HERE, "..", ".."))
DEFAULT_REGISTRY = os.path.normpath(os.path.join(HERE, "..", "draft", "REGISTRIES.md"))
DEFAULT_TOML_DIR = os.path.normpath(os.path.join(REPO_ROOT, "registries"))
DEFAULT_SPINE = os.path.normpath(os.path.join(HERE, "..", "PLAN_SPINE.md"))
DEFAULT_PLAN = os.path.normpath(os.path.join(REPO_ROOT, "COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md"))

if HERE not in sys.path:
    sys.path.insert(0, HERE)
import plan_render  # noqa: E402

ERROR, WARNING = "error", "warning"

NON_SUPPRESSIBLE_CHECKS = frozenset({
    "VERB-NONCANON",
    "CRATE-NONCANON",
    "FLAG-NONCANON",
    "LMEANING-UNDECIDED",
    "GEN-HAND-EDIT",
    "OWNER-DRIFT",
    "REG-PARITY",
    "REG-DUP-CODE",
    "SCOPE-UNCLASSIFIED",
})

DEFAULT_SCOPE = os.path.normpath(os.path.join(HERE, "plan_lint_scope.toml"))

REQUIRED_TOML_REGISTRIES = ("refusals.toml", "verbs.toml", "ids.toml", "flags.toml", "gates.toml")

# Exemptions specified by BD-009 for CRATE-NONCANON
EXEMPT_FPLINE_TOKENS = frozenset({"fpline-v1", "fpline-scored", "fpline-gym"})

# Historical warning baseline documented in BD-009
WARNING_BASELINE_ASSEMBLED = {"FPIPE": 9, "NUM-UNLABELLED_records": 1}

# ---------------------------------------------------------------------------------------------------------------
# Digest & Markdown helpers
# ---------------------------------------------------------------------------------------------------------------


def file_digests(path: str) -> dict[str, str]:
    raw = pathlib.Path(path).read_bytes()
    return {
        "sha256": hashlib.sha256(raw).hexdigest(),
        "blake3": plan_render.blake3_bytes(raw),
    }


FENCE_OPEN_RE = re.compile(r"^\s*(`{3,}|~{3,})(.*)$")
FENCE_CLOSE_RE = re.compile(r"^\s*(`{3,}|~{3,})\s*$")
INLINE_CODE_RE = re.compile(r"`[^`]*`")
SUPPRESS_RE = re.compile(r"<!--\s*plan-lint:\s*allow\s+([A-Z0-9_,\s-]+?)\s*-->")


class Doc:
    """One markdown file, with per-line flags for CommonMark fenced code."""

    def __init__(self, path: str):
        self.path = path
        self.name = os.path.basename(path)
        self.key = file_key(self.name)
        with open(path, encoding="utf-8") as fh:
            self.text = fh.read()
        self.lines = self.text.split("\n")
        self.in_fence: list[bool] = []
        open_char: str | None = None
        open_len = 0
        for line in self.lines:
            if open_char is None:
                m_open = FENCE_OPEN_RE.match(line)
                if m_open:
                    delim, info = m_open.group(1), m_open.group(2)
                    # CommonMark §4.5: backtick fence info strings may not contain backticks.
                    if not (delim[0] == "`" and "`" in info):
                        open_char = delim[0]
                        open_len = len(delim)
                        self.in_fence.append(True)
                        continue
                self.in_fence.append(False)
            else:
                self.in_fence.append(True)
                m_close = FENCE_CLOSE_RE.match(line)
                if m_close:
                    delim = m_close.group(1)
                    if delim[0] == open_char and len(delim) >= open_len:
                        open_char = None
                        open_len = 0
        self.suppress: dict[int, set[str]] = defaultdict(set)
        for i, line in enumerate(self.lines):
            for m in SUPPRESS_RE.finditer(line):
                checks = {c.strip() for c in m.group(1).split(",") if c.strip()}
                self.suppress[i + 1] |= checks
                self.suppress[i + 2] |= checks

        roman = {"0": "P0", "I": "P1", "II": "P2", "III": "P3", "IV": "P4", "V": "P5", "VI": "P6", "VII": "P7",
                 "VIII": "P8"}
        self.part_keys: list[str] = []
        cur = self.key
        assembled = not re.match(r"^P\d", self.key)
        for i, line in enumerate(self.lines):
            if assembled and not self.in_fence[i]:
                mp = re.match(r"^# PART ([0IVX]+)\b", line)
                if mp:
                    cur = roman.get(mp.group(1), cur)
                elif line.startswith("# APPENDICES"):
                    cur = "P9"
            self.part_keys.append(cur)

    def part_at(self, lineno: int) -> str:
        return self.part_keys[lineno - 1] if 0 < lineno <= len(self.part_keys) else self.key

    def suppressed(self, lineno: int, check: str) -> bool:
        if check in NON_SUPPRESSIBLE_CHECKS:
            return False
        return check in self.suppress.get(lineno, ())


def file_key(name: str) -> str:
    base = os.path.splitext(name)[0]
    return base.split("_", 1)[0]


def split_row(line: str) -> list[str] | None:
    """Cells of a markdown table row, or None when the line is not a row."""
    s = line.strip()
    if not s.startswith("|"):
        return None
    s = s[1:]
    if s.endswith("|"):
        s = s[:-1]
    cells, buf, depth, esc = [], [], 0, False
    for ch in s:
        if esc:
            buf.append(ch)
            esc = False
            continue
        if ch == "\\":
            buf.append(ch)
            esc = True
            continue
        if ch == "`":
            depth ^= 1
        if ch == "|" and depth == 0:
            cells.append("".join(buf).strip())
            buf = []
        else:
            buf.append(ch)
    cells.append("".join(buf).strip())
    return cells


def is_separator(cells: list[str]) -> bool:
    return all(re.fullmatch(r":?-{2,}:?", c.replace(" ", "")) or c == "" for c in cells) and any(cells)


def tables(lines: list[str]):
    """Yield (start_lineno, header_cells, [(lineno, cells), ...]) for every pipe table."""
    i, n = 0, len(lines)
    while i < n:
        cells = split_row(lines[i])
        if cells is not None and i + 1 < n:
            sep = split_row(lines[i + 1])
            if sep is not None and is_separator(sep):
                header = cells
                rows = []
                j = i + 2
                while j < n:
                    rc = split_row(lines[j])
                    if rc is None:
                        break
                    rows.append((j + 1, rc))
                    j += 1
                yield (i + 1, header, rows)
                i = j
                continue
        i += 1


def clean_cell(c: str) -> str:
    return c.replace("**", "").replace("`", "").strip()


# ---------------------------------------------------------------------------------------------------------------
# Shared Verb & Exit Parsing Helpers
# ---------------------------------------------------------------------------------------------------------------

CODE_RE = re.compile(r"FPLINE-REF-(\d{3})")


def _norm_exit(val: Any) -> str:
    if isinstance(val, int):
        return str(val)
    s = str(val).strip().lower()
    s = s.replace(" or ", "/").replace(" and ", "/").replace(" ", "")
    if s in ("0/8", "8/0"):
        return "0/8"
    return s


def _parse_verb_cell(col0: str) -> set[tuple[str, ...]]:
    """Expand backticked canonical CLI verb forms in a §2.2 or §44.3 Canonical column cell."""
    out: set[tuple[str, ...]] = set()
    last_noun: str | None = None
    last_prefix: list[str] | None = None
    standalone_nouns = {
        "explain", "doctor", "robot-docs", "case", "stack", "lane", "units", "time",
        "anchor", "log", "replay", "watch", "gate", "reg", "company", "question",
        "workflow", "memo", "org", "open", "sufficiency", "sim", "assay", "effect",
        "world", "principal", "wall", "auth", "claim", "legal", "filing", "forecast",
        "calibration", "monitor", "refclass", "obligation", "repair", "cert", "packet",
        "alignment", "linepack", "prover", "hub", "firm", "gasday", "batch", "tariff",
        "ratebase", "cushion", "cryo", "pigtrap", "girth", "hoop", "console", "tailboard",
        "blowdown", "books", "manifold", "openseason", "dealroom", "stamp", "gym", "survey",
        "oracle",
    }
    for bt in re.findall(r"`([^`]+)`", col0):
        s = bt.replace(r"\|", "|").strip()
        if s.startswith("--"):
            continue
        if s == "fpline":
            out.add(())
            continue
        has_fpline = s.startswith("fpline ")
        if has_fpline:
            s = s[len("fpline "):]
        toks: list[str] = []
        for p in s.split():
            if p.startswith("-") or p.startswith("<") or p.startswith("[") or p.startswith("{"):
                break
            if re.fullmatch(r"[a-z][a-z0-9|_-]*", p):
                toks.append(p)
            else:
                break
        if not toks:
            continue
        if has_fpline:
            last_noun = toks[0]
            last_prefix = toks[:-1]
        else:
            if len(toks) == 1 and last_prefix:
                toks = list(last_prefix) + toks
            elif (
                len(toks) >= 2
                and last_noun is not None
                and toks[0] not in standalone_nouns
            ):
                toks = [last_noun] + toks
            else:
                last_noun = toks[0]
                last_prefix = toks[:-1]
        res: list[list[str]] = [[]]
        for t in toks:
            alts = [a for a in t.split("|") if a]
            res = [r + [a] for r in res for a in alts]
        for r in res:
            out.add(tuple(r))
    return out


def _extract_plan_44_3_verbs(lines: list[str]) -> set[tuple[str, ...]]:
    out: set[tuple[str, ...]] = set()
    in_44 = False
    for ln in lines:
        if ln.startswith("| Canonical | Class | Effect"):
            in_44 = True
            continue
        if in_44:
            cells = split_row(ln)
            if cells is None:
                break
            if is_separator(cells) or not cells:
                continue
            out |= _parse_verb_cell(cells[0])
    return out


# ---------------------------------------------------------------------------------------------------------------
# Registry (bootstrap REGISTRIES.md OR canonical registries/*.toml)
# ---------------------------------------------------------------------------------------------------------------


class Registry:
    def __init__(
        self,
        path: str,
        *,
        source_mode: str = "bootstrap",
        toml_dir: str | None = None,
        extra_verb_lines: list[str] | None = None,
    ):
        self.source_mode = source_mode
        self.path = path
        self.toml_dir = toml_dir
        self.input_digests: dict[str, dict[str, str]] = {}
        self.codes: dict[str, dict[str, Any]] = {}        # "101" -> {"code", "family", "name", "meaning", "owner", "exit"}
        self.tombstones: dict[str, str] = {}              # "381" -> replacement text
        self.remap: dict[tuple[str, str], tuple[str, str]] = {}
        self.lmeaning_pairs: list[dict[str, Any]] = []
        self.verbs: set[tuple[str, ...]] = set()
        self.verb_nouns: set[str] = set()
        self.verb_refusals: dict[tuple[str, ...], list[str]] = {}
        self.retired_verbs: dict[tuple[str, ...], str] = {}
        self.crates: set[str] = set()
        self.retired_crates: dict[str, str] = {}
        self.flags: set[str] = set()
        self.retired_flags: dict[str, str] = {}
        self.gates_count: int | None = None
        self.has_verb_table: bool = False
        self.duplicate_codes: list[dict[str, Any]] = []

        if source_mode == "toml":
            if not toml_dir:
                raise ValueError("--source toml requires --toml-dir")
            self._load_toml(toml_dir)
        else:
            self._load_bootstrap(path, extra_verb_lines=extra_verb_lines)

        if not self.codes:
            raise ValueError(f"no canonical refusal table found in {self.path}")
        self.verb_nouns = {t[0] for t in self.verbs if t}

    def _rel(self, p: str) -> str:
        try:
            return os.path.relpath(p, REPO_ROOT)
        except ValueError:
            return p

    def _load_bootstrap(self, path: str, extra_verb_lines: list[str] | None = None) -> None:
        self.input_digests[self._rel(path)] = file_digests(path)
        with open(path, encoding="utf-8") as fh:
            text = fh.read()
        lines = text.split("\n")

        # 1. Family default exits from §1.1 + lead ruling header ("exit code 7 for 6xx")
        fam_exits: dict[str, str] = {}
        if re.search(r"exit\s+code\s+7\s+for\s+6xx", text, re.I):
            fam_exits["6xx"] = "7"
        in_11 = False
        for ln in lines:
            if ln.startswith("### 1.1 "):
                in_11 = True
                continue
            if in_11 and ln.startswith("### "):
                break
            if in_11:
                cells = split_row(ln)
                if cells and not is_separator(cells):
                    c0 = clean_cell(cells[0])
                    mf = re.match(r"^(\dxx)\b.*?\((\d+)\b", c0)
                    if mf:
                        fam_exits[mf.group(1)] = mf.group(2)

        # 2. Per-code exit exceptions from §1.6 bullets
        exc_exits: dict[str, str] = {}
        in_16 = False
        for ln in lines:
            if ln.startswith("### 1.6 "):
                in_16 = True
                continue
            if in_16 and ln.startswith("## "):
                break
            if in_16:
                m_ex = re.search(r"Exit\s+(0\s+and\s+8|\d+)\s*:\s*([^.]+)", ln)
                if m_ex:
                    ex_val = _norm_exit(m_ex.group(1))
                    body = m_ex.group(2)
                    for rng in re.finditer(r"(\d{3})\s*[–-]\s*(\d{3})", body):
                        for c in range(int(rng.group(1)), int(rng.group(2)) + 1):
                            exc_exits[f"{c:03d}"] = ex_val
                    body_no_rng = re.sub(r"\d{3}\s*[–-]\s*\d{3}", "", body)
                    for sc in re.findall(r"\b(\d{3})\b", body_no_rng):
                        exc_exits[sc] = ex_val

        # 3. Marked tables: refusals, tombstones, remap
        marked: dict[str, int] = {}
        for idx, line in enumerate(lines):
            m = re.search(r"<!--\s*registry:([a-z]+)\s*-->", line)
            if m:
                marked.setdefault(m.group(1), idx)
        for name, start in marked.items():
            tab = None
            for t in tables(lines[start:]):
                tab = t
                break
            if tab is None:
                continue
            _, header, rows = tab
            hdr = [clean_cell(h).lower() for h in header]
            code_lines: dict[str, int] = {}
            for rel_lineno, cells in rows:
                abs_lineno = start + rel_lineno
                cells = [clean_cell(c) for c in cells]
                if name == "refusals":
                    m = CODE_RE.search(cells[0]) if cells else None
                    if m:
                        code = m.group(1)
                        row = dict(zip(hdr, cells))
                        fam = row.get("family", f"{code[0]}xx")
                        meaning = row.get("meaning", "")
                        # Effective exit: explicit row meaning override > §1.6 exception > §1.1 family default
                        eff_exit: str | None = None
                        if re.search(r"exit\s+0\b.*?\bor\s+8\b", meaning, re.I):
                            eff_exit = "0/8"
                        else:
                            m_row_ex = re.search(r"\bexit\s+(\d+)\b", meaning, re.I)
                            if m_row_ex:
                                eff_exit = m_row_ex.group(1)
                        if eff_exit is None:
                            eff_exit = exc_exits.get(code) or fam_exits.get(fam, "")
                        row["exit"] = _norm_exit(eff_exit)
                        if code in self.codes:
                            prev = self.codes[code]
                            self.duplicate_codes.append({
                                "code": code,
                                "source": self._rel(path),
                                "first_line": code_lines.get(code, 1),
                                "first_name": prev.get("name", ""),
                                "first_exit": prev.get("exit", ""),
                                "dup_line": abs_lineno,
                                "dup_name": row.get("name", ""),
                                "dup_exit": row.get("exit", ""),
                            })
                        else:
                            code_lines[code] = abs_lineno
                        self.codes[code] = row
                elif name == "tombstones":
                    m = CODE_RE.search(cells[0]) if cells else None
                    if m:
                        self.tombstones[m.group(1)] = cells[-1] if len(cells) > 1 else ""
                elif name == "remap":
                    if len(cells) < 3:
                        continue
                    old = CODE_RE.search(cells[1])
                    new = CODE_RE.search(cells[2])
                    if old:
                        self.remap[(cells[0], old.group(1))] = (
                            "FPLINE-REF-" + new.group(1) if new else cells[2],
                            cells[3] if len(cells) > 3 else "",
                        )

        # 4. L-MEANING pairs from §1.6
        self.lmeaning_pairs = self._parse_bootstrap_lmeaning(lines)

        # 5. Verbs from §2.2 + optional plan §44.3
        in_22 = False
        for ln in lines:
            if ln.startswith("### 2.2 "):
                in_22 = True
                self.has_verb_table = True
                continue
            if in_22 and ln.startswith("## 3."):
                break
            if in_22:
                cells = split_row(ln)
                if cells and not is_separator(cells) and clean_cell(cells[0]).lower() != "canonical":
                    row_verbs = _parse_verb_cell(cells[0])
                    self.verbs |= row_verbs
                    if len(cells) >= 6:
                        canon_lbl = clean_cell(cells[0])
                        for old_bt in re.findall(r"`([^`]+)`", cells[5]):
                            s = old_bt.replace("fpline ", "").strip()
                            toks = [t for t in s.split() if re.fullmatch(r"[a-z][a-z0-9_-]*", t)]
                            if len(toks) >= 2 and tuple(toks) not in self.verbs:
                                self.retired_verbs[tuple(toks)] = canon_lbl
                        # Derive verb-level refusal mirrors from §2.2 notes (e.g. FPLINE-REF-221 on tariff hazard run)
                        note_refs = list(dict.fromkeys(re.findall(r"\bFPLINE-REF-(\d{3})\b", cells[5])))
                        if note_refs:
                            for rv in row_verbs:
                                if rv:
                                    self.verb_refusals[rv] = note_refs
        # ADR-LEAD-03 explicitly retires `ledger` as a CLI noun -> `books`
        self.retired_verbs.setdefault(("ledger", "post"), "`fpline books slot prepare` (noun is `books`, ADR-LEAD-03)")
        self.retired_verbs.setdefault(("ledger",), "noun `books` (ADR-LEAD-03)")
        if extra_verb_lines:
            self.verbs |= _extract_plan_44_3_verbs(extra_verb_lines)

        # 6. Crates + 21 retired synonyms from §4
        in_4 = False
        for ln in lines:
            if ln.startswith("## 4. Crates"):
                in_4 = True
                continue
            if in_4 and ln.startswith("## 5."):
                break
            if in_4:
                cells = split_row(ln)
                if cells and not is_separator(cells) and clean_cell(cells[0]).lower() != "crate":
                    cname = clean_cell(cells[0])
                    if cname == "xtask" or cname.startswith("fpline-"):
                        self.crates.add(cname)
                    if len(cells) >= 6:
                        for syn in re.findall(r"`(fpline-[a-z0-9-]+(?:::[a-z0-9_]+)?)`", cells[5]):
                            if syn != cname and not syn.startswith("fpline-scored") and not syn.startswith("fpline-mcp") and not syn.startswith("fpline-tui"):
                                target = "fpline-harvest::calib" if syn == "fpline-survey-calib" else cname
                                self.retired_crates[syn] = target
        self.retired_crates.setdefault("fpline-survey-calib", "fpline-harvest::calib")
        self.retired_crates.setdefault("fpline-survey", "fpline-harvest (ADR-LEAD-02)")

        # 7. Flags + retired aliases from §5
        in_5 = False
        for ln in lines:
            if ln.startswith("## 5. Hard-false flags"):
                in_5 = True
                continue
            if in_5 and ln.startswith("## 6."):
                break
            if in_5:
                cells = split_row(ln)
                if cells and not is_separator(cells) and len(cells) >= 2 and clean_cell(cells[0]).isdigit():
                    fname = clean_cell(cells[1])
                    if re.fullmatch(r"[a-z][a-z0-9_]+", fname):
                        self.flags.add(fname)
                    if len(cells) >= 3:
                        for alias in re.findall(r"`([a-z][a-z0-9_]+)`", cells[2]):
                            if alias != fname:
                                self.retired_flags[alias] = fname

    @staticmethod
    def _parse_bootstrap_lmeaning(lines: list[str]) -> list[dict[str, Any]]:
        pairs: list[dict[str, Any]] = []
        in_lm = False
        for idx, ln in enumerate(lines, 1):
            if "L-MEANING" in ln and "Same-meaning pairs" in ln:
                in_lm = True
                continue
            if in_lm:
                if ln.strip() == "---" or ln.startswith("## "):
                    break
                s = ln.strip()
                if not s.startswith("- "):
                    continue
                body = s[2:].strip().rstrip(";")
                # Format A: "209 IntradayCap ⊂ 230 EvidenceCeilingExceeded"
                if "⊂" in body:
                    left, right = body.split("⊂", 1)
                    members = re.findall(r"\b(\d{3})\b", left)
                    parents = re.findall(r"\b(\d{3})\b", right)
                    if members and parents:
                        pairs.append({
                            "kind": "subset",
                            "parent": parents[0],
                            "members": members,
                            "source_line": idx,
                            "raw": body,
                        })
                # Format B: "203 OutsideValidity ⊃ 407 OutsideValidityCard, 123, 132"
                elif "⊃" in body:
                    left, right = body.split("⊃", 1)
                    parents = re.findall(r"\b(\d{3})\b", left)
                    members = re.findall(r"\b(\d{3})\b", right)
                    if members and parents:
                        pairs.append({
                            "kind": "subset",
                            "parent": parents[0],
                            "members": members,
                            "source_line": idx,
                            "raw": body,
                        })
                # Format C: "138 MidEpisodeWorldChange ~ 605 MidEpisodeEngineChange (...)"
                elif "~" in body:
                    left, right = body.split("~", 1)
                    c1 = re.findall(r"\b(\d{3})\b", left)
                    c2 = re.findall(r"\b(\d{3})\b", right)
                    if c1 and c2:
                        pairs.append({
                            "kind": "sibling",
                            "codes": [c1[0], c2[0]],
                            "source_line": idx,
                            "raw": body,
                        })
        return pairs

    def _load_toml(self, toml_dir: str) -> None:
        tdir = pathlib.Path(toml_dir)
        for fname in REQUIRED_TOML_REGISTRIES:
            fp = tdir / fname
            if not fp.is_file():
                raise ValueError(f"missing canonical TOML registry {fp}")
            self.input_digests[self._rel(str(fp))] = file_digests(str(fp))

        def load_one(fname: str) -> dict[str, Any]:
            fp = tdir / fname
            try:
                doc = tomllib.loads(fp.read_text(encoding="utf-8"))
            except Exception as exc:  # noqa: BLE001
                raise ValueError(f"malformed TOML registry {fp}: {exc}") from exc
            if doc.get("schema") != 1:
                raise ValueError(f"TOML registry {fp} must declare schema = 1")
            return doc

        ref_doc = load_one("refusals.toml")
        for idx_r, r in enumerate(ref_doc.get("refusal", []), 1):
            code = f"{int(r['code']):03d}"
            row = {
                "code": f"FPLINE-REF-{code}",
                "family": str(r["family"]),
                "name": str(r["name"]),
                "meaning": str(r.get("meaning", "")),
                "owner": str(r.get("owner", "")),
                "exit": _norm_exit(r["exit"]),
            }
            if code in self.codes:
                prev = self.codes[code]
                self.duplicate_codes.append({
                    "code": code,
                    "source": self._rel(str(tdir / "refusals.toml")),
                    "first_line": 1,
                    "first_name": prev.get("name", ""),
                    "first_exit": prev.get("exit", ""),
                    "dup_line": idx_r,
                    "dup_name": row["name"],
                    "dup_exit": row["exit"],
                })
            self.codes[code] = row
        for t in ref_doc.get("tombstone", []):
            code = f"{int(t['code']):03d}"
            self.tombstones[code] = str(t.get("use_instead", ""))
        for lm in ref_doc.get("l_meaning", []):
            kind = str(lm.get("kind", "subset"))
            if kind == "sibling":
                self.lmeaning_pairs.append({
                    "kind": "sibling",
                    "codes": [f"{int(c):03d}" for c in lm["codes"]],
                    "source_line": None,
                    "raw": str(lm.get("raw", "")),
                })
            else:
                self.lmeaning_pairs.append({
                    "kind": "subset",
                    "parent": f"{int(lm['parent']):03d}",
                    "members": [f"{int(m):03d}" for m in lm["members"]],
                    "source_line": None,
                    "raw": str(lm.get("raw", "")),
                })

        verbs_doc = load_one("verbs.toml")
        self.has_verb_table = True
        for v in verbs_doc.get("verb", []):
            canon = str(v["canonical"]).strip()
            if canon == "fpline":
                self.verbs.add(())
                toks: tuple[str, ...] = ()
            else:
                s = canon[len("fpline "):] if canon.startswith("fpline ") else canon
                toks = tuple(t for t in s.split() if re.fullmatch(r"[a-z][a-z0-9_-]*", t))
                if toks:
                    self.verbs.add(toks)
            if toks and "refusals" in v:
                self.verb_refusals[toks] = [f"{int(c):03d}" for c in v["refusals"]]
        for rv in verbs_doc.get("retired_verb", []):
            s = str(rv["form"]).strip()
            s = s[len("fpline "):] if s.startswith("fpline ") else s
            toks = tuple(t for t in s.split() if re.fullmatch(r"[a-z][a-z0-9_-]*", t))
            if toks:
                self.retired_verbs[toks] = str(rv["replacement"])

        ids_doc = load_one("ids.toml")
        for cr in ids_doc.get("crate", []):
            self.crates.add(str(cr["name"]))
        for rc in ids_doc.get("retired_crate", []):
            self.retired_crates[str(rc["name"])] = str(rc["replacement"])

        flags_doc = load_one("flags.toml")
        for fl in flags_doc.get("flag", []):
            fname = str(fl.get("flag") or fl["name"])
            self.flags.add(fname)
            for al in fl.get("retired_aliases", []):
                self.retired_flags[str(al)] = fname
        for rf in flags_doc.get("retired_flag", []):
            alias_k = str(rf.get("alias") or rf["name"])
            canon_v = str(rf.get("canonical") or rf["replacement"])
            self.retired_flags[alias_k] = canon_v

        gates_doc = load_one("gates.toml")
        self.gates_count = len(gates_doc.get("gate", []))
        self.path = str(tdir)


def resolve_source_mode(source_arg: str, toml_dir: str) -> str:
    if source_arg in ("bootstrap", "toml"):
        return source_arg
    tdir = pathlib.Path(toml_dir)
    present = [fn for fn in REQUIRED_TOML_REGISTRIES if (tdir / fn).is_file()]
    missing = [fn for fn in REQUIRED_TOML_REGISTRIES if not (tdir / fn).is_file()]
    if len(present) == len(REQUIRED_TOML_REGISTRIES):
        return "toml"
    if present:
        # Partial canonical TOML set: read and validate every present family file, then fail naming missing files.
        parse_errors: list[str] = []
        for fn in present:
            fp = tdir / fn
            try:
                doc = tomllib.loads(fp.read_text(encoding="utf-8"))
                if doc.get("schema") != 1:
                    parse_errors.append(f"{fn}: must declare schema = 1")
            except Exception as exc:  # noqa: BLE001
                parse_errors.append(f"{fn}: malformed TOML ({exc})")
        detail = f"; parse issues: {'; '.join(parse_errors)}" if parse_errors else ""
        raise ValueError(
            f"partial TOML registry set in {tdir}: found {present} but missing {missing}{detail}"
        )
    return "bootstrap"


# ---------------------------------------------------------------------------------------------------------------
# Spine outline (S4)
# ---------------------------------------------------------------------------------------------------------------


def spine_sections(path: str | None) -> set[str]:
    secs: set[str] = set()
    if not path or not os.path.exists(path):
        return secs
    with open(path, encoding="utf-8") as fh:
        text = fh.read()
    m = re.search(r"## S4\..*?```(.*?)```", text, re.S)
    if not m:
        return secs
    for line in m.group(1).split("\n"):
        mm = re.match(r"\s+(\d+(?:\.\d+)*)[.\s]", line)
        if mm:
            secs.add(mm.group(1))
    return secs


# ---------------------------------------------------------------------------------------------------------------
# §7.6 Refusal Registry Parser (for REG-PARITY)
# ---------------------------------------------------------------------------------------------------------------


def parse_sec76_refusals(
    docs: list[Doc],
) -> tuple[dict[str, dict[str, Any]] | None, Doc | None, int | None, str | None, list[dict[str, Any]]]:
    """Parse §7.6 codes, canonical names, effective exits, Parents line, and duplicate rows from the file set."""
    for doc in docs:
        start_idx = None
        for idx, ln in enumerate(doc.lines):
            if not doc.in_fence[idx] and re.match(r"^#{2,4}\s+7\.6\s+Refusal\s+codes\b", ln, re.I):
                start_idx = idx
                break
        if start_idx is None:
            continue
        end_idx = len(doc.lines)
        for idx in range(start_idx + 1, len(doc.lines)):
            if not doc.in_fence[idx] and re.match(r"^#{2,3}\s+7\.7\b|^##\s+\d", doc.lines[idx]):
                end_idx = idx
                break
        sec_lines = doc.lines[start_idx:end_idx]
        sec_text = "\n".join(sec_lines)

        # 1. Parse Blocks and exits paragraph
        fam_exits: dict[str, str] = {}
        exc_exits: dict[str, str] = {}
        m_be = re.search(r"\*\*Blocks and exits\*\*.*?(?=\n\n|\Z)", sec_text, re.S)
        if m_be:
            be_text = m_be.group(0)
            for fm in re.finditer(r"\*\*(\dxx)\*\*[^:]*?exit\s+(\d+)(?:\s*\(([^)]+)\))?", be_text, re.I):
                fam_exits[fm.group(1)] = fm.group(2)
                if fm.group(3):
                    # Parse "(4 for 506, 540–543; 6 for 560, 561; 9 for 505; 0 or 8 for 507)"
                    for clause in fm.group(3).split(";"):
                        mc = re.search(r"(0\s+or\s+8|\d+)\s+for\s+(.+)", clause.strip(), re.I)
                        if not mc:
                            continue
                        ex_v = _norm_exit(mc.group(1))
                        cbody = mc.group(2)
                        for rng in re.finditer(r"(\d{3})\s*[–-]\s*(\d{3})", cbody):
                            for c in range(int(rng.group(1)), int(rng.group(2)) + 1):
                                exc_exits[f"{c:03d}"] = ex_v
                        cbody_no_rng = re.sub(r"\d{3}\s*[–-]\s*\d{3}", "", cbody)
                        for sc in re.findall(r"\b(\d{3})\b", cbody_no_rng):
                            exc_exits[sc] = ex_v

        parsed: dict[str, dict[str, Any]] = {}
        sec76_dups: list[dict[str, Any]] = []

        def record_76(code_s: str, nm_s: str, ex_s: str, lineno_v: int) -> None:
            norm_ex = _norm_exit(ex_s)
            if code_s in parsed:
                prev = parsed[code_s]
                sec76_dups.append({
                    "code": code_s,
                    "first_line": prev["line"],
                    "first_name": prev["name"],
                    "first_exit": prev["exit"],
                    "dup_line": lineno_v,
                    "dup_name": nm_s,
                    "dup_exit": norm_ex,
                })
            parsed[code_s] = {"name": nm_s, "exit": norm_ex, "line": lineno_v}

        for rel_i, ln in enumerate(sec_lines):
            lineno = start_idx + rel_i + 1
            cells = split_row(ln)
            if not cells or is_separator(cells):
                continue
            if clean_cell(cells[0]).lower() == "code":
                continue
            if len(cells) == 3:
                c0 = clean_cell(cells[0])
                rng = re.fullmatch(r"(\d{3})(?:\s*[–-]\s*(\d{3}))?", c0)
                if rng:
                    lo = int(rng.group(1))
                    hi = int(rng.group(2)) if rng.group(2) else lo
                    names = re.findall(r"`([A-Z][A-Za-z0-9]+)`", cells[1])
                    codes_list = [f"{c:03d}" for c in range(lo, hi + 1)]
                    row_ex_m = re.search(r"\(exit\s+(\d+)\)", cells[1], re.I)
                    if len(names) == len(codes_list):
                        for c, nm in zip(codes_list, names):
                            ex_v = row_ex_m.group(1) if row_ex_m else exc_exits.get(c, fam_exits.get(f"{c[0]}xx", ""))
                            record_76(c, nm, ex_v, lineno)
            elif len(cells) >= 6:
                for pi in range(0, len(cells) - 1, 2):
                    ccell = clean_cell(cells[pi])
                    ncell = cells[pi + 1].strip()
                    if not ccell or not ncell:
                        continue
                    single = re.fullmatch(r"(\d{3})", ccell)
                    if single:
                        c = single.group(1)
                        m_nm = re.search(r"§[\d.]+:\s*([A-Z][A-Za-z0-9]+)", ncell)
                        if m_nm:
                            m_ex = re.search(r"\(exit\s+(\d+)\)", ncell, re.I)
                            ex_v = m_ex.group(1) if m_ex else exc_exits.get(c, fam_exits.get(f"{c[0]}xx", ""))
                            record_76(c, m_nm.group(1), ex_v, lineno)
                    else:
                        # Multi-code cell: split by `;` segments to honor segment-level `(exit 4)` notes
                        for seg in ncell.split(";"):
                            m_seg_ex = re.search(r"\(exit\s+(\d+)\)", seg, re.I)
                            for c, nm in re.findall(r"(?<![A-Za-z0-9.-])(\d{3})\s+([A-Z][A-Za-z0-9]+)", seg):
                                ex_v = (
                                    m_seg_ex.group(1)
                                    if m_seg_ex
                                    else exc_exits.get(c, fam_exits.get(f"{c[0]}xx", ""))
                                )
                                record_76(c, nm, ex_v, lineno)

        parents_line = None
        for ln in sec_lines:
            if ln.startswith("Parents,"):
                parents_line = ln
                break
        return parsed, doc, start_idx + 1, parents_line, sec76_dups
    return None, None, None, None, []


def _docs_expect_sec76(docs: list[Doc]) -> tuple[bool, Doc | None, int]:
    """Return True when the linted file set is expected to carry §7.6 Refusal codes."""
    for doc in docs:
        for idx, ln in enumerate(doc.lines, 1):
            if not doc.in_fence[idx - 1] and re.match(r"^#{2,4}\s+7\.6\b", ln):
                return True, doc, idx
        for idx, ln in enumerate(doc.lines, 1):
            if not doc.in_fence[idx - 1] and re.match(r"^#{2,3}\s+7\.[57]\b", ln):
                return True, doc, idx
        if doc.name == "COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md" or doc.name.startswith("P2_"):
            return True, doc, 1
    return False, (docs[0] if docs else None), 1


# ---------------------------------------------------------------------------------------------------------------
# Linter
# ---------------------------------------------------------------------------------------------------------------


class Linter:
    def __init__(
        self,
        docs: list[Doc],
        registry: Registry,
        spine: set[str],
        *,
        all_numbers: bool = False,
        remap_applied: tuple[str, ...] | list[str] = (),
        render_manifest: str | None = None,
        render_root: str | None = None,
        render_dest_root: str | None = None,
        require_lmeaning: bool = False,
        require_reg_parity: bool = False,
    ):
        self.docs = docs
        self.remap_applied = set(remap_applied)
        self.reg = registry
        self.spine = spine
        self.all_numbers = all_numbers
        self.render_manifest = render_manifest
        self.render_root = render_root
        self.render_dest_root = render_dest_root
        self.require_lmeaning = require_lmeaning
        self.require_reg_parity = require_reg_parity
        self.findings: list[dict[str, Any]] = []
        self.sec76_codes: int | None = None
        self.lmeaning_report: dict[str, Any] = {"checked": False, "total": len(registry.lmeaning_pairs), "pairs": []}
        self.owner_markers_count: int = 0
        self.copy_markers_count: int = 0

    def add(self, doc: Doc | None, line: int | None, check: str, severity: str, msg: str, **extra: Any) -> None:
        if check not in NON_SUPPRESSIBLE_CHECKS and doc is not None and line and doc.suppressed(line, check):
            return
        rec: dict[str, Any] = {
            "check": check,
            "severity": severity,
            "file": doc.name if doc else None,
            "line": line,
            "msg": msg,
        }
        rec.update(extra)
        self.findings.append(rec)

    def run(self) -> list[dict[str, Any]]:
        self.check_refusal_mentions()
        self.check_refusal_definitions()
        self.check_id_definitions()
        self.check_words()
        self.check_literals()
        self.check_keys()
        self.check_xrefs()
        self.check_numbers()
        # BD-009 checks (all error-class, non-suppressible)
        self.check_registry_duplicates()
        self.check_reg_parity()
        self.check_verbs()
        self.check_crates()
        self.check_flags()
        self.check_lmeaning()
        self.check_generated_blocks()
        self.check_owner_drift()
        return self.findings

    # -- legacy refusal codes ----------------------------------------------------------------------------------

    MENTION_RE = re.compile(r"(?<![A-Za-z0-9-])(FPLINE-)?REF-(\d{3})(?!\d)")

    def code_status(self, doc: Doc, code: str) -> tuple[str, str, str] | None:
        remap = None if doc.key in self.remap_applied else self.reg.remap.get((doc.key, code))
        if remap:
            return ("REF-REMAP", ERROR, f"FPLINE-REF-{code} must be renumbered in {doc.key}: -> {remap[0]} ({remap[1]})")
        if code in self.reg.codes:
            return None
        if code in self.reg.tombstones:
            return ("REF-TOMBSTONED", ERROR, f"FPLINE-REF-{code} is retired: {self.reg.tombstones[code]}")
        return ("REF-UNKNOWN", ERROR, f"FPLINE-REF-{code} is not in the canonical refusal table")

    def check_refusal_mentions(self) -> None:
        for doc in self.docs:
            for i, line in enumerate(doc.lines, 1):
                for m in self.MENTION_RE.finditer(line):
                    st = self.code_status(doc, m.group(2))
                    if st:
                        self.add(doc, i, st[0], st[1], st[2], code=m.group(2))
            for i, code, bare in self.prose_code_lists(doc):
                if not bare:
                    continue
                st = self.code_status(doc, code)
                if st:
                    self.add(doc, i, st[0], st[1], st[2] + " (bare code in a prose refusal list)", code=code)

    PROSE_LEAD_RE = re.compile(r"\b(?:Refusals?(?: codes)?|Codes)\b(?:\s*\([^)]*\))?\s*(?:\*\*)?\s*[:.]")
    PROSE_ITEM_RE = re.compile(r"(?:^\s*|[:;,]\s+|\*\*\s*)(?:\*\*)?(FPLINE-REF-)?(\d{3})(?:\*\*)?(?=\s+[A-Za-z(`\"]|\s*$)")

    def prose_code_lists(self, doc: Doc):
        n = len(doc.lines)
        i = 0
        while i < n:
            line = doc.lines[i]
            if doc.in_fence[i] or split_row(line) is not None:
                i += 1
                continue
            m = self.PROSE_LEAD_RE.search(line)
            if not m:
                i += 1
                continue
            lead_is_bullet = bool(re.match(r"\s*[-*]\s", line))
            j, start = i, m.end()
            while j < n:
                text = doc.lines[j]
                if j > i:
                    if not text.strip() or doc.in_fence[j] or split_row(text) is not None:
                        break
                    if lead_is_bullet and re.match(r"\s*[-*]\s", text):
                        break
                    if not lead_is_bullet and re.match(r"\s*#", text):
                        break
                seg = text[start:] if j == i else text
                for mm in self.PROSE_ITEM_RE.finditer(seg):
                    yield j + 1, mm.group(2), mm.group(1) is None
                start = 0
                j += 1
            i = j if j > i else i + 1

    DEF_CODE_RE = re.compile(r"(?:FPLINE-REF-)?(\d{3})(?:\s*[–-]\s*(?:FPLINE-REF-)?(\d{3}))?")
    CITATION_HINTS = ("reused from", "(plumb", "(§7.6")

    def refusal_definitions(self):
        defs = defaultdict(list)
        for doc in self.docs:
            for _, header, rows in tables(doc.lines):
                cols = [k for k, h in enumerate(header) if clean_cell(h).lower().startswith("code")]
                if not cols:
                    continue
                for lineno, cells in rows:
                    if doc.in_fence[lineno - 1]:
                        continue
                    for k in cols:
                        if k >= len(cells):
                            continue
                        raw_cell = clean_cell(cells[k])
                        if "§7.6" in raw_cell:
                            continue
                        cell = re.sub(r"\([^)]*\)", "", raw_cell).strip()
                        m = self.DEF_CODE_RE.match(cell)
                        if not m:
                            continue
                        desc = " ".join(cells[k + 1:k + 3]) if k + 1 < len(cells) else ""
                        if any(h in desc.lower() for h in self.CITATION_HINTS):
                            continue
                        if re.match(r"^\s*§\d+(?:\.\d+)*\s*:", desc):
                            continue
                        lo = int(m.group(1))
                        hi = int(m.group(2)) if m.group(2) else lo
                        if hi < lo or hi - lo > 30:
                            hi = lo
                        for c in range(lo, hi + 1):
                            tag = "(range)" if (hi > lo or m.group(2)) else desc
                            defs[f"{c:03d}"].append((doc, lineno, tag))
            for lineno, code, _ in self.prose_code_lists(doc):
                defs[code].append((doc, lineno, "(prose list)"))
        return defs

    def check_refusal_definitions(self) -> None:
        for code, sites in self.refusal_definitions().items():
            pending = []
            for doc, lineno, _ in sites:
                st = self.code_status(doc, code)
                if st:
                    self.add(doc, lineno, st[0], st[1], st[2] + " (definition)", code=code)
                    if st[0] == "REF-REMAP":
                        pending.append((doc, lineno))
            sites = [s for s in sites if (s[0], s[1]) not in pending]
            singles = [s for s in sites if s[2] != "(range)"]
            if singles:
                sites = singles
            if len(sites) > 1:
                where = [f"{d.name}:{ln}" for d, ln, _ in sites]
                for doc, lineno, _ in sites[1:]:
                    self.add(doc, lineno, "REF-DUP-DEF", ERROR,
                             f"FPLINE-REF-{code} is defined {len(sites)} times: {', '.join(where)}",
                             code=code, sites=where)

    # -- legacy plan id definitions ----------------------------------------------------------------------------

    ID_RE = re.compile(r"(?:GATE|KILL|KA|INV|OPEN)-[A-Z0-9]+(?:-[A-Z0-9]+)*")
    BOLD_DEF_LEAD_RE = re.compile(r"^\s*(?:[-*+]|\d+\.)?\s*\*\*([^*]+)\*\*")
    ID_CITATION_HINTS = ("owned by", "belongs to")

    def id_definitions(self):
        defs = defaultdict(list)
        for doc in self.docs:
            table_lines = set()
            for _, header, rows in tables(doc.lines):
                for lineno, cells in rows:
                    table_lines.add(lineno)
                    if doc.in_fence[lineno - 1] or not cells:
                        continue
                    first = clean_cell(cells[0])
                    m = self.ID_RE.match(first)
                    rest = " ".join(cells[1:]).lower()
                    if any(h in rest for h in self.ID_CITATION_HINTS):
                        continue
                    if m and not first.startswith(m.group(0) + "…"):
                        defs[m.group(0)].append((doc, lineno))
            for i, line in enumerate(doc.lines, 1):
                if i in table_lines or doc.in_fence[i - 1]:
                    continue
                m = self.BOLD_DEF_LEAD_RE.match(line)
                if not m:
                    continue
                mm = self.ID_RE.match(m.group(1).replace("`", "").strip())
                if mm and any(h in line[m.end():m.end() + 40].lower() for h in self.ID_CITATION_HINTS):
                    continue
                if mm:
                    defs[mm.group(0)].append((doc, i))
        return defs

    REGISTER_DOC_KEYS = ("P7", "P9")
    REGISTER_ID_RE = re.compile(r"^(GATE|KILL|INT|KA|OPEN)-")

    def check_id_definitions(self) -> None:
        for ident, sites in sorted(self.id_definitions().items()):
            if len(sites) < 2:
                continue
            if self.REGISTER_ID_RE.match(ident):
                reg = [x for x in sites if x[0].part_at(x[1]) in self.REGISTER_DOC_KEYS]
                own = [x for x in sites if x[0].part_at(x[1]) not in self.REGISTER_DOC_KEYS]
                if len(own) <= 1 and len({d.part_at(ln) for d, ln in reg}) == len(reg):
                    continue
            where = [f"{d.name}:{ln}" for d, ln in sites]
            for doc, lineno in sites[1:]:
                self.add(doc, lineno, "ID-DUP-DEF", ERROR, f"{ident} is defined {len(sites)} times: {', '.join(where)}",
                         id=ident, sites=where)

    # -- legacy banned words -----------------------------------------------------------------------------------

    BANNED_RE = re.compile(
        r"(?<![A-Za-z0-9_/.-])(robust|robustly|robustness|seamless|seamlessly|cutting[- ]edge|unlock(?:s|ed|ing)?|"
        r"empower(?:s|ed|ing|ment)?|holistic(?:ally)?|leverag(?:e|es|ed|ing))(?![A-Za-z0-9_-])",
        re.I,
    )
    QUOTED_RE = re.compile(r"\"[^\"]*\"|“[^”]*”")
    VERB_PREV = {"to", "we", "can", "will", "may", "must", "should", "could", "would", "might", "also", "they",
                 "agents", "it", "i", "not", "then", "you", "who", "which", "that", "cannot"}
    VERB_NEXT = {"the", "a", "an", "our", "its", "their", "this", "these", "those", "existing", "it", "them",
                 "his", "her", "every", "each", "any"}
    PIPE_TERMS_RE = re.compile(r"API 5L|\bERW\b|\bSAW\b|\bseam|\bpipe\b|\bDSAW\b", re.I)

    def check_words(self) -> None:
        for doc in self.docs:
            for i, line in enumerate(doc.lines, 1):
                if doc.in_fence[i - 1]:
                    continue
                masked = INLINE_CODE_RE.sub(lambda m: " " * len(m.group(0)), line)
                masked = self.QUOTED_RE.sub(lambda m: " " * len(m.group(0)), masked)
                for m in self.BANNED_RE.finditer(masked):
                    w = m.group(1).lower()
                    sev = ERROR
                    if w.startswith("leverag"):
                        if w == "leverage":
                            before = re.findall(r"[A-Za-z']+", masked[:m.start()])
                            after = re.findall(r"[A-Za-z']+", masked[m.end():])
                            prev = before[-1].lower() if before else ""
                            nxt = after[0].lower() if after else ""
                            if prev not in self.VERB_PREV and nxt not in self.VERB_NEXT:
                                continue
                    elif w.startswith("seamless"):
                        window = line[max(0, m.start() - 60):m.end() + 60]
                        if self.PIPE_TERMS_RE.search(window):
                            continue
                    elif w == "robustness":
                        sev = WARNING
                    self.add(doc, i, "WORD-BANNED", sev, f"banned word '{m.group(1)}' (PLAN_SPINE S1)", word=m.group(1))

    # -- legacy literal leftovers ------------------------------------------------------------------------------

    FPIPE_RE = re.compile(r"(?<![A-Za-z0-9])(fpipe|FPIPE)(?![a-z0-9])")
    ADMIN_MINT_RE = re.compile(r"(?:\bfpline\s+)?\badmin\s+token\s+mint\b")

    def check_literals(self) -> None:
        for doc in self.docs:
            for i, line in enumerate(doc.lines, 1):
                for m in self.FPIPE_RE.finditer(line):
                    around = line[max(0, m.start() - 40):m.end() + 40]
                    in_path = bool(re.search(r"[~/][\w./-]*" + re.escape(m.group(1)), around))
                    clash_note = ("crates.io" in line) or ("are forbidden" in line and "D-32" in line)
                    sev = WARNING if (in_path or clash_note) else ERROR
                    self.add(doc, i, "FPIPE", sev, f"'{m.group(1)}' leftover; the project prefix is fpline/FPLINE (D-32)")
                for m in self.ADMIN_MINT_RE.finditer(line):
                    self.add(doc, i, "ADMIN-MINT", ERROR,
                             "non-canonical mint verb; the human authority-mint verb is `fpline auth mint`")

    # -- legacy idempotency keys -------------------------------------------------------------------------------

    WORLD_RE = re.compile(r"<world>|shp|shp\.[^:\s]+|sim\.[^:\s]+|sho\.[^:\s]+|live\.[^:\s]+")
    FAMILY_RE = re.compile(r"<family>|fa\.<slot_kind>|fa\.[a-z0-9][a-z0-9-]*|[a-z][a-z0-9]*")
    RETIRED_FAMILIES = {"post": "use fa.<slot_kind>"}
    TCOORD_RE = re.compile(
        r"<tcoord>|GD\d{4}-\d{2}-\d{2}(?:\.(?:TIM|EVE|ID1|ID2|ID3))?|NM\d{4}-\d{2}|PM\d{4}-\d{2}|"
        r"FY\d{4}|Q\d{4}Q[1-4]|W\d{8}-\d{8}|NT|GD<[^>]+>|PM<[^>]+>|NM<[^>]+>|FY<[^>]+>|W<[^>]+>"
    )
    GEN_RE = re.compile(r"g(?:\d+|<gen>)")

    @staticmethod
    def key_tokens(line: str):
        for m in re.finditer(r"fpline1:", line):
            j, depth = m.start(), 0
            while j < len(line):
                ch = line[j]
                if ch == "<":
                    depth += 1
                elif ch == ">":
                    depth = max(0, depth - 1)
                elif depth == 0 and (ch.isspace() or ch in "`'\")],;"):
                    break
                j += 1
            tok = line[m.start():j].rstrip(".")
            yield m.start(), tok

    @staticmethod
    def split_fields(tok: str) -> list[str]:
        fields, buf, depth = [], [], 0
        for ch in tok:
            if ch == "<":
                depth += 1
            elif ch == ">":
                depth = max(0, depth - 1)
            if ch == ":" and depth == 0:
                fields.append("".join(buf))
                buf = []
            else:
                buf.append(ch)
        fields.append("".join(buf))
        return fields

    LEGACY_KEY_RE = re.compile(r"(?<![A-Za-z0-9])fpl1:[^\s`'\")\],;]+")
    RETIRED_PROSE_RE = re.compile(r"\bfamily\s+`post`|`already_recorded`")

    def check_keys(self) -> None:
        for doc in self.docs:
            for i, line in enumerate(doc.lines, 1):
                for m in self.LEGACY_KEY_RE.finditer(line):
                    self.add(doc, i, "KEY-GRAMMAR", ERROR,
                             f"legacy key prefix `{m.group(0)}`; use fpline1:<world>:<family>:<scope>:<subject>:<tcoord>:g<gen>",
                             key=m.group(0))
                for m in self.RETIRED_PROSE_RE.finditer(line):
                    what = ("FA keys use family fa.<slot_kind>, not post" if "post" in m.group(0)
                            else "the replay word is already_prepared")
                    self.add(doc, i, "KEY-GRAMMAR", ERROR, f"retired key vocabulary {m.group(0)}: {what}", key=m.group(0))
                for _, tok in self.key_tokens(line):
                    if tok in ("fpline1:", "fpline1"):
                        continue
                    problems = self.key_problems(tok)
                    if problems:
                        self.add(doc, i, "KEY-GRAMMAR", ERROR,
                                 f"non-canonical idempotency key `{tok}`: {'; '.join(problems)}", key=tok)

    def key_problems(self, tok: str) -> list[str]:
        f = self.split_fields(tok)
        if len(f) != 7:
            return [f"{len(f)} fields, expected 7 (fpline1:<world>:<family>:<scope>:<subject>:<tcoord>:g<gen>)"]
        out = []
        if f[0] != "fpline1":
            out.append("prefix is not fpline1")
        if not self.WORLD_RE.fullmatch(f[1]):
            out.append(f"field 2 '{f[1]}' is not a world (<world>, shp, sim.…, sho.…, live.…)")
        if not self.FAMILY_RE.fullmatch(f[2]):
            out.append(f"field 3 '{f[2]}' is not a family")
        elif f[2] in self.RETIRED_FAMILIES:
            out.append(f"family '{f[2]}' is retired: {self.RETIRED_FAMILIES[f[2]]}")
        if not f[3] or not f[4]:
            out.append("empty scope or subject")
        if not self.TCOORD_RE.fullmatch(f[5]):
            out.append(f"field 6 '{f[5]}' is not a tcoord (GD…, NM…, PM…, FY…, Q…, W…, NT or <tcoord>)")
        if not self.GEN_RE.fullmatch(f[6]):
            out.append(f"field 7 '{f[6]}' is not g<gen>")
        return out

    # -- legacy section references -----------------------------------------------------------------------------

    HEADING_RE = re.compile(r"^#{1,6}\s+(?:§\s*)?(\d+(?:\.\d+)*)[.\s]")
    SECREF_RE = re.compile(r"§§?\s?(\d+(?:\.\d+)*)([a-z(]?)")
    EXTERNAL_BEFORE_RE = re.compile(
        r"(?:\bMP|\bDR|\bMOR(?:\s+P\d+)?|\bB[1-7](?:'s)?|\bR[1-6](?:'s)?|PLAN_SPINE|\bS[1-5]|\bNGA|\bNGPA|\bICA|\bFPA|"
        r"\bIRC|\bASC|U\.S\.C\.|\bCFR|\bAct|\bRule|\bOrder|ASSEMBLY_NOTES|\bSection|\bP0\d|\bEV\b|\bIW|"
        r"refining|mining(?:'s)?|frankensim(?:'s)?|FA(?:'s)?|asupersync(?:'s)?)[\s,]*(?:\d+(?:\.\d+)*[,\s]*)?$"
    )
    MAX_PLAN_SECTION = 57
    STATUTE_AFTER_RE = re.compile(
        r"\s?(?:filings?|investigations?|orders?|propensity|cases?|suspensions?|relief|initiations?|hazards?|"
        r"automata|change|window|responses?|rate case|complaint)\b", re.I)
    EXTERNAL_PREFIX_EXTRA_RE = re.compile(r"(?:GT&C|B31\.8S|CONTRACT|\bR\d\b|\bB\d\b)[\s,]*$")

    def is_external_ref(self, masked: str, m, prev_end, prev_external: bool) -> bool:
        ref, nxt = m.group(1), m.group(2)
        if nxt == "(":
            return True
        after = masked[m.end():m.end() + 1]
        if after[:1].isalpha():
            return True
        if int(ref.split(".")[0]) > self.MAX_PLAN_SECTION:
            return True
        before = masked[max(0, m.start() - 24):m.start()]
        if self.EXTERNAL_BEFORE_RE.search(before) or self.EXTERNAL_PREFIX_EXTRA_RE.search(before):
            return True
        if prev_end is not None and prev_external and re.fullmatch(r"[\s,;/&–-]*(?:and\s*)?", masked[prev_end:m.start()]):
            return True
        if "." not in ref and self.STATUTE_AFTER_RE.match(masked, m.end()):
            return True
        return False

    def check_xrefs(self) -> None:
        headings = set()
        for doc in self.docs:
            for i, line in enumerate(doc.lines):
                if doc.in_fence[i]:
                    continue
                m = self.HEADING_RE.match(line)
                if m:
                    parts = m.group(1).split(".")
                    for k in range(1, len(parts) + 1):
                        headings.add(".".join(parts[:k]))
        tops_in_set = {h.split(".")[0] for h in headings}
        for doc in self.docs:
            for i, line in enumerate(doc.lines, 1):
                if doc.in_fence[i - 1]:
                    continue
                masked = INLINE_CODE_RE.sub(lambda mm: " " * len(mm.group(0)), line)
                prev_end, prev_external = None, False
                for m in self.SECREF_RE.finditer(masked):
                    ref = m.group(1)
                    external = self.is_external_ref(masked, m, prev_end, prev_external)
                    prev_end, prev_external = m.end(), external
                    if external:
                        continue
                    top = ref.split(".")[0]
                    if ref in headings:
                        continue
                    if top not in tops_in_set and (ref in self.spine or top in self.spine):
                        self.add(doc, i, "XREF-NOT-IN-SET", WARNING,
                                 f"§{ref} is a planned section that is not in this file set", ref=ref)
                    else:
                        self.add(doc, i, "XREF-BROKEN", ERROR, f"§{ref} is not a heading in the file set", ref=ref)

    # -- legacy unlabelled numbers -----------------------------------------------------------------------------

    LABEL_RE = re.compile(r"\[(?:FACT|DESIGN|HYP|TARGET|OPEN|computed)\b")
    STRIP_RES = [
        re.compile(r"`[^`]*`"),
        re.compile(r"https?://\S+"),
        re.compile(r"\b[A-Z][A-Z0-9]*(?:-[A-Z0-9]+)*-\d+[A-Za-z]?\b"),
        re.compile(r"\b[A-Z]{1,4}\d+[A-Za-z]?\b"),
        re.compile(r"§+\s?[\d.]+[a-z]?"),
        re.compile(r"\b\d{1,3}\s+(?:CFR|U\.S\.C\.)\s+(?:Part\s+)?[\d.]+(?:\([^)]*\))*"),
        re.compile(r"\b1?\d{2,3}\.\d{1,4}[a-z]?(?:\([0-9a-zivx]+\))+"),
        re.compile(r"\b(?:191|192|193|195|154|157|260|284|342|343|358|388|1c)\.\d{1,4}[a-z]?\b"),
        re.compile(r"\b(?:Form|Forms|Page|Pages|p\.|pp\.|Part|Parts|Subpart|Order|Opinion|No\.|Report|Exhibit|"
                   r"Attachment|Schedule|line|lines|row|rows|Version|version|Rev|rev|v|Table)\s?[\d/–.-]+[A-Z]?\b"),
        re.compile(r"\b(?:19|20)\d{2}(?:-\d{2}(?:-\d{2})?)?(?:s|Q[1-4])?\b"),
        re.compile(r"\b\d+\.\d+\.\d+\b"),
        re.compile(r"\b[0-9a-f]{7,}\b"),
        re.compile(r"^\s*(?:[-*+]|\d+\.)\s+"),
        re.compile(r"\b(?:fpline1|fmine1)\S*"),
    ]
    NUMBER_RE = re.compile(r"(?<![A-Za-z_])[-−±]?\d[\d,]*(?:\.\d+)?(?:[eE×]10?[⁻\-]?\d+)?")
    SENT_SPLIT_RE = re.compile(r"(?<=[.;!?])\s+(?=[A-Z(*\[])")

    def check_numbers(self) -> None:
        for doc in self.docs:
            count, examples = 0, []
            for i, line in enumerate(doc.lines, 1):
                if doc.in_fence[i - 1] or not line.strip() or line.lstrip().startswith("#"):
                    continue
                cells = split_row(line)
                if cells is not None:
                    if is_separator(cells):
                        continue
                    pieces = [" | ".join(cells)]
                else:
                    pieces = self.SENT_SPLIT_RE.split(line)
                for s in pieces:
                    if self.LABEL_RE.search(s):
                        continue
                    t = s
                    for rx in self.STRIP_RES:
                        t = rx.sub(" ", t)
                    if self.NUMBER_RE.search(t):
                        count += 1
                        if self.all_numbers:
                            self.add(doc, i, "NUM-UNLABELLED", WARNING, "number without an evidence label",
                                     text=s.strip()[:160])
                        elif len(examples) < 10:
                            examples.append(i)
            if count and not self.all_numbers:
                self.add(doc, None, "NUM-UNLABELLED", WARNING,
                         f"{count} sentences or table rows carry a number but no [FACT]/[DESIGN]/[HYP]/[TARGET]/[OPEN] "
                         f"label in the same sentence (heuristic)", count=count, example_lines=examples)

    # ==========================================================================================================
    # NEW BD-009 CHECKS (all ERROR class, NEVER suppressible)
    # ==========================================================================================================

    # -- 1. REG-PARITY (§57.3 per-code number, canonical name, and effective exit vs §7.6) ---------------------

    def check_registry_duplicates(self) -> None:
        target_doc = self.docs[0] if self.docs else None
        for dup in self.reg.duplicate_codes:
            self.add(
                target_doc,
                dup.get("dup_line", 1),
                "REG-DUP-CODE",
                ERROR,
                (
                    f"duplicate refusal code FPLINE-REF-{dup['code']} in {dup['source']}: "
                    f"first `{dup['first_name']}` (exit {dup['first_exit']}, line {dup['first_line']}), "
                    f"duplicate `{dup['dup_name']}` (exit {dup['dup_exit']}, line {dup['dup_line']})"
                ),
                code=dup["code"],
                registry_source=dup["source"],
            )

    def check_reg_parity(self) -> None:
        sec76, sec76_doc, sec76_line, _, sec76_dups = parse_sec76_refusals(self.docs)
        if sec76 is None or len(sec76) == 0:
            expects_76, hint_doc, hint_line = _docs_expect_sec76(self.docs)
            if self.require_reg_parity or expects_76:
                why = (
                    "§7.6 Refusal codes section is absent or heading drifted"
                    if sec76 is None
                    else "§7.6 Refusal codes section parsed 0 refusal rows"
                )
                self.add(
                    sec76_doc or hint_doc,
                    sec76_line or hint_line,
                    "REG-PARITY",
                    ERROR,
                    f"{why} (REG-PARITY cannot skip; expected `### 7.6 Refusal codes` with formal code rows)",
                )
            self._check_tariff_hazard_mirror(None, None)
            return
        self.sec76_codes = len(sec76)
        for dup in sec76_dups:
            self.add(
                sec76_doc,
                dup["dup_line"],
                "REG-DUP-CODE",
                ERROR,
                (
                    f"duplicate refusal code FPLINE-REF-{dup['code']} in §7.6: "
                    f"first `{dup['first_name']}` (exit {dup['first_exit']}, line {dup['first_line']}), "
                    f"duplicate `{dup['dup_name']}` (exit {dup['dup_exit']}, line {dup['dup_line']})"
                ),
                code=dup["code"],
            )

        all_codes = sorted(set(self.reg.codes.keys()) | set(sec76.keys()))
        for code in all_codes:
            in_reg = self.reg.codes.get(code)
            in_76 = sec76.get(code)
            if in_reg is None and in_76 is not None:
                self.add(
                    sec76_doc,
                    in_76["line"],
                    "REG-PARITY",
                    ERROR,
                    (
                        f"FPLINE-REF-{code} ({in_76['name']}, exit {in_76['exit']}) is named in §7.6 "
                        f"but lacks a formal row in active {self.reg.source_mode} refusal source"
                    ),
                    code=code,
                    sec76_name=in_76["name"],
                    sec76_exit=in_76["exit"],
                    source_name=None,
                    source_exit=None,
                )
            elif in_reg is not None and in_76 is None:
                self.add(
                    sec76_doc,
                    sec76_line,
                    "REG-PARITY",
                    ERROR,
                    (
                        f"FPLINE-REF-{code} ({in_reg.get('name')}, exit {in_reg.get('exit')}) exists in "
                        f"active {self.reg.source_mode} refusal source but is missing from §7.6"
                    ),
                    code=code,
                    sec76_name=None,
                    sec76_exit=None,
                    source_name=in_reg.get("name"),
                    source_exit=in_reg.get("exit"),
                )
            elif in_reg is not None and in_76 is not None:
                s_name = str(in_reg.get("name", "")).strip()
                p_name = str(in_76["name"]).strip()
                s_exit = _norm_exit(in_reg.get("exit", ""))
                p_exit = _norm_exit(in_76["exit"])
                if s_name != p_name:
                    self.add(
                        sec76_doc,
                        in_76["line"],
                        "REG-PARITY",
                        ERROR,
                        (
                            f"FPLINE-REF-{code} name mismatch: active {self.reg.source_mode} source has "
                            f"`{s_name}`, §7.6 has `{p_name}`"
                        ),
                        code=code,
                        source_name=s_name,
                        sec76_name=p_name,
                    )
                if s_exit != p_exit:
                    self.add(
                        sec76_doc,
                        in_76["line"],
                        "REG-PARITY",
                        ERROR,
                        (
                            f"FPLINE-REF-{code} ({p_name}) exit mismatch: active {self.reg.source_mode} source "
                            f"has exit `{s_exit}`, §7.6 has exit `{p_exit}`"
                        ),
                        code=code,
                        source_exit=s_exit,
                        sec76_exit=p_exit,
                    )

        # L10-11 verb-refusal mirror parity for `fpline tariff hazard run` (active in both bootstrap and TOML)
        self._check_tariff_hazard_mirror(sec76, sec76_doc)

    def _check_tariff_hazard_mirror(
        self,
        sec76: dict[str, dict[str, Any]] | None,
        sec76_doc: Doc | None,
    ) -> None:
        key = ("tariff", "hazard", "run")
        target_doc = sec76_doc or (self.docs[0] if self.docs else None)
        row_221_reg = self.reg.codes.get("221")
        row_221_76 = sec76.get("221") if sec76 else None
        if not self.reg.has_verb_table:
            if self.reg.source_mode == "bootstrap" and len(self.reg.codes) < 100:
                # Minimal synthetic refusal-only fixture (e.g. 5-code parity_clean_reg.md) has no §2.2 verb table.
                return
            self.add(
                target_doc,
                row_221_76["line"] if row_221_76 else 1,
                "REG-PARITY",
                ERROR,
                (
                    f"verb refusal mirror for `fpline tariff hazard run` cannot be derived: "
                    f"active {self.reg.source_mode} registry has no verb table (§2.2 / verbs.toml, L10-11)"
                ),
                code="221",
                verb="fpline tariff hazard run",
            )
            return
        if key not in self.reg.verb_refusals:
            if key not in self.reg.verbs:
                detail = f"`fpline tariff hazard run` is absent from active {self.reg.source_mode} verb table"
            else:
                detail = (
                    f"`fpline tariff hazard run` has no refusal metadata in active {self.reg.source_mode} "
                    f"source (cannot derive verb_refusals)"
                )
            self.add(
                target_doc,
                row_221_76["line"] if row_221_76 else 1,
                "REG-PARITY",
                ERROR,
                (
                    f"verb refusal mirror for `fpline tariff hazard run` failed: {detail}; "
                    f"required FPLINE-REF-221 VintageUnspecified (§44.3 / §7.6 / L10-11)"
                ),
                code="221",
                verb="fpline tariff hazard run",
            )
            return
        refs = self.reg.verb_refusals[key]
        if "221" not in refs:
            self.add(
                target_doc,
                row_221_76["line"] if row_221_76 else 1,
                "REG-PARITY",
                ERROR,
                (
                    "verb refusal mirror for `fpline tariff hazard run` omits required "
                    "FPLINE-REF-221 VintageUnspecified (§44.3 / §7.6 / L10-11)"
                ),
                code="221",
                verb="fpline tariff hazard run",
            )
        elif not row_221_reg or row_221_reg.get("name") != "VintageUnspecified":
            self.add(
                target_doc,
                row_221_76["line"] if row_221_76 else 1,
                "REG-PARITY",
                ERROR,
                (
                    "FPLINE-REF-221 in active source does not resolve to canonical `VintageUnspecified` "
                    "required by `fpline tariff hazard run` (§44.3 / §7.6 / L10-11)"
                ),
                code="221",
                verb="fpline tariff hazard run",
            )
        if "601" in refs:
            self.add(
                target_doc,
                row_221_76["line"] if row_221_76 else 1,
                "REG-PARITY",
                ERROR,
                (
                    "verb refusal mirror for `fpline tariff hazard run` must not attach verb-level "
                    "FPLINE-REF-601 SealedTruthAccess (601 remains at sealed-data authorization, L10-11)"
                ),
                code="601",
                verb="fpline tariff hazard run",
            )

    # -- 2. VERB-NONCANON --------------------------------------------------------------------------------------

    VERB_BT_RE = re.compile(r"`(fpline\s+[^`]+)`")
    VERB_BARE_RE = re.compile(r"(?<![A-Za-z0-9_/`-])fpline\s+([a-z][a-z0-9_-]*(?:\s+[a-z][a-z0-9_-]*){1,2})")
    VERB_PROVENANCE_HINTS = ("retired", "forbidden", "draft", "renamed", "replaced", "→", "->")
    VERB_BARE_CLI_CUE_RE = re.compile(r"(?:^|[\s:(])(?:run|invoke|execute|call|command|cli|\$)\s+$", re.I)
    VERB_BARE_PROSE_WORDS = frozenset({
        "code", "is", "was", "has", "does", "reads", "writes", "runs", "uses", "never", "always",
        "must", "may", "can", "will", "shall", "returns", "emits", "exits", "requires", "enforces",
        "checks", "verifies", "loads", "parses", "logs", "refuses", "keeps", "maps", "tracks",
        "stores", "takes", "accepts", "rejects", "publishes", "builds", "computes", "provides",
        "supports", "handles", "evaluates", "validates", "applies", "produces", "treats", "forbids",
        "allows", "reports", "records", "executes", "starts", "stops", "calls", "sends", "shows",
        "lists", "defines", "owns", "binds", "pins", "links", "matches", "derives", "replays",
        "fences", "freezes", "drains", "polls", "proves", "tests", "lints", "renders", "generates",
        "compares", "and", "or", "to", "in", "on", "of", "for", "with", "from", "at", "by", "as",
        "that", "which", "when", "if", "not", "only", "cli", "binary", "crate", "repo", "project",
        "prefix", "workspace", "tool", "plan", "core", "format", "schema", "key", "id", "refusal",
        "verb", "verbs", "gate", "gates", "mode", "lane", "lanes", "command", "commands", "subcommand",
    })
    # Explicit documented literal positional arguments on canonical verbs (e.g. `survey pack-state register all`)
    VERB_ALLOWED_LITERAL_ARGS = frozenset({
        ("survey", "pack-state", "register", "all"),
    })

    def _is_canonical_verb_tuple(self, tup: tuple[str, ...]) -> bool:
        if not tup:
            return True
        if len(tup) == 1 and tup[0] in self.reg.verb_nouns:
            return True
        if tup in self.reg.verbs:
            return True
        # Top-level commands taking free positional arguments (`explain <id>`, `doctor`, `robot-docs`)
        if tup[0] in ("explain", "doctor", "robot-docs"):
            return True
        # Explicitly documented literal positional arguments (do not allow arbitrary trailing subcommands)
        if tup in self.VERB_ALLOWED_LITERAL_ARGS:
            return True
        # Valid noun + sub-noun prefix of a registered 3-token verb (e.g. `tariff ceiling` for `tariff ceiling run`)
        if len(tup) == 2 and any(len(v) >= 3 and v[:2] == tup for v in self.reg.verbs):
            return True
        # Documented §7.7 precondition guard (`fpline effect check`, or `<registered_verb> check`)
        if tup == ("effect", "check") or (len(tup) >= 3 and tup[-1] == "check" and tup[:-1] in self.reg.verbs):
            return True
        return False

    def _retired_verb_hint(self, tup: tuple[str, ...]) -> str | None:
        for k in range(len(tup), 0, -1):
            if tup[:k] in self.reg.retired_verbs:
                return self.reg.retired_verbs[tup[:k]]
        return None

    def check_verbs(self) -> None:
        if not self.reg.verbs:
            return
        for doc in self.docs:
            for i, line in enumerate(doc.lines, 1):
                if doc.in_fence[i - 1]:
                    continue
                low_line = line.lower()
                seen_spans: list[tuple[int, int]] = []
                for m in self.VERB_BT_RE.finditer(line):
                    seen_spans.append(m.span())
                    raw = m.group(1).replace(r"\|", "|").strip()
                    parts = raw.split()[1:]
                    toks: list[str] = []
                    for p in parts:
                        if p.startswith("-") or p.startswith("<") or p.startswith("[") or p.startswith("{"):
                            break
                        if re.fullmatch(r"[a-z][a-z0-9|_-]*", p):
                            toks.append(p)
                        else:
                            break
                    if not toks:
                        continue
                    # Expand a|b alternatives
                    expanded: list[list[str]] = [[]]
                    for t in toks:
                        alts = [a for a in t.split("|") if a]
                        expanded = [r + [a] for r in expanded for a in alts]
                    for r in expanded:
                        tup = tuple(r)
                        if self._is_canonical_verb_tuple(tup):
                            continue
                        hint = self._retired_verb_hint(tup)
                        extra_msg = f" (use {hint})" if hint else ""
                        self.add(
                            doc,
                            i,
                            "VERB-NONCANON",
                            ERROR,
                            f"non-canonical verb `fpline {' '.join(tup)}`{extra_msg}",
                            verb="fpline " + " ".join(tup),
                            replacement=hint,
                        )
                # Also catch unbackticked `fpline <noun> <verb>` when clearly invoking a non-canonical form
                if not any(h in low_line for h in self.VERB_PROVENANCE_HINTS):
                    for m in self.VERB_BARE_RE.finditer(line):
                        if any(s <= m.start() < e for s, e in seen_spans):
                            continue
                        tup = tuple(m.group(1).split())
                        if tup[0] in self.reg.verb_nouns and self._is_canonical_verb_tuple(tup):
                            continue
                        hint = self._retired_verb_hint(tup)
                        prefix_before = line[: m.start()]
                        looks_cli_cmd = (
                            bool(hint)
                            or tup[:2] in self.reg.retired_verbs
                            or tup[:1] in self.reg.retired_verbs
                            or tup[0] in self.reg.verb_nouns
                            or ("_" in tup[0] or "-" in tup[0])
                            or bool(self.VERB_BARE_CLI_CUE_RE.search(prefix_before))
                        )
                        if looks_cli_cmd:
                            extra_msg = f" (use {hint})" if hint else ""
                            self.add(
                                doc,
                                i,
                                "VERB-NONCANON",
                                ERROR,
                                f"non-canonical verb `fpline {' '.join(tup)}`{extra_msg}",
                                verb="fpline " + " ".join(tup),
                                replacement=hint,
                            )
                        elif tup[0] not in self.VERB_BARE_PROSE_WORDS:
                            self.add(
                                doc,
                                i,
                                "VERB-NONCANON",
                                WARNING,
                                (
                                    f"unbackticked `fpline {' '.join(tup)}` is not a canonical verb and could not "
                                    f"be proved English prose; backtick CLI commands so VERB-NONCANON checks them"
                                ),
                                verb="fpline " + " ".join(tup),
                            )

    # -- 3. CRATE-NONCANON -------------------------------------------------------------------------------------

    CRATE_RE = re.compile(r"(?<![A-Za-z0-9_-])(fpline-[a-z0-9-]+)(?![A-Za-z0-9_-])")
    CRATE_BAN_PROVENANCE_RE = re.compile(
        r"(?:there is no|draft p\d+ referenced|retired synonyms?|may be created|are forbidden|"
        r"enforces `fpline-[a-z0-9-]+ ->|fpline-claim::envelope ->)",
        re.I,
    )

    def check_crates(self) -> None:
        if not self.reg.crates:
            return
        for doc in self.docs:
            for i, line in enumerate(doc.lines, 1):
                if doc.in_fence[i - 1]:
                    continue
                is_ban_note = bool(self.CRATE_BAN_PROVENANCE_RE.search(line))
                for m in self.CRATE_RE.finditer(line):
                    tok = m.group(1)
                    if tok in self.reg.crates or tok in EXEMPT_FPLINE_TOKENS:
                        continue
                    # Exempt glob prefix `fpline-gym-*`
                    if tok == "fpline-gym-" and line[m.end():m.end() + 1] == "*":
                        continue
                    # Exempt explicit ADR ban/retirement statements (e.g., ADR-LEAD-02 / ADR-NAME-01)
                    if is_ban_note and doc.name.startswith("ADR-"):
                        continue
                    repl = self.reg.retired_crates.get(tok)
                    extra = f"; canonical replacement is `{repl}`" if repl else ""
                    self.add(
                        doc,
                        i,
                        "CRATE-NONCANON",
                        ERROR,
                        f"non-canonical crate name `{tok}` (not among the {len(self.reg.crates)} canonical crates){extra}",
                        crate=tok,
                        replacement=repl,
                    )

    # -- 4. FLAG-NONCANON --------------------------------------------------------------------------------------

    FLAG_PROVENANCE_RE = re.compile(
        r"(?:b6 called|only canonical names reach\s+`?flags\.toml`?|retired alias|earlier draft synonym|removed and forbidden|aliases to retire)",
        re.I,
    )
    FLAG_CONTEXT_RE = re.compile(r"\b(?:hard-false\s+flags?|HardFalse|flag\s+spelling|flag\s+name)\b", re.I)
    FLAG_CONTEXT_NON_FLAGS = frozenset({"claim_level", "flag_block"})
    FLAG_SNAKE_BT_RE = re.compile(r"`([a-z][a-z0-9_]+_[a-z0-9_]+)`")
    FLAG_SUSPECT_SUFFIX_RE = re.compile(
        r"`([a-z][a-z0-9_]+(?:_authorized|_signoff|_of_record_claim|_compliance_claim|_effectiveness_claim|_designation|_leak_claim|_certified|_service_claim)"
        r"|(?:return_to_service|custody|compliance|effectiveness|safety|authority|operator|engineer|filing|tariff|leak|integrity|commercial|measurement)_[a-z0-9_]*(?:_claim|_ok|_valid|_approved|_granted|_permitted|_cleared|_signed))`"
    )

    def check_flags(self) -> None:
        if not self.reg.flags:
            return
        retired_rx = (
            re.compile(r"(?<![A-Za-z0-9_])(" + "|".join(re.escape(k) for k in sorted(self.reg.retired_flags)) + r")(?![A-Za-z0-9_])")
            if self.reg.retired_flags
            else None
        )
        for doc in self.docs:
            for i, line in enumerate(doc.lines, 1):
                if doc.in_fence[i - 1]:
                    continue
                if self.FLAG_PROVENANCE_RE.search(line):
                    continue
                flagged_here: set[str] = set()
                if retired_rx is not None:
                    for m in retired_rx.finditer(line):
                        alias = m.group(1)
                        canon = self.reg.retired_flags[alias]
                        flagged_here.add(alias)
                        self.add(
                            doc,
                            i,
                            "FLAG-NONCANON",
                            ERROR,
                            f"non-canonical hard-false flag `{alias}`; canonical D-02 flag is `{canon}`",
                            flag=alias,
                            replacement=canon,
                        )
                # Catch invented non-canonical hard-false flag spellings (outside the 10 canonical flags)
                for m in self.FLAG_SUSPECT_SUFFIX_RE.finditer(line):
                    tok = m.group(1)
                    if tok in self.reg.flags or tok in flagged_here:
                        continue
                    flagged_here.add(tok)
                    self.add(
                        doc,
                        i,
                        "FLAG-NONCANON",
                        ERROR,
                        f"non-canonical hard-false flag `{tok}` (not among the {len(self.reg.flags)} canonical D-02 flags)",
                        flag=tok,
                    )
                # On explicit hard-false flag context lines, reject any non-canonical backticked snake_case identifier
                if self.FLAG_CONTEXT_RE.search(line):
                    for m in self.FLAG_SNAKE_BT_RE.finditer(line):
                        tok = m.group(1)
                        if tok in self.reg.flags or tok in flagged_here or tok in self.FLAG_CONTEXT_NON_FLAGS:
                            continue
                        flagged_here.add(tok)
                        self.add(
                            doc,
                            i,
                            "FLAG-NONCANON",
                            ERROR,
                            (
                                f"non-canonical hard-false flag `{tok}` in flag context "
                                f"(not among the {len(self.reg.flags)} canonical D-02 flags)"
                            ),
                            flag=tok,
                        )

    # -- 5. LMEANING-UNDECIDED (six dated §0.8 dispositions + §7.6 parent links) -------------------------------

    LMEANING_DECISION_VERB_RE = re.compile(
        r"\b(?:retain(?:s|ed)?|keep(?:s|ing)?|ratif(?:y|ies|ied)|approv(?:e|es|ed)|"
        r"preserv(?:e|es|ed)|adopt(?:s|ed)?|distinct|separate|speciali[sz](?:e|es|ed|ation))\b",
        re.I,
    )
    LMEANING_UNDECIDED_MARKER_RE = re.compile(
        r"\b(?:tbd|tba|undecided|todo|pending|deferred?|unresolved\s+(?:disposition|pair|decision)|"
        r"reassign(?:ed|ing)?|merged?|wip|placeholder|unknown|open\s+question|do\s+not\s+ship|under\s+review)\b",
        re.I,
    )

    def check_lmeaning(self) -> None:
        pairs = self.reg.lmeaning_pairs
        if self.require_lmeaning:
            identities = {
                ("sibling", tuple(sorted(pair["codes"])))
                if pair["kind"] == "sibling"
                else ("subset", pair["parent"], tuple(sorted(pair["members"])))
                for pair in pairs
            }
            if len(pairs) != 6 or len(identities) != 6:
                self.add(
                    self.docs[0] if self.docs else None, 1, "LMEANING-UNDECIDED", ERROR,
                    f"expected 6 distinct L-MEANING source pairs in the {self.reg.source_mode} registry; "
                    f"parsed {len(pairs)} rows with {len(identities)} distinct pairs",
                )
                return
        if not pairs:
            return
        # Locate §0.8 disposition block in the file set
        disp_doc: Doc | None = None
        disp_header_line: int | None = None
        disp_header_text: str = ""
        disp_date: str | None = None
        disp_ruling: str | None = None
        disp_rows: list[tuple[int, str, str]] = []
        has_sec08 = False

        for doc in self.docs:
            for idx, ln in enumerate(doc.lines):
                if not doc.in_fence[idx] and re.match(r"^#{2,4}\s+0\.8\b", ln):
                    has_sec08 = True
                if not doc.in_fence[idx] and "L-MEANING dispositions" in ln:
                    disp_doc = doc
                    disp_header_line = idx + 1
                    disp_header_text = ln
                    m_dt = re.search(r"\b(\d{4}-\d{2}-\d{2})\b", ln)
                    disp_date = m_dt.group(1) if m_dt else None
                    m_ru = re.search(r"\b(L\d+-\d+(?:,\s*L\d+-\d+)*|ADR-LEAD-\d+|DEC-[A-Z0-9-]+)\b", ln)
                    disp_ruling = m_ru.group(1) if m_ru else None
                    for _, hdr, rows in tables(doc.lines[idx:]):
                        for rel_ln, cells in rows:
                            if len(cells) >= 2:
                                disp_rows.append((idx + rel_ln, clean_cell(cells[0]), clean_cell(cells[1])))
                        break
                    break
            if disp_doc is not None:
                break

        if not has_sec08 and disp_doc is None and not self.require_lmeaning:
            return

        _, sec76_doc, _, parents_line, _ = parse_sec76_refusals(self.docs)
        require_parents_line = sec76_doc is not None or (self.require_lmeaning and self.require_reg_parity)
        self.lmeaning_report = {
            "checked": True,
            "total": len(pairs),
            "decided": 0,
            "undecided": 0,
            "disposition_file": disp_doc.name if disp_doc else None,
            "disposition_line": disp_header_line,
            "disposition_date": disp_date,
            "disposition_ruling": disp_ruling,
            "parents_line_present": parents_line is not None,
            "pairs": [],
        }

        header_undecided = bool(self.LMEANING_UNDECIDED_MARKER_RE.search(disp_header_text))
        if disp_doc is None or not disp_date or not disp_ruling or header_undecided:
            target_doc = disp_doc or (self.docs[0] if self.docs else None)
            if disp_doc is None:
                why = "no §0.8 L-MEANING disposition table found"
            elif header_undecided:
                why = f"§0.8 L-MEANING disposition header contains undecided/tentative wording: {disp_header_text.strip()[:120]}"
            else:
                why = f"§0.8 L-MEANING disposition header missing date ({disp_date!r}) or ruling ({disp_ruling!r})"
            for pair in pairs:
                self.lmeaning_report["undecided"] += 1
                self.lmeaning_report["pairs"].append({**pair, "status": "undecided", "reason": why})
                self.add(target_doc, disp_header_line or 1, "LMEANING-UNDECIDED", ERROR,
                         f"L-MEANING pair `{pair.get('raw') or pair}` lacks a dated decision: {why}", pair=pair)
            return

        header_has_verb = bool(self.LMEANING_DECISION_VERB_RE.search(disp_header_text))

        for pair in pairs:
            if pair["kind"] == "subset":
                parent = pair["parent"]
                members = pair["members"]
                matched_row = None
                row_reject_reason: str | None = None
                for ln, c0, c1 in disp_rows:
                    if re.search(rf"\b{parent}\b", c0) and all(re.search(rf"\b{m}\b", c1) for m in members):
                        m_undec = self.LMEANING_UNDECIDED_MARKER_RE.search(f"{c0} {c1}")
                        if m_undec:
                            row_reject_reason = (
                                f"§0.8 disposition row at {disp_doc.name}:{ln} contains non-decisive/undecided "
                                f"marker `{m_undec.group(0)}`"
                            )
                            continue
                        row_has_verb = bool(self.LMEANING_DECISION_VERB_RE.search(c1))
                        header_verb_with_scope = header_has_verb and bool(
                            re.search(r"\b(?:for|as|under|distinct|narrower)\b", c1, re.I)
                        )
                        if not (row_has_verb or header_verb_with_scope):
                            row_reject_reason = (
                                f"§0.8 disposition row at {disp_doc.name}:{ln} lacks an explicit decision verb "
                                f"(e.g. retain/keep/ratify/approve/distinct)"
                            )
                            continue
                        matched_row = (ln, c0, c1)
                        break
                parent_link_ok = True
                parents_missing_reason: str | None = None
                if parents_line is not None:
                    # Verify every member appears in a `... ⊂ <parent>` clause on §7.6's Parents line
                    clauses = [cl.strip() for cl in parents_line.split(";")]
                    for m in members:
                        if not any("⊂" in cl and re.search(rf"\b{m}\b", cl.split("⊂")[0]) and re.search(rf"\b{parent}\b", cl.split("⊂")[1]) for cl in clauses):
                            parent_link_ok = False
                elif require_parents_line:
                    parent_link_ok = False
                    parents_missing_reason = "§7.6 is missing the required `Parents,` relation line"
                if matched_row and parent_link_ok:
                    self.lmeaning_report["decided"] += 1
                    self.lmeaning_report["pairs"].append({
                        **pair,
                        "status": "decided",
                        "evidence": f"{disp_doc.name}:{matched_row[0]} ({disp_ruling}, {disp_date})",
                    })
                else:
                    if not matched_row:
                        reason = row_reject_reason or (
                            f"missing §0.8 dated disposition row for parent {parent} covering {members}"
                        )
                    else:
                        reason = parents_missing_reason or (
                            f"§7.6 Parents relation missing approved link(s) {members} ⊂ {parent}"
                        )
                    self.lmeaning_report["undecided"] += 1
                    self.lmeaning_report["pairs"].append({**pair, "status": "undecided", "reason": reason})
                    self.add(disp_doc, disp_header_line, "LMEANING-UNDECIDED", ERROR,
                             f"L-MEANING pair {members} ⊂ {parent}: {reason}", pair=pair)
            else:
                # Sibling pair (138 ~ 605): must preserve distinct solver-side and episode-engine-side meanings
                c1, c2 = pair["codes"][0], pair["codes"][1]
                matched_row = None
                sib_reject_reason: str | None = None
                for ln, c0, c1_col in disp_rows:
                    combined = f"{c0} {c1_col}"
                    low_comb = combined.lower()
                    if re.search(rf"\b{c1}\b", combined) and re.search(rf"\b{c2}\b", combined):
                        m_undec = self.LMEANING_UNDECIDED_MARKER_RE.search(combined)
                        if m_undec:
                            sib_reject_reason = (
                                f"§0.8 sibling disposition at {disp_doc.name}:{ln} contains forbidden/undecided "
                                f"marker `{m_undec.group(0)}`"
                            )
                            continue
                        if not (
                            "solver" in low_comb
                            and ("episode-engine" in low_comb or "episode engine" in low_comb)
                        ):
                            sib_reject_reason = (
                                f"§0.8 sibling disposition at {disp_doc.name}:{ln} missing distinct "
                                f"solver and episode-engine roles"
                            )
                            continue
                        if not (header_has_verb or self.LMEANING_DECISION_VERB_RE.search(combined)):
                            sib_reject_reason = (
                                f"§0.8 sibling disposition at {disp_doc.name}:{ln} lacks an explicit decision verb"
                            )
                            continue
                        matched_row = (ln, c0, c1_col)
                        break
                sib_link_ok = True
                sib_missing_reason: str | None = None
                if parents_line is not None:
                    if not re.search(rf"\b{c1}\b\s*~\s*\b{c2}\b", parents_line):
                        sib_link_ok = False
                elif require_parents_line:
                    sib_link_ok = False
                    sib_missing_reason = "§7.6 is missing the required `Parents,` relation line"
                if matched_row and sib_link_ok:
                    self.lmeaning_report["decided"] += 1
                    self.lmeaning_report["pairs"].append({
                        **pair,
                        "status": "decided",
                        "evidence": f"{disp_doc.name}:{matched_row[0]} ({disp_ruling}, {disp_date})",
                    })
                else:
                    if not matched_row:
                        reason = sib_reject_reason or (
                            f"missing distinct solver/episode-engine §0.8 disposition for {c1} ~ {c2} (merging forbidden)"
                        )
                    else:
                        reason = sib_missing_reason or f"§7.6 Parents relation missing `{c1} ~ {c2}`"
                    self.lmeaning_report["undecided"] += 1
                    self.lmeaning_report["pairs"].append({**pair, "status": "undecided", "reason": reason})
                    self.add(disp_doc, disp_header_line, "LMEANING-UNDECIDED", ERROR,
                             f"L-MEANING sibling pair {c1} ~ {c2}: {reason}", pair=pair)

    # -- 6. GEN-HAND-EDIT (BD-385 plan_render.py integration) --------------------------------------------------

    def check_generated_blocks(self) -> None:
        # A. Check structural marker syntax on every linted document even without --render-manifest
        for doc in self.docs:
            _, span_diags = plan_render.parse_markdown_spans(doc.text, doc.name)
            for sd in span_diags:
                self.add(
                    doc,
                    sd.line or 1,
                    "GEN-HAND-EDIT",
                    ERROR,
                    f"generated marker violation [{sd.id}]: {sd.detail}",
                    render_diagnostic_id=sd.id,
                    registry=sd.registry,
                    filter=sd.filter,
                )

        # B. Full renderer comparison against declared output manifest when supplied
        if self.render_manifest:
            mf_path = pathlib.Path(self.render_manifest).resolve()
            r_root = pathlib.Path(self.render_root).resolve() if self.render_root else pathlib.Path(REPO_ROOT)
            d_root = pathlib.Path(self.render_dest_root).resolve() if self.render_dest_root else None
            rep = plan_render.check_manifest(mf_path, root=r_root, dest_root=d_root)
            for d in rep.get("diagnostics", []):
                dest = d.get("destination") or os.path.basename(self.render_manifest)
                rec: dict[str, Any] = {
                    "check": "GEN-HAND-EDIT",
                    "severity": ERROR,
                    "file": dest,
                    "line": d.get("line") or 1,
                    "msg": f"generated block violation [{d['id']}]: {d['detail']}",
                    "render_diagnostic_id": d["id"],
                    "section": d.get("section"),
                    "registry": d.get("registry"),
                    "filter": d.get("filter"),
                    "row_id": d.get("row_id"),
                }
                self.findings.append(rec)

    # -- 7. OWNER-DRIFT (One owner per meaning, A-09) ----------------------------------------------------------

    OWNER_OPEN_RE = re.compile(r"^<!--\s*owner:\s*([A-Za-z0-9_.:/-]+)\s*-->$")
    OWNER_CLOSE_RE = re.compile(r"^<!--\s*end\s+owner\s*-->$")
    COPY_OPEN_RE = re.compile(r"^<!--\s*copy:\s*([A-Za-z0-9_.:/-]+)\s*-->$")
    COPY_CLOSE_RE = re.compile(r"^<!--\s*end\s+copy\s*-->$")
    # Pure pointer only (end-anchored, case-sensitive on UPPERCASE IDs):
    # prevents `"Per §12.1, <drifted normative prose>"` from bypassing OWNER-DRIFT.
    _PTR_TARGET = r"(?:§\d+(?:\.\d+)*|[A-Z][A-Z0-9_-]{2,}|`[^`]+`)"
    POINTER_COPY_RE = re.compile(
        rf"^(?:[Ss]ee|[Oo]wned\s+by|[Dd]efined\s+in|[Pp]ointer\s+to|[Pp]er)\s+"
        rf"(?:the\s+)?(?:owning\s+(?:section|statement|definition)\s+(?:in|at)\s+)?"
        rf"{_PTR_TARGET}"
        rf"(?:\s*(?:\(\s*{_PTR_TARGET}(?:\s*[,;]\s*{_PTR_TARGET}|\s+{_PTR_TARGET})*\s*\)|(?:[,;:]|\s+(?:and|in|at|per))?\s+{_PTR_TARGET}))*"
        rf"\s*\.?$"
    )

    @staticmethod
    def _norm_normative_body(lines: list[str]) -> str:
        return " ".join(" ".join(ln.strip().split()) for ln in lines if ln.strip()).strip()

    def check_owner_drift(self) -> None:
        owners: dict[str, tuple[Doc, int, str]] = {}
        copies: list[tuple[str, Doc, int, str]] = []

        for doc in self.docs:
            cur_kind: str | None = None
            cur_id: str | None = None
            cur_line = 0
            cur_buf: list[str] = []
            for idx, ln in enumerate(doc.lines, 1):
                if doc.in_fence[idx - 1]:
                    if cur_kind is not None:
                        cur_buf.append(ln)
                    continue
                s = ln.strip()
                mo = self.OWNER_OPEN_RE.match(s)
                mc = self.COPY_OPEN_RE.match(s)
                if mo or mc:
                    if cur_kind is not None:
                        self.add(
                            doc,
                            cur_line,
                            "OWNER-DRIFT",
                            ERROR,
                            f"unclosed `<!-- {cur_kind}: {cur_id} -->` block (encountered new marker at {doc.name}:{idx})",
                            owner_id=cur_id,
                        )
                    if mo:
                        cur_kind, cur_id, cur_line, cur_buf = "owner", mo.group(1), idx, []
                    elif mc is not None:
                        cur_kind, cur_id, cur_line, cur_buf = "copy", mc.group(1), idx, []
                    continue
                if cur_kind == "owner" and self.OWNER_CLOSE_RE.match(s):
                    norm = self._norm_normative_body(cur_buf)
                    if cur_id is not None:
                        if cur_id in owners and owners[cur_id][2] != norm:
                            prev_doc, prev_ln, _ = owners[cur_id]
                            self.add(
                                doc,
                                cur_line,
                                "OWNER-DRIFT",
                                ERROR,
                                f"duplicate conflicting owning statement `{cur_id}` (first at {prev_doc.name}:{prev_ln})",
                                owner_id=cur_id,
                                owner_site=f"{prev_doc.name}:{prev_ln}",
                            )
                        else:
                            owners[cur_id] = (doc, cur_line, norm)
                    cur_kind = None
                    continue
                if cur_kind == "copy" and self.COPY_CLOSE_RE.match(s):
                    if cur_id is not None:
                        copies.append((cur_id, doc, cur_line, self._norm_normative_body(cur_buf)))
                    cur_kind = None
                    continue
                if cur_kind is not None:
                    cur_buf.append(ln)
            if cur_kind is not None:
                self.add(
                    doc,
                    cur_line,
                    "OWNER-DRIFT",
                    ERROR,
                    f"unclosed `<!-- {cur_kind}: {cur_id} -->` block reaching EOF at {doc.name}:{cur_line}",
                    owner_id=cur_id,
                )

        self.owner_markers_count = len(owners)
        self.copy_markers_count = len(copies)

        for cid, cdoc, cline, cnorm in copies:
            if cid not in owners:
                self.add(
                    cdoc,
                    cline,
                    "OWNER-DRIFT",
                    ERROR,
                    f"restated copy `{cid}` has no owning statement `<!-- owner: {cid} -->` in the file set",
                    owner_id=cid,
                )
                continue
            odoc, oline, onorm = owners[cid]
            if cnorm == onorm:
                continue  # exact repeat is permitted
            if self.POINTER_COPY_RE.match(cnorm):
                continue  # explicit pointer to owning section is permitted
            self.add(
                cdoc,
                cline,
                "OWNER-DRIFT",
                ERROR,
                (
                    f"restated copy of `{cid}` at {cdoc.name}:{cline} drifted from owner "
                    f"{odoc.name}:{oline} while retaining the same id"
                ),
                owner_id=cid,
                owner_site=f"{odoc.name}:{oline}",
                expected=onorm[:200],
                observed=cnorm[:200],
            )


# ---------------------------------------------------------------------------------------------------------------
# Checked-in CI scope classification validator (BD-009 / 9.4)
# ---------------------------------------------------------------------------------------------------------------


def _glob_to_regex(pattern: str) -> re.Pattern[str]:
    """Compile a POSIX path glob supporting `**`, `*`, and `?`."""
    pat = pattern.replace("\\", "/")
    out = ["^"]
    i = 0
    n = len(pat)
    while i < n:
        if pat[i : i + 3] == "**/":
            out.append("(?:.*/)?")
            i += 3
        elif pat[i : i + 2] == "**":
            out.append(".*")
            i += 2
        elif pat[i] == "*":
            out.append("[^/]*")
            i += 1
        elif pat[i] == "?":
            out.append("[^/]")
            i += 1
        else:
            out.append(re.escape(pat[i]))
            i += 1
    out.append("$")
    return re.compile("".join(out))


def _enumerate_root_globs(repo_root: pathlib.Path, patterns: list[str]) -> list[str]:
    """Return sorted repo-relative POSIX paths matching any pattern in `patterns`."""
    compiled = [_glob_to_regex(p) for p in patterns]
    # Walk only the top-level roots referenced by `patterns` so scans stay fast.
    walk_roots: set[pathlib.Path] = set()
    literal_files: list[str] = []
    for pat in patterns:
        norm = pat.replace("\\", "/").lstrip("./")
        if not any(ch in norm for ch in "*?"):
            fp = repo_root / norm
            if fp.is_file():
                literal_files.append(norm)
        else:
            head = norm.split("/", 1)[0]
            top = repo_root / head if head and not any(ch in head for ch in "*?") else repo_root
            if top.is_dir():
                walk_roots.add(top)
    found: set[str] = set(literal_files)
    for root in sorted(walk_roots):
        for p in root.rglob("*"):
            if not p.is_file():
                continue
            rel = p.relative_to(repo_root).as_posix()
            if any(rx.match(rel) for rx in compiled):
                found.add(rel)
    return sorted(found)


def check_scope(scope_path: str, repo_root: pathlib.Path) -> tuple[int, list[dict[str, Any]], dict[str, Any]]:
    """Verify every file under `covered_roots` is classified in `[[pass]]` or `[[exclude]]` with a reason."""
    sp = pathlib.Path(scope_path)
    if not sp.is_file():
        raise ValueError(f"missing scope file {sp}")
    try:
        doc = tomllib.loads(sp.read_text(encoding="utf-8"))
    except Exception as exc:  # noqa: BLE001
        raise ValueError(f"malformed scope TOML {sp}: {exc}") from exc
    if doc.get("schema") != 1:
        raise ValueError(f"scope TOML {sp} must declare schema = 1")
    covered_roots = list(doc.get("covered_roots", []))
    passes = list(doc.get("pass", []))
    excludes = list(doc.get("exclude", []))
    if not covered_roots or not passes:
        raise ValueError(f"scope TOML {sp} must declare non-empty `covered_roots` and `[[pass]]`")
    for ex in excludes:
        if not str(ex.get("glob", "")).strip() or not str(ex.get("reason", "")).strip():
            raise ValueError(f"scope TOML {sp}: every [[exclude]] requires non-empty `glob` and `reason`")

    pass_matchers = [
        (str(p["id"]), [_glob_to_regex(str(g)) for g in p.get("globs", [])])
        for p in passes
    ]
    exclude_matchers = [
        (str(ex["glob"]), str(ex["reason"]).strip(), _glob_to_regex(str(ex["glob"])))
        for ex in excludes
    ]

    discovered = _enumerate_root_globs(repo_root, [str(g) for g in covered_roots])
    findings: list[dict[str, Any]] = []
    pass_counts: dict[str, int] = {pid: 0 for pid, _ in pass_matchers}
    exclude_counts: dict[str, int] = {g: 0 for g, _, _ in exclude_matchers}
    unclassified: list[str] = []
    overlapping: list[str] = []

    for rel in discovered:
        matched_passes = [pid for pid, rxs in pass_matchers if any(rx.match(rel) for rx in rxs)]
        matched_excludes = [(g, rsn) for g, rsn, rx in exclude_matchers if rx.match(rel)]
        for pid in matched_passes:
            pass_counts[pid] += 1
        for g, _ in matched_excludes:
            exclude_counts[g] += 1
        if matched_passes and matched_excludes:
            overlapping.append(rel)
            findings.append({
                "check": "SCOPE-UNCLASSIFIED",
                "severity": ERROR,
                "file": rel,
                "line": 1,
                "msg": (
                    f"file `{rel}` matches both include pass(es) {matched_passes} "
                    f"and exclude rule(s) {[g for g, _ in matched_excludes]}"
                ),
            })
        elif not matched_passes and not matched_excludes:
            unclassified.append(rel)
            findings.append({
                "check": "SCOPE-UNCLASSIFIED",
                "severity": ERROR,
                "file": rel,
                "line": 1,
                "msg": (
                    f"unclassified file `{rel}` under covered_roots: add it to a [[pass]] or an [[exclude]] "
                    f"rule with a reason in {os.path.relpath(str(sp), str(repo_root))}"
                ),
            })

    summary = {
        "check": "plan_lint.scope",
        "scope_file": os.path.relpath(str(sp), str(repo_root)) if sp.is_relative_to(repo_root) else str(sp),
        "scope_digest": file_digests(str(sp)),
        "covered_files_total": len(discovered),
        "included_by_pass": pass_counts,
        "excluded_by_rule": exclude_counts,
        "unclassified_count": len(unclassified),
        "overlapping_count": len(overlapping),
        "verdict": "PASS" if not findings else "FAIL",
    }
    return (1 if findings else 0), findings, summary


def _extract_yaml_job(wf_text: str, job_name: str) -> str | None:
    m = re.search(rf"^  {re.escape(job_name)}:\n(.*?)(?=^  [a-zA-Z0-9_-]+:|\Z)", wf_text, re.M | re.S)
    return m.group(1) if m else None


def _strip_shell_comment(line: str) -> str:
    in_sq = False
    in_dq = False
    for idx, ch in enumerate(line):
        if ch == "'" and not in_dq:
            in_sq = not in_sq
        elif ch == '"' and not in_sq:
            in_dq = not in_dq
        elif ch == "#" and not in_sq and not in_dq and (idx == 0 or line[idx - 1].isspace()):
            return line[:idx].rstrip()
    return line.rstrip()


def _parse_job_step_commands(job_body: str) -> list[dict[str, Any]]:
    """Parse each `- name:` step in a GitHub Actions job into active, uncommented logical shell commands."""
    steps_out: list[dict[str, Any]] = []
    lines = job_body.splitlines()
    i = 0
    while i < len(lines):
        ln = lines[i]
        m_step = re.match(r"^      -\s+name:\s*(.+)$", ln)
        if not m_step:
            i += 1
            continue
        step_name = m_step.group(1).strip().strip("'\"")
        step_lines: list[str] = []
        i += 1
        while i < len(lines) and not re.match(r"^      -\s+", lines[i]):
            step_lines.append(lines[i])
            i += 1
        properties = [
            sl[8:] for sl in step_lines
            if sl.startswith("        ") and sl[8:9] not in ("", " ", "\t", "#")
        ]
        # This stdlib-only parser supports plain step mapping keys. Quoted keys
        # can decode to reserved names, and explicit or merge keys can add them.
        keys = [re.match(r"([A-Za-z][A-Za-z0-9_-]*)[ \t]*:(?=[ \t]|$)", prop) for prop in properties]
        continue_on_error = any(
            re.match(r"^continue-on-error:\s*true\b", prop, re.I) for prop in properties
        )
        run_lines: list[str] = []
        j = 0
        while j < len(step_lines):
            sl = step_lines[j]
            if sl.lstrip().startswith("#"):
                j += 1
                continue
            m_run_block = re.match(r"^( {8})run:\s*\|[-+]?\s*$", sl)
            m_run_inline = re.match(r"^( {8})run:\s*(.+)$", sl)
            if m_run_block:
                base_indent = len(m_run_block.group(1))
                j += 1
                while j < len(step_lines):
                    rl = step_lines[j]
                    if rl.strip() == "":
                        j += 1
                        continue
                    indent = len(rl) - len(rl.lstrip(" "))
                    if indent <= base_indent:
                        break
                    run_lines.append(rl[base_indent + 2 :] if len(rl) >= base_indent + 2 else rl.lstrip())
                    j += 1
                continue
            if m_run_inline and not m_run_inline.group(2).strip().startswith("|"):
                run_lines.append(m_run_inline.group(2).strip())
            j += 1

        # Join backslash-continued logical commands after stripping shell comments.
        cmds: list[str] = []
        buf = ""
        for rl in run_lines:
            cleaned = _strip_shell_comment(rl).strip()
            if not cleaned:
                continue
            if cleaned.endswith("\\"):
                buf = (buf + " " + cleaned[:-1].rstrip()).strip()
            else:
                full = (buf + " " + cleaned).strip() if buf else cleaned
                cmds.append(full)
                buf = ""
        if buf:
            cmds.append(buf)
        steps_out.append({
            "name": step_name,
            "continue_on_error": continue_on_error,
            "conditional": any(key and key.group(1) == "if" for key in keys),
            "unsupported_key": any(key is None for key in keys),
            "yaml_lines": [sl.strip() for sl in step_lines if not sl.lstrip().startswith("#")],
            "commands": cmds,
        })
    return steps_out


def validate_ci_workflow(wf_text: str) -> list[str]:
    """Parse `.github/workflows/ci.yml` structurally to verify BD-009 / 9.4 CI enforcement."""
    problems: list[str] = []
    uncommented_wf = "\n".join(ln for ln in wf_text.splitlines() if not ln.lstrip().startswith("#"))
    if not re.search(r"^\s*push:\s*$", uncommented_wf, re.M):
        problems.append("workflow missing uncommented `push:` trigger")
    if not re.search(r"^\s*pull_request:\s*$", uncommented_wf, re.M):
        problems.append("workflow missing uncommented `pull_request:` trigger")

    # 1. Check aggregate job depends on plan_lint and fails if plan_lint did not succeed
    agg_body = _extract_yaml_job(wf_text, "aggregate")
    if agg_body is None:
        problems.append("missing `aggregate` job")
    else:
        agg_uncommented = "\n".join(ln for ln in agg_body.splitlines() if not ln.lstrip().startswith("#"))
        m_needs_inline = re.search(r"^\s*needs:\s*\[([^\]]+)\]", agg_uncommented, re.M)
        needs_items: set[str] = set()
        if m_needs_inline:
            needs_items = {x.strip().strip("'\"") for x in m_needs_inline.group(1).split(",") if x.strip()}
        else:
            m_needs_blk = re.search(r"^\s*needs:\s*\n((?:\s+-\s+\S+\s*\n?)+)", agg_uncommented, re.M)
            if m_needs_blk:
                needs_items = {
                    re.sub(r"^\s*-\s*", "", ln).strip().strip("'\"")
                    for ln in m_needs_blk.group(1).splitlines()
                    if ln.strip()
                }
        if "plan_lint" not in needs_items:
            problems.append("`aggregate.needs` does not include `plan_lint`")
        if re.search(r"^\s*if:\s*always\(\)", agg_uncommented, re.M):
            if "needs.plan_lint.result" not in agg_uncommented:
                problems.append("`aggregate` uses `if: always()` without gating on `needs.plan_lint.result`")

    # 2. Check plan_lint job
    job_body = _extract_yaml_job(wf_text, "plan_lint")
    if job_body is None:
        problems.append("missing `plan_lint` job")
        return problems
    job_uncommented = "\n".join(ln for ln in job_body.splitlines() if not ln.lstrip().startswith("#"))
    if not re.search(r"^\s*contents:\s*read\b", job_uncommented, re.M):
        problems.append("missing uncommented `contents: read` permission in `plan_lint` job")

    steps = _parse_job_step_commands(job_body)
    has_scope_cmd = False
    has_pass1_cmd = False
    has_pass2_cmd = False
    has_selftest_cmd = False
    has_e2e_cmd = False
    has_receipt_check = False
    has_strict_upload = False
    receipt_paths = (
        "ci-receipts/plan-lint-scope.json",
        "ci-receipts/plan-lint-live-pass1.ndjson",
        "ci-receipts/plan-lint-live-pass2.ndjson",
        "ci-receipts/plan-lint-self-test.json",
        "ci-receipts/bd-009-plan-lint.ndjson",
    )

    swallow_re = re.compile(r"(?:\|\|\s*(?:true|:|exit\s+0)\b|;\s*true\b|\bset\s+\+e\b)")
    download_re = re.compile(r"\b(?:curl|wget|pip\s+install)\b")

    for st in steps:
        sname = st["name"]
        if st["continue_on_error"]:
            problems.append(f"plan_lint step `{sname}` sets `continue-on-error: true`")
        yaml_lines = st["yaml_lines"]
        if "name: ci-plan-lint-artifacts" in yaml_lines:
            has_strict_upload = (
                any(line.startswith("uses: actions/upload-artifact@") for line in yaml_lines)
                and "if-no-files-found: error" in yaml_lines
                and all(path in yaml_lines for path in receipt_paths)
            )
        cmds = st["commands"]
        if not cmds:
            continue
        has_pipefail = any(
            re.search(r"\bset\b[^\n]*(?:-[a-zA-Z]*o\s+pipefail|-[a-zA-Z]*e[a-zA-Z]*o\s+pipefail|-euo\s+pipefail)", c)
            for c in cmds
        )
        step_text = "\n".join(cmds)
        required_step = False
        if "set -euo pipefail" in cmds and all(f"test -s {path}" in cmds for path in receipt_paths):
            has_receipt_check = True
            required_step = True
        for cmd in cmds:
            if swallow_re.search(cmd):
                problems.append(f"plan_lint step `{sname}` swallows errors: `{cmd[:90]}`")
            if download_re.search(cmd):
                problems.append(f"plan_lint step `{sname}` makes unpinned download: `{cmd[:90]}`")
            if "|" in cmd and ("plan_lint.py" in cmd or "bd-009-plan-lint.sh" in cmd) and not has_pipefail:
                problems.append(f"plan_lint step `{sname}` pipes lint output without `set -euo pipefail`")

            if "planning/tools/plan_lint.py" in cmd:
                if "--check-scope" in cmd and "planning/tools/plan_lint_scope.toml" in cmd:
                    has_scope_cmd = True
                if "--self-test" in cmd:
                    has_selftest_cmd = True
                if (
                    "--source auto" in cmd
                    and "--require-lmeaning" in cmd
                    and "--require-reg-parity" in cmd
                    and "--render-manifest planning/tools/plan_render_manifest.json" in cmd
                    and "COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md" in cmd
                    and ("doc_files" in cmd and "find docs" in step_text)
                    and ("contract_files" in cmd and "find crates" in step_text and "CONTRACT.md" in step_text)
                ):
                    has_pass1_cmd = True
                    required_step = True
                if (
                    "--source auto" in cmd
                    and "--require-lmeaning" in cmd
                    and "--require-reg-parity" in cmd
                    and ("draft_parts" in cmd and "find planning/draft" in step_text and "P*.md" in step_text)
                    and "planning/PLAN_SPINE.md" in cmd
                ):
                    has_pass2_cmd = True
                    required_step = True
            if "tests/e2e/bd-009-plan-lint.sh" in cmd:
                has_e2e_cmd = True
                required_step = True
        if required_step and st["conditional"]:
            problems.append(f"plan_lint required step `{sname}` must run without an `if:` condition")
        if required_step and st["unsupported_key"]:
            problems.append(f"plan_lint required step `{sname}` contains an unsupported YAML step key")

    if not has_scope_cmd:
        problems.append("plan_lint job missing active `--check-scope planning/tools/plan_lint_scope.toml` step")
    if not has_pass1_cmd:
        problems.append(
            "plan_lint job missing active Pass 1 command linting COMPREHENSIVE_PLAN, docs/, and crates/*/CONTRACT.md "
            "with --source auto --require-lmeaning --require-reg-parity --render-manifest"
        )
    if not has_pass2_cmd:
        problems.append(
            "plan_lint job missing active Pass 2 command linting planning/draft/P*.md and planning/PLAN_SPINE.md "
            "with --source auto --require-lmeaning --require-reg-parity"
        )
    if not has_selftest_cmd:
        problems.append("plan_lint job missing active `planning/tools/plan_lint.py --self-test` step")
    if not has_e2e_cmd:
        problems.append("plan_lint job missing active `tests/e2e/bd-009-plan-lint.sh` step")
    if not has_receipt_check:
        problems.append("plan_lint job must verify that all five receipt files exist and are nonempty")
    if not has_strict_upload:
        problems.append("ci-plan-lint-artifacts must upload all five receipt paths with if-no-files-found: error")

    return problems


# ---------------------------------------------------------------------------------------------------------------
# Programmatic lint runner (reused by CLI and --self-test)
# ---------------------------------------------------------------------------------------------------------------


def run_lint(
    files: list[str],
    *,
    source: str = "auto",
    registry_path: str = DEFAULT_REGISTRY,
    toml_dir: str = DEFAULT_TOML_DIR,
    plan_path: str | None = DEFAULT_PLAN,
    spine_path: str | None = DEFAULT_SPINE,
    no_spine: bool = False,
    remap_applied: str = "all",
    check_remaps: bool = False,
    all_numbers: bool = False,
    render_manifest: str | None = None,
    render_root: str | None = None,
    render_dest_root: str | None = None,
    require_lmeaning: bool = False,
    require_reg_parity: bool = False,
) -> tuple[int, list[dict[str, Any]], dict[str, Any]]:
    mode = resolve_source_mode(source, toml_dir)
    docs = [Doc(p) for p in files]

    # Collect §44.3 verbs from the file set, or fallback to plan_path in bootstrap mode when linting docs/
    extra_verb_lines: list[str] = []
    has_44_in_docs = any(any(ln.startswith("| Canonical | Class | Effect") for ln in d.lines) for d in docs)
    if has_44_in_docs:
        for d in docs:
            extra_verb_lines.extend(d.lines)
    elif mode == "bootstrap" and plan_path and os.path.isfile(plan_path):
        extra_verb_lines = pathlib.Path(plan_path).read_text(encoding="utf-8").splitlines()

    registry = Registry(
        registry_path,
        source_mode=mode,
        toml_dir=toml_dir if mode == "toml" else None,
        extra_verb_lines=extra_verb_lines,
    )
    spine = set() if no_spine else spine_sections(spine_path)
    applied = [k.strip() for k in remap_applied.split(",") if k.strip()]
    if check_remaps:
        applied = []
    elif "all" in applied:
        applied = sorted({d.key for d in docs})

    linter = Linter(
        docs,
        registry,
        spine,
        all_numbers=all_numbers,
        remap_applied=applied,
        render_manifest=render_manifest,
        render_root=render_root,
        render_dest_root=render_dest_root,
        require_lmeaning=require_lmeaning,
        require_reg_parity=require_reg_parity,
    )
    findings = linter.run()

    by_check: Counter[str] = Counter()
    by_sev: Counter[str] = Counter()
    by_file: dict[str, Counter[str]] = defaultdict(Counter)
    for f in findings:
        n = f.get("count", 1) if f["check"] == "NUM-UNLABELLED" and not all_numbers else 1
        by_check[f["check"]] += n
        by_sev[f["severity"]] += 1
        by_file[f["file"] or "-"][f["check"]] += n

    doc_digests = {os.path.relpath(d.path, REPO_ROOT) if os.path.isabs(d.path) else d.path: file_digests(d.path) for d in docs}
    summary: dict[str, Any] = {
        "files": [d.name for d in docs],
        "source_mode": registry.source_mode,
        "registry": os.path.relpath(registry.path, REPO_ROOT) if os.path.exists(registry.path) else registry.path,
        "input_digests": registry.input_digests,
        "file_digests": doc_digests,
        "canonical_codes": len(registry.codes),
        "sec76_codes": linter.sec76_codes,
        "lmeaning_pairs": linter.lmeaning_report,
        "owner_copy_markers": {
            "owners": linter.owner_markers_count,
            "copies": linter.copy_markers_count,
            "status": (
                "active"
                if (linter.owner_markers_count or linter.copy_markers_count)
                else "none_present_in_linted_files"
            ),
        },
        "findings_by_severity": dict(by_sev),
        "findings_by_check": dict(sorted(by_check.items())),
        "findings_by_file": {k: dict(sorted(v.items())) for k, v in sorted(by_file.items())},
    }
    if any(d.name == "COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md" for d in docs):
        plan_findings = [f for f in findings if f["file"] == "COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md"]
        obs_fpipe = sum(1 for f in plan_findings if f["check"] == "FPIPE")
        obs_num_recs = sum(1 for f in plan_findings if f["check"] == "NUM-UNLABELLED")
        summary["warning_baseline_comparison"] = {
            "expected": WARNING_BASELINE_ASSEMBLED,
            "observed": {"FPIPE": obs_fpipe, "NUM-UNLABELLED_records": obs_num_recs},
            "matches_baseline": (
                obs_fpipe == WARNING_BASELINE_ASSEMBLED["FPIPE"]
                and obs_num_recs == WARNING_BASELINE_ASSEMBLED["NUM-UNLABELLED_records"]
            ),
        }
    exit_code = 1 if by_sev.get(ERROR) else 0
    return exit_code, findings, summary


# ---------------------------------------------------------------------------------------------------------------
# Built-in self-test suite (BD-009 unit, property, golden, and isolated negative tests)
# ---------------------------------------------------------------------------------------------------------------


def run_self_test(repo_root: pathlib.Path) -> dict[str, Any]:
    fdir = repo_root / "data/fixtures/bd-009"
    plan_file = str(repo_root / "COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md")
    reg_file = str(repo_root / "planning/draft/REGISTRIES.md")
    spine_file = str(repo_root / "planning/PLAN_SPINE.md")
    render_mf = str(repo_root / "planning/tools/plan_render_manifest.json")
    passed: list[str] = []
    failures: list[str] = []

    def check(name: str, cond: bool, msg: str = "") -> None:
        if cond:
            passed.append(name)
        else:
            failures.append(f"{name}: {msg}")

    # 1. Golden: current post-R10 assembled plan + bootstrap REGISTRIES.md + BD-385 render manifest
    rc, findings, summary = run_lint(
        [plan_file],
        source="bootstrap",
        registry_path=reg_file,
        spine_path=spine_file,
        render_manifest=render_mf,
        render_root=str(repo_root),
        require_lmeaning=True,
        require_reg_parity=True,
    )
    errs = [f for f in findings if f["severity"] == ERROR]
    ocm = summary.get("owner_copy_markers", {})
    check(
        "golden.assembled_plan_zero_errors_and_272_parity",
        rc == 0
        and len(errs) == 0
        and summary["source_mode"] == "bootstrap"
        and summary["canonical_codes"] == 272
        and summary["sec76_codes"] == 272
        and summary["lmeaning_pairs"]["total"] == 6
        and summary["lmeaning_pairs"]["decided"] == 6
        and summary["lmeaning_pairs"]["undecided"] == 0
        and ocm.get("owners") == 0
        and ocm.get("copies") == 0
        and ocm.get("status") == "none_present_in_linted_files",
        f"rc={rc} errs={errs[:3]} canon={summary['canonical_codes']} sec76={summary['sec76_codes']} lm={summary['lmeaning_pairs']} ocm={ocm}",
    )

    registry_text = pathlib.Path(reg_file).read_text(encoding="utf-8")
    first_pair = "  - 209 IntradayCap ⊂ 230 EvidenceCeilingExceeded;\n"
    another_pair = "  - 207 Conflicted ⊃ 248 ConflictedLinkJoin;\n"
    denominator_mutations = (
        ("unrecognized_header", registry_text.replace("Same-meaning pairs", "Same meaning pairs", 1), 0),
        ("omitted_pair", registry_text.replace(another_pair, "", 1), 5),
        ("duplicate_pair", registry_text.replace(another_pair, first_pair, 1), 6),
    )
    missed_denominator_mutants = []
    with tempfile.TemporaryDirectory() as td:
        for name, mutated, parsed in denominator_mutations:
            fixture = pathlib.Path(td) / f"{name}.md"
            fixture.write_text(mutated, encoding="utf-8")
            rc_mut, found, summary_mut = run_lint(
                [plan_file], source="bootstrap", registry_path=str(fixture), spine_path=spine_file,
                require_lmeaning=True, require_reg_parity=True,
            )
            if (
                mutated == registry_text or rc_mut != 1 or summary_mut["lmeaning_pairs"]["total"] != parsed
                or not any(
                    f["check"] == "LMEANING-UNDECIDED"
                    and f["severity"] == ERROR
                    and "expected 6 distinct L-MEANING source pairs" in f["msg"]
                    for f in found
                )
            ):
                missed_denominator_mutants.append(name)
    check("mutation.lmeaning_source_denominator", not missed_denominator_mutants, str(missed_denominator_mutants))

    # 2. Golden: Pass 1 (plan + docs/ + crates/*/CONTRACT.md) and Pass 2 (planning/draft/P*.md + PLAN_SPINE.md)
    doc_files = sorted(str(p) for p in (repo_root / "docs").rglob("*.md") if p.is_file())
    contract_files = sorted(str(p) for p in (repo_root / "crates").glob("*/CONTRACT.md") if p.is_file())
    rc_d, f_d, _ = run_lint(
        [plan_file] + doc_files + contract_files,
        source="bootstrap",
        registry_path=reg_file,
        plan_path=plan_file,
        spine_path=spine_file,
        require_lmeaning=True,
        require_reg_parity=True,
    )
    errs_d = [f for f in f_d if f["severity"] == ERROR]
    check("golden.live_docs_and_contracts_zero_errors", rc_d == 0 and not errs_d, f"errs={errs_d[:5]}")

    draft_parts = sorted(str(p) for p in (repo_root / "planning/draft").glob("P*.md") if p.is_file())
    rc_p2, f_p2, s_p2 = run_lint(
        draft_parts + [spine_file],
        source="bootstrap",
        registry_path=reg_file,
        plan_path=plan_file,
        spine_path=spine_file,
        require_lmeaning=True,
        require_reg_parity=True,
    )
    errs_p2 = [f for f in f_p2 if f["severity"] == ERROR]
    check(
        "golden.pass2_draft_parts_and_spine_zero_errors",
        rc_p2 == 0 and not errs_p2 and s_p2["sec76_codes"] == 272 and s_p2["lmeaning_pairs"].get("decided") == 6,
        f"rc={rc_p2} errs={errs_p2[:5]} sec76={s_p2.get('sec76_codes')}",
    )

    # 3. Property: linting the same snapshot twice gives identical normalized findings
    rc2, findings2, summary2 = run_lint(
        [plan_file],
        source="bootstrap",
        registry_path=reg_file,
        spine_path=spine_file,
    )
    check(
        "property.idempotent_double_lint",
        rc2 == 0 and findings2 == [f for f in findings if f["check"] != "GEN-HAND-EDIT"]
        and summary2["canonical_codes"] == summary["canonical_codes"],
        "two runs over same plan snapshot differed",
    )

    # 4. Isolated seed checks from data/fixtures/bd-009/index.json
    index_path = fdir / "index.json"
    if not index_path.is_file():
        failures.append(f"fixtures.index_missing: {index_path} not found")
    else:
        idx_doc = json.loads(index_path.read_text(encoding="utf-8"))
        # Verify all pinned digests
        pin_errs: list[str] = []
        for rel, exp_dig in sorted(idx_doc.get("pinned_files", {}).items()):
            fp = repo_root / rel
            if not fp.is_file():
                pin_errs.append(f"missing:{rel}")
            elif plan_render.blake3_file(fp) != exp_dig:
                pin_errs.append(f"mismatch:{rel}")
        check("golden.all_bd009_fixtures_pinned", not pin_errs, f"pin_errs={pin_errs}")

        for case in idx_doc.get("cases", []):
            cid = case["id"]
            kind = case.get("kind", "seed")
            c_files = [str(repo_root / p) for p in case["files"]]
            c_reg = str(repo_root / case["registry"]) if case.get("registry") else reg_file
            c_src = case.get("source", "bootstrap")
            c_tdir = str(repo_root / case["toml_dir"]) if case.get("toml_dir") else DEFAULT_TOML_DIR
            c_rmf = str(repo_root / case["render_manifest"]) if case.get("render_manifest") else None
            c_req_lm = bool(case.get("require_lmeaning", False))
            c_req_rp = bool(case.get("require_reg_parity", False))

            if kind == "malformed_registry":
                exp_substr = case.get("expected_msg_contains")
                try:
                    run_lint(c_files, source=c_src, registry_path=c_reg, toml_dir=c_tdir, spine_path=spine_file)
                    check(f"case.{cid}", False, "expected malformed registry error (exit 2), got exit 0/1")
                except (OSError, ValueError) as exc:
                    ok_m = (exp_substr is None) or (exp_substr in str(exc))
                    check(f"case.{cid}", ok_m, f"error `{exc}` missing `{exp_substr}`")
                continue

            crc, cfindings, csum = run_lint(
                c_files,
                source=c_src,
                registry_path=c_reg,
                toml_dir=c_tdir,
                plan_path=plan_file,
                spine_path=spine_file,
                render_manifest=c_rmf,
                render_root=str(repo_root),
                require_lmeaning=c_req_lm,
                require_reg_parity=c_req_rp,
            )
            cerrs = [f for f in cfindings if f["severity"] == ERROR]
            exp_exit = case["expected_exit"]
            exp_check = case.get("expected_check")
            exp_checks = case.get("expected_checks")
            exp_err_count = case.get("expected_error_count")
            exp_substr = case.get("expected_msg_contains")
            exp_codes = case.get("expected_codes")

            ok = crc == exp_exit
            if exp_err_count is not None:
                ok = ok and (len(cerrs) == exp_err_count)
            if exp_check is not None:
                ok = ok and len(cerrs) >= 1 and all(e["check"] == exp_check for e in cerrs)
            if exp_checks is not None:
                ok = ok and sorted(e["check"] for e in cerrs) == sorted(exp_checks)
            if exp_substr is not None:
                ok = ok and any(exp_substr in e["msg"] for e in cerrs)
            if exp_codes is not None:
                got_codes = sorted(e.get("code") for e in cerrs if e.get("code"))
                ok = ok and (got_codes == sorted(exp_codes))
            if case.get("expected_source_mode"):
                ok = ok and (csum["source_mode"] == case["expected_source_mode"])
            check(
                f"case.{cid}",
                ok,
                f"exit={crc} (exp {exp_exit}) errs={cerrs}",
            )

        # 5. Property: bootstrap vs TOML source parity on identical fixture snapshot + full assembled plan
        toml_dir = fdir / "toml_source"
        clean_doc = str(fdir / "seeds/clean_doc.md")
        seed_verb = str(fdir / "seeds/bad_verb.md")
        seed_crate = str(fdir / "seeds/bad_crate.md")
        seed_flag = str(fdir / "seeds/bad_flag.md")
        seed_ref = str(fdir / "seeds/bad_refusal.md")
        seed_tomb = str(fdir / "seeds/tombstone.md")
        if toml_dir.is_dir():
            parity_ok = True
            parity_err = ""
            for target_doc in [plan_file, clean_doc, seed_verb, seed_crate, seed_flag, seed_ref, seed_tomb]:
                rb, fb, sb = run_lint([target_doc], source="bootstrap", registry_path=reg_file, plan_path=plan_file, spine_path=spine_file)
                rt, ft, st = run_lint([target_doc], source="toml", toml_dir=str(toml_dir), spine_path=spine_file)
                eb = [(e["check"], e["line"]) for e in fb if e["severity"] == ERROR]
                et = [(e["check"], e["line"]) for e in ft if e["severity"] == ERROR]
                if rb != rt or eb != et or sb["source_mode"] != "bootstrap" or st["source_mode"] != "toml" or sb["canonical_codes"] != st["canonical_codes"]:
                    parity_ok = False
                    parity_err = f"{target_doc}: boot=({rb},{eb},{sb['canonical_codes']}) toml=({rt},{et},{st['canonical_codes']})"
                    break
            check("property.bootstrap_vs_toml_source_parity", parity_ok, parity_err)

    # 6. Scope classification (9.4): live repo clean + unclassified new file negative
    scope_path = repo_root / "planning/tools/plan_lint_scope.toml"
    if scope_path.is_file():
        rc_sc, f_sc, s_sc = check_scope(str(scope_path), repo_root)
        check(
            "scope.live_classification_clean",
            rc_sc == 0 and not f_sc and s_sc["unclassified_count"] == 0 and s_sc["overlapping_count"] == 0,
            f"rc={rc_sc} errs={f_sc[:3]}",
        )
        with tempfile.TemporaryDirectory() as td:
            fake_root = pathlib.Path(td)
            (fake_root / "planning").mkdir(parents=True)
            (fake_root / "docs").mkdir(parents=True)
            (fake_root / "crates/fpline-core").mkdir(parents=True)
            (fake_root / "COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md").write_text("# Plan\n", encoding="utf-8")
            (fake_root / "planning/unclassified_normative_spec.md").write_text("# Unclassified\n", encoding="utf-8")
            rc_un, f_un, _ = check_scope(str(scope_path), fake_root)
            check(
                "scope.unclassified_file_fails",
                rc_un == 1
                and len(f_un) == 1
                and f_un[0]["check"] == "SCOPE-UNCLASSIFIED"
                and f_un[0]["file"] == "planning/unclassified_normative_spec.md",
                f"rc={rc_un} f={f_un}",
            )
    else:
        failures.append(f"scope.missing: {scope_path}")

    # 7. CI workflow structural wiring & bypass-negative guards (9.4)
    ci_path = repo_root / ".github/workflows/ci.yml"
    if ci_path.is_file():
        wf_text = ci_path.read_text(encoding="utf-8")
        wf_probs = validate_ci_workflow(wf_text)
        check("ci.workflow_wiring_valid", not wf_probs, f"problems={wf_probs}")
        wf_muts = [
            ("or_true", wf_text.replace("plan-lint-live-pass1.ndjson", "plan-lint-live-pass1.ndjson || true", 1)),
            ("commented_pass1", wf_text.replace("          python3 planning/tools/plan_lint.py \\\n            --source auto \\\n            --require-lmeaning \\\n            --require-reg-parity \\\n            --render-manifest", "          # python3 planning/tools/plan_lint.py \\\n            # --source auto \\\n            # --require-lmeaning \\\n            # --require-reg-parity \\\n            # --render-manifest", 1)),
            ("missing_require_lmeaning", wf_text.replace("            --require-lmeaning \\\n", "", 1)),
            ("missing_aggregate_needs", wf_text.replace("needs: [lane, plan_lint]", "needs: [lane]", 1)),
            ("missing_aggregate_gate", wf_text.replace("needs.plan_lint.result", "needs.other.result")),
            ("continue_on_error", wf_text.replace("      - name: Run GATE-PLAN-LINT-01 Pass 1", "      - name: Run GATE-PLAN-LINT-01 Pass 1\n        continue-on-error: true", 1)),
            ("missing_pipefail", wf_text.replace("          set -euo pipefail\n          mkdir -p ci-receipts\n          mapfile -t doc_files", "          mkdir -p ci-receipts\n          mapfile -t doc_files", 1)),
            ("missing_pass2_spine", wf_text.replace("            planning/PLAN_SPINE.md \\\n", "", 1)),
        ]
        missed_muts = [mname for mname, mtext in wf_muts if mtext == wf_text or not validate_ci_workflow(mtext)]
        check("ci.workflow_bypass_negatives", not missed_muts, f"missed={missed_muts}")
        required_steps = (
            "Run GATE-PLAN-LINT-01 Pass 1",
            "Run GATE-PLAN-LINT-01 Pass 2",
            "Run BD-009 FMT-TESTLOG-1 e2e verification",
            "Require all GATE-PLAN-LINT-01 receipts",
        )
        missing_guards = []
        for step in required_steps:
            for key, expected in (
                ("if", "must run without an"),
                ("'if'", "unsupported YAML step key"),
                (r'"\x69f"', "unsupported YAML step key"),
                (r'"\u0069f"', "unsupported YAML step key"),
                ("<<", "unsupported YAML step key"),
            ):
                variant, edits = re.subn(
                    rf"(^      - name: {re.escape(step)}[^\n]*$)",
                    lambda match: f"{match[1]}\n        {key}: " + "${{ false }}",
                    wf_text, count=1, flags=re.M,
                )
                if edits != 1 or not any(
                    step in p and expected in p for p in validate_ci_workflow(variant)
                ):
                    missing_guards.append(f"{step} ({key})")
        for name, variant, diagnostic in (
            (
                "missing_receipt_check",
                wf_text.replace("          test -s ci-receipts/bd-009-plan-lint.ndjson\n", "", 1),
                "must verify that all five receipt files exist and are nonempty",
            ),
            (
                "warn_on_missing_receipts",
                wf_text.replace(
                    "            ci-receipts/bd-009-plan-lint.ndjson\n          if-no-files-found: error",
                    "            ci-receipts/bd-009-plan-lint.ndjson\n          if-no-files-found: warn",
                    1,
                ),
                "must upload all five receipt paths with if-no-files-found: error",
            ),
        ):
            if variant == wf_text or not any(diagnostic in p for p in validate_ci_workflow(variant)):
                missing_guards.append(name)
        check("ci.workflow_required_steps_and_receipts", not missing_guards, str(missing_guards))
    else:
        failures.append(f"ci.missing: {ci_path}")

    return {
        "check": "plan_lint.self_test",
        "cases_passed": len(passed),
        "cases_failed": len(failures),
        "passed": passed,
        "failures": failures,
        "verdict": "PASS" if not failures else "FAIL",
    }


# ---------------------------------------------------------------------------------------------------------------
# Main
# ---------------------------------------------------------------------------------------------------------------


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description="Lint the franken_pipelines plan and docs against registries (NDJSON out).")
    ap.add_argument("files", nargs="*", help="assembled plan, draft Parts, or docs markdown files")
    ap.add_argument("--source", choices=["auto", "bootstrap", "toml"], default="auto",
                    help="registry input mode: auto (toml when present, else bootstrap), bootstrap, or toml")
    ap.add_argument("--registry", default=DEFAULT_REGISTRY, help="bootstrap REGISTRIES.md (default: %(default)s)")
    ap.add_argument("--toml-dir", default=DEFAULT_TOML_DIR, help="canonical registries/*.toml dir (default: %(default)s)")
    ap.add_argument("--plan", default=DEFAULT_PLAN, help="plan file for §44.3 verb supplement in bootstrap mode")
    ap.add_argument("--spine", default=DEFAULT_SPINE, help="PLAN_SPINE.md for planned sections (default: %(default)s)")
    ap.add_argument("--no-spine", action="store_true", help="treat every unresolved § reference as broken")
    ap.add_argument("--remap-applied", default="all",
                    help="comma-separated file keys whose REMAP is applied, or 'all'")
    ap.add_argument("--check-remaps", action="store_true", help="re-enable REF-REMAP checks for every file")
    ap.add_argument("--render-manifest", default=None, help="plan_render_manifest.json for GEN-HAND-EDIT checks")
    ap.add_argument("--render-root", default=None, help="source root for plan_render manifest")
    ap.add_argument("--render-dest-root", default=None, help="destination root for plan_render manifest")
    ap.add_argument("--require-lmeaning", action="store_true", help="require dated §0.8 L-MEANING dispositions")
    ap.add_argument("--require-reg-parity", action="store_true", help="require parseable §7.6 refusal table and verb mirror")
    ap.add_argument("--check-scope", default=None, help="validate checked-in plan_lint_scope.toml coverage and exit")
    ap.add_argument("--list-lmeaning", action="store_true", help="print L-MEANING pair evidence report and exit")
    ap.add_argument("--all-numbers", action="store_true", help="one NUM-UNLABELLED finding per sentence")
    ap.add_argument("--quiet", action="store_true", help="print only the summary line")
    ap.add_argument("--self-test", action="store_true", help="run built-in BD-009 self-test suite")
    ap.add_argument("--root", default=REPO_ROOT, help="repository root for --self-test / --check-scope")
    ap.add_argument("--json", action="store_true", help="compact JSON output for --self-test / --check-scope")
    args = ap.parse_args(argv)

    if args.self_test:
        rep = run_self_test(pathlib.Path(args.root).resolve())
        if args.json:
            print(json.dumps(rep, ensure_ascii=False, sort_keys=True, separators=(",", ":")))
        else:
            print(f"plan_lint --self-test: {rep['verdict']} (passed={rep['cases_passed']}, failed={rep['cases_failed']})")
            for fail in rep["failures"]:
                print(f"  FAIL: {fail}", file=sys.stderr)
        return 0 if rep["verdict"] == "PASS" else 1

    if args.check_scope:
        try:
            rc, findings, summary = check_scope(args.check_scope, pathlib.Path(args.root).resolve())
        except (OSError, ValueError) as exc:
            print(json.dumps({"check": "INPUT", "severity": ERROR, "msg": str(exc)}))
            return 2
        if args.json:
            print(json.dumps({"summary": summary, "findings": findings}, ensure_ascii=False, sort_keys=True, separators=(",", ":")))
        else:
            if not args.quiet:
                for f in findings:
                    print(json.dumps(f, ensure_ascii=False))
            print(json.dumps({"summary": summary}, ensure_ascii=False))
        return rc

    if not args.files:
        ap.print_help(sys.stderr)
        return 2

    try:
        rc, findings, summary = run_lint(
            args.files,
            source=args.source,
            registry_path=args.registry,
            toml_dir=args.toml_dir,
            plan_path=args.plan,
            spine_path=args.spine,
            no_spine=args.no_spine,
            remap_applied=args.remap_applied,
            check_remaps=args.check_remaps,
            all_numbers=args.all_numbers,
            render_manifest=args.render_manifest,
            render_root=args.render_root,
            render_dest_root=args.render_dest_root,
            require_lmeaning=args.require_lmeaning,
            require_reg_parity=args.require_reg_parity,
        )
    except (OSError, ValueError) as exc:
        print(json.dumps({"check": "INPUT", "severity": ERROR, "msg": str(exc)}))
        return 2

    if args.list_lmeaning:
        print(json.dumps(summary["lmeaning_pairs"], ensure_ascii=False, indent=2))
        return rc if args.require_lmeaning else 0

    if not args.quiet:
        for f in findings:
            print(json.dumps(f, ensure_ascii=False))
    print(json.dumps({"summary": summary}, ensure_ascii=False))
    return rc


if __name__ == "__main__":
    sys.exit(main())
