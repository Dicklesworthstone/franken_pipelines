#!/usr/bin/env python3
"""plan_lint.py: lint the franken_pipelines plan, or its drafts, against the canonical registries.

Usage:
    plan_lint.py [--registry PATH] [--spine PATH] [--no-spine] [--remap-applied KEYS] [--all-numbers] [--quiet]
                 FILE [FILE ...]

FILE is the assembled plan (one markdown file) or a list of draft Parts. The set of files given is the
"file set": section references resolve against its headings, and duplicate definitions are counted across it.

Output is NDJSON on stdout. Each finding is one line:
    {"check": "...", "severity": "error|warning", "file": "...", "line": N, "msg": "...", ...}
The last line is {"summary": {...}} with counts by check, severity and file.

Exit status: 0 when no error-class finding exists, 1 when at least one does, 2 on a usage or input error.

Checks (severity):
    REF-UNKNOWN      error    an FPLINE-REF-nnn / REF-nnn code that is not in the canonical refusal table
    REF-TOMBSTONED   error    a retired code is cited (the finding names its replacement)
    REF-REMAP        error    a code this file must renumber under the REMAP table (file key + old code); once a
                              file's renumbering is applied, pass --remap-applied P3a,P5 (some targets reuse a
                              number the same file used before, e.g. P3a 231 -> 220 while P3a 220 -> 260)
    REF-DUP-DEF      error    a refusal code defined more than once (a row of a table whose header starts with
                              "Code", or an item of a prose list led by "Refusals …:" or "Codes:")
    ID-DUP-DEF       error    a GATE-/KILL-/KA-/INV-/OPEN- id defined more than once
                              (definition = first cell of a table row, or a bold span that starts with the id,
                              as in a bold-led bullet `- **INV-SUB-17.** ...`)
    WORD-BANNED      error    S1 banned words (robust, seamless, cutting-edge, leverage as a verb, unlock,
                              empower, holistic); "robustness" is a warning; quoted standard names, code
                              spans and identifiers are exempt
    FPIPE            error    `fpipe` / `FPIPE` leftovers (warning inside a path or the D-32 name-clash note)
    ADMIN-MINT       error    `fpline admin token mint` (the canonical human mint verb is `fpline auth mint`)
    KEY-GRAMMAR      error    an fpline1: key that does not follow
                              fpline1:<world>:<family>:<scope>:<subject>:<tcoord>:g<gen>; a legacy fpl1: key;
                              the retired family `post` or replay word `already_recorded`
    XREF-BROKEN      error    a §N reference that is not a heading in the file set (nor a planned spine section)
    XREF-NOT-IN-SET  warning  a §N reference to a section the spine plans but the file set does not contain
    NUM-UNLABELLED   warning  heuristic: sentences holding a number but no [FACT]/[DESIGN]/[HYP]/[TARGET]/[OPEN]
                              label; one summary finding per file (per sentence with --all-numbers)

Suppression: put `<!-- plan-lint: allow CHECK[,CHECK] -->` on the same line or the line before.

Stdlib only. The registry is the markdown file planning/draft/REGISTRIES.md; the linter reads the first table after
each `<!-- registry:NAME -->` marker (NAME in refusals, tombstones, remap).
"""

import argparse
import json
import os
import re
import sys
from collections import Counter, defaultdict

HERE = os.path.dirname(os.path.abspath(__file__))
DEFAULT_REGISTRY = os.path.normpath(os.path.join(HERE, "..", "draft", "REGISTRIES.md"))
DEFAULT_SPINE = os.path.normpath(os.path.join(HERE, "..", "PLAN_SPINE.md"))

ERROR, WARNING = "error", "warning"

# ---------------------------------------------------------------------------------------------------------------
# Markdown helpers
# ---------------------------------------------------------------------------------------------------------------

FENCE_RE = re.compile(r"^\s*(```|~~~)")
INLINE_CODE_RE = re.compile(r"`[^`]*`")
SUPPRESS_RE = re.compile(r"<!--\s*plan-lint:\s*allow\s+([A-Z0-9_,\s-]+?)\s*-->")


class Doc:
    """One markdown file, with per-line flags for fenced code."""

    def __init__(self, path):
        self.path = path
        self.name = os.path.basename(path)
        self.key = file_key(self.name)
        with open(path, encoding="utf-8") as fh:
            self.lines = fh.read().split("\n")
        self.in_fence = []
        fenced = False
        for line in self.lines:
            if FENCE_RE.match(line):
                self.in_fence.append(True)
                fenced = not fenced
                continue
            self.in_fence.append(fenced)
        self.suppress = defaultdict(set)
        for i, line in enumerate(self.lines):
            for m in SUPPRESS_RE.finditer(line):
                checks = {c.strip() for c in m.group(1).split(",") if c.strip()}
                self.suppress[i + 1] |= checks
                self.suppress[i + 2] |= checks

        # Part key per line: a draft file has one key; the assembled plan is split by its "# PART …" headings,
        # so register rules (Part VII §52/§54, Appendix A) work on both.
        roman = {"0": "P0", "I": "P1", "II": "P2", "III": "P3", "IV": "P4", "V": "P5", "VI": "P6", "VII": "P7",
                 "VIII": "P8"}
        self.part_keys = []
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

    def part_at(self, lineno):
        return self.part_keys[lineno - 1] if 0 < lineno <= len(self.part_keys) else self.key

    def suppressed(self, lineno, check):
        return check in self.suppress.get(lineno, ())


def file_key(name):
    """`P3a_network_fluids.md` -> `P3a`; the assembled plan has no key match in the REMAP table."""
    base = os.path.splitext(name)[0]
    return base.split("_", 1)[0]


def split_row(line):
    """Cells of a markdown table row, or None when the line is not a row."""
    s = line.strip()
    if not s.startswith("|"):
        return None
    s = s[1:]
    if s.endswith("|"):
        s = s[:-1]
    cells, buf, depth = [], [], 0
    for ch in s:
        if ch == "`":
            depth ^= 1
        if ch == "|" and depth == 0:
            cells.append("".join(buf).strip())
            buf = []
        else:
            buf.append(ch)
    cells.append("".join(buf).strip())
    return cells


def is_separator(cells):
    return all(re.fullmatch(r":?-{2,}:?", c.replace(" ", "")) or c == "" for c in cells) and any(cells)


def tables(lines):
    """Yield (header_cells, [(lineno, cells), ...]) for every pipe table."""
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


def clean_cell(c):
    return c.replace("**", "").replace("`", "").strip()


# ---------------------------------------------------------------------------------------------------------------
# Registry
# ---------------------------------------------------------------------------------------------------------------

CODE_RE = re.compile(r"FPLINE-REF-(\d{3})")


class Registry:
    def __init__(self, path):
        self.path = path
        self.codes = {}        # code -> row dict
        self.tombstones = {}   # code -> replacement text
        self.remap = {}        # (file key, code) -> (new, reason)
        with open(path, encoding="utf-8") as fh:
            lines = fh.read().split("\n")
        marked = {}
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
            for _, cells in rows:
                cells = [clean_cell(c) for c in cells]
                if name == "refusals":
                    m = CODE_RE.search(cells[0]) if cells else None
                    if m:
                        self.codes[m.group(1)] = dict(zip(hdr, cells))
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
        if not self.codes:
            raise ValueError(f"no canonical refusal table found in {path} (marker <!-- registry:refusals -->)")


# ---------------------------------------------------------------------------------------------------------------
# Spine outline (S4) for planned-but-absent sections
# ---------------------------------------------------------------------------------------------------------------

def spine_sections(path):
    secs = set()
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
# Checks
# ---------------------------------------------------------------------------------------------------------------

class Linter:
    def __init__(self, docs, registry, spine, all_numbers=False, remap_applied=()):
        self.docs = docs
        self.remap_applied = set(remap_applied)
        self.reg = registry
        self.spine = spine
        self.all_numbers = all_numbers
        self.findings = []

    def add(self, doc, line, check, severity, msg, **extra):
        if doc is not None and line and doc.suppressed(line, check):
            return
        rec = {"check": check, "severity": severity, "file": doc.name if doc else None, "line": line, "msg": msg}
        rec.update(extra)
        self.findings.append(rec)

    def run(self):
        self.check_refusal_mentions()
        self.check_refusal_definitions()
        self.check_id_definitions()
        self.check_words()
        self.check_literals()
        self.check_keys()
        self.check_xrefs()
        self.check_numbers()
        return self.findings

    # -- refusal codes -----------------------------------------------------------------------------------------

    MENTION_RE = re.compile(r"(?<![A-Za-z0-9-])(FPLINE-)?REF-(\d{3})(?!\d)")

    def code_status(self, doc, code):
        """Return (check, severity, msg) for a code used in doc, or None when it is fine."""
        remap = None if doc.key in self.remap_applied else self.reg.remap.get((doc.key, code))
        if remap:
            return ("REF-REMAP", ERROR, f"FPLINE-REF-{code} must be renumbered in {doc.key}: -> {remap[0]} ({remap[1]})")
        if code in self.reg.codes:
            return None
        if code in self.reg.tombstones:
            return ("REF-TOMBSTONED", ERROR, f"FPLINE-REF-{code} is retired: {self.reg.tombstones[code]}")
        return ("REF-UNKNOWN", ERROR, f"FPLINE-REF-{code} is not in the canonical refusal table")

    def check_refusal_mentions(self):
        for doc in self.docs:
            for i, line in enumerate(doc.lines, 1):
                for m in self.MENTION_RE.finditer(line):
                    st = self.code_status(doc, m.group(2))
                    if st:
                        self.add(doc, i, st[0], st[1], st[2], code=m.group(2))
            for i, code, bare in self.prose_code_lists(doc):
                if not bare:
                    continue  # already seen as an FPLINE-REF-nnn mention
                st = self.code_status(doc, code)
                if st:
                    self.add(doc, i, st[0], st[1], st[2] + " (bare code in a prose refusal list)", code=code)

    # A prose refusal list: "Refusals (FPLINE-REF-740–759, ...): 740 uncontracted ...; 741 in-service ...",
    # "Codes: **FPLINE-REF-180** basis mismatch; **181** ...", "- **Refusals.** FPLINE-REF-503 ...; 504 ...".
    PROSE_LEAD_RE = re.compile(r"\b(?:Refusals?(?: codes)?|Codes)\b(?:\s*\([^)]*\))?\s*(?:\*\*)?\s*[:.]")
    PROSE_ITEM_RE = re.compile(r"(?:^\s*|[:;,]\s+|\*\*\s*)(?:\*\*)?(FPLINE-REF-)?(\d{3})(?:\*\*)?(?=\s+[A-Za-z(`\"]|\s*$)")

    def prose_code_lists(self, doc):
        """Yield (lineno, code, bare) for each code item in a prose refusal list."""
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
                            continue  # "FPLINE-REF-101 (§7.6)": a pointer into the P2 §7.6 registry, not a definition
                        cell = re.sub(r"\([^)]*\)", "", raw_cell).strip()
                        m = self.DEF_CODE_RE.match(cell)
                        if not m:
                            continue
                        desc = " ".join(cells[k + 1:k + 3]) if k + 1 < len(cells) else ""
                        if any(h in desc.lower() for h in self.CITATION_HINTS):
                            continue
                        if re.match(r"^\s*§\d+(?:\.\d+)*\s*:", desc):
                            # compact registry row in P2 §7.6 ("230 | §13: EvidenceCeilingExceeded"): names the
                            # owning section, so it is a pointer
                            continue
                        lo = int(m.group(1))
                        hi = int(m.group(2)) if m.group(2) else lo
                        if hi < lo or hi - lo > 30:
                            hi = lo
                        for c in range(lo, hi + 1):
                            # a range row ("110–146") in P2 §7.6 points to the owning Part; mark it so a single-code
                            # definition in the owner does not count as a duplicate of it
                            tag = "(range)" if (hi > lo or m.group(2)) else desc
                            defs[f"{c:03d}"].append((doc, lineno, tag))
            for lineno, code, _ in self.prose_code_lists(doc):
                defs[code].append((doc, lineno, "(prose list)"))
        return defs

    def check_refusal_definitions(self):
        for code, sites in self.refusal_definitions().items():
            pending = []
            for doc, lineno, _ in sites:
                st = self.code_status(doc, code)
                if st:
                    self.add(doc, lineno, st[0], st[1], st[2] + " (definition)", code=code)
                    if st[0] == "REF-REMAP":
                        pending.append((doc, lineno))
            # a site with a pending renumbering is already an error; count duplicates among the rest
            sites = [s for s in sites if (s[0], s[1]) not in pending]
            singles = [s for s in sites if s[2] != "(range)"]
            if singles:
                sites = singles  # range rows are pointers when a single-code definition exists
            if len(sites) > 1:
                where = [f"{d.name}:{ln}" for d, ln, _ in sites]
                for doc, lineno, _ in sites[1:]:
                    self.add(doc, lineno, "REF-DUP-DEF", ERROR,
                             f"FPLINE-REF-{code} is defined {len(sites)} times: {', '.join(where)}",
                             code=code, sites=where)

    # -- plan id definitions -----------------------------------------------------------------------------------

    ID_RE = re.compile(r"(?:GATE|KILL|KA|INV|OPEN)-[A-Z0-9]+(?:-[A-Z0-9]+)*")
    BOLD_SPAN_RE = re.compile(r"\*\*([^*]+)\*\*")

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
                        continue  # "Owned by §11.15", "belongs to §27": a pointer, not a definition
                    if m and not first.startswith(m.group(0) + "…"):
                        defs[m.group(0)].append((doc, lineno))
            for i, line in enumerate(doc.lines, 1):
                if i in table_lines or doc.in_fence[i - 1]:
                    continue
                for m in self.BOLD_SPAN_RE.finditer(line):
                    mm = self.ID_RE.match(m.group(1).replace("`", "").strip())
                    if mm and any(h in line[m.end():m.end() + 40].lower() for h in self.ID_CITATION_HINTS):
                        continue
                    if mm:
                        defs[mm.group(0)].append((doc, i))
        return defs

    # Part VII §52 (gates) and §54 (OPENs) are registers; Appendix A (P9) is a glossary. A register record or a
    # glossary entry restating an id is expected; two definitions in owning sections is the error.
    REGISTER_DOC_KEYS = ("P7", "P9")
    REGISTER_ID_RE = re.compile(r"^(GATE|KILL|INT|KA|OPEN)-")

    def check_id_definitions(self):
        for ident, sites in sorted(self.id_definitions().items()):
            if len(sites) < 2:
                continue
            if self.REGISTER_ID_RE.match(ident):
                reg = [x for x in sites if x[0].part_at(x[1]) in self.REGISTER_DOC_KEYS]
                own = [x for x in sites if x[0].part_at(x[1]) not in self.REGISTER_DOC_KEYS]
                # one owning-section statement plus one register record is the intended shape
                if len(own) <= 1 and len({d.part_at(ln) for d, ln in reg}) == len(reg):
                    continue
            where = [f"{d.name}:{ln}" for d, ln in sites]
            for doc, lineno in sites[1:]:
                self.add(doc, lineno, "ID-DUP-DEF", ERROR, f"{ident} is defined {len(sites)} times: {', '.join(where)}",
                         id=ident, sites=where)

    # -- banned words ------------------------------------------------------------------------------------------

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

    def check_words(self):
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

    # -- literal leftovers -------------------------------------------------------------------------------------

    FPIPE_RE = re.compile(r"(?<![A-Za-z0-9])(fpipe|FPIPE)(?![a-z0-9])")
    ADMIN_MINT_RE = re.compile(r"(?:\bfpline\s+)?\badmin\s+token\s+mint\b")

    def check_literals(self):
        for doc in self.docs:
            for i, line in enumerate(doc.lines, 1):
                for m in self.FPIPE_RE.finditer(line):
                    around = line[max(0, m.start() - 40):m.end() + 40]
                    in_path = bool(re.search(r"[~/][\w./-]*" + re.escape(m.group(1)), around))
                    clash_note = "crates.io" in line
                    sev = WARNING if (in_path or clash_note) else ERROR
                    self.add(doc, i, "FPIPE", sev, f"'{m.group(1)}' leftover; the project prefix is fpline/FPLINE (D-32)")
                for m in self.ADMIN_MINT_RE.finditer(line):
                    self.add(doc, i, "ADMIN-MINT", ERROR,
                             "non-canonical mint verb; the human authority-mint verb is `fpline auth mint`")

    # -- idempotency keys --------------------------------------------------------------------------------------

    WORLD_RE = re.compile(r"<world>|shp|shp\.[^:\s]+|sim\.[^:\s]+|sho\.[^:\s]+|live\.[^:\s]+")
    FAMILY_RE = re.compile(r"<family>|fa\.<slot_kind>|fa\.[a-z0-9][a-z0-9-]*|[a-z][a-z0-9]*")
    RETIRED_FAMILIES = {"post": "use fa.<slot_kind>"}
    TCOORD_RE = re.compile(
        r"<tcoord>|GD\d{4}-\d{2}-\d{2}(?:\.(?:TIM|EVE|ID1|ID2|ID3))?|NM\d{4}-\d{2}|PM\d{4}-\d{2}|"
        r"FY\d{4}|Q\d{4}Q[1-4]|W\d{8}-\d{8}|NT|GD<[^>]+>|PM<[^>]+>|NM<[^>]+>|FY<[^>]+>|W<[^>]+>"
    )
    GEN_RE = re.compile(r"g(?:\d+|<gen>)")

    @staticmethod
    def key_tokens(line):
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
    def split_fields(tok):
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

    def check_keys(self):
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

    def key_problems(self, tok):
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

    # -- section references ------------------------------------------------------------------------------------

    HEADING_RE = re.compile(r"^#{1,6}\s+(?:§\s*)?(\d+(?:\.\d+)*)[.\s]")
    SECREF_RE = re.compile(r"§§?\s?(\d+(?:\.\d+)*)([a-z(]?)")
    EXTERNAL_BEFORE_RE = re.compile(
        r"(?:\bMP|\bDR|\bMOR(?:\s+P\d+)?|\bB[1-7](?:'s)?|\bR[1-6](?:'s)?|PLAN_SPINE|\bS[1-5]|\bNGA|\bNGPA|\bICA|\bFPA|"
        r"\bIRC|\bASC|U\.S\.C\.|\bCFR|\bAct|\bRule|\bOrder|ASSEMBLY_NOTES|\bSection|\bP0\d|\bEV\b|\bIW|"
        r"refining|mining(?:'s)?|frankensim(?:'s)?|FA(?:'s)?|asupersync(?:'s)?)[\s,]*(?:\d+(?:\.\d+)*[,\s]*)?$"
    )
    MAX_PLAN_SECTION = 57
    # NGA §4 / §5 and similar statute sections written without the "NGA" prefix
    STATUTE_AFTER_RE = re.compile(
        r"\s?(?:filings?|investigations?|orders?|propensity|cases?|suspensions?|relief|initiations?|hazards?|"
        r"automata|change|window|responses?|rate case|complaint)\b", re.I)
    EXTERNAL_PREFIX_EXTRA_RE = re.compile(r"(?:GT&C|B31\.8S|CONTRACT|\bR\d\b|\bB\d\b)[\s,]*$")

    def is_external_ref(self, masked, m, prev_end, prev_external):
        ref, nxt = m.group(1), m.group(2)
        if nxt == "(":
            return True  # statute subsection, e.g. NGA §7(c)
        after = masked[m.end():m.end() + 1]
        if after[:1].isalpha():
            return True  # a state name such as §5Investigation, §4Pending
        if int(ref.split(".")[0]) > self.MAX_PLAN_SECTION:
            return True  # CFR or statute section, e.g. §342.3
        before = masked[max(0, m.start() - 24):m.start()]
        if self.EXTERNAL_BEFORE_RE.search(before) or self.EXTERNAL_PREFIX_EXTRA_RE.search(before):
            return True
        if prev_end is not None and prev_external and re.fullmatch(r"[\s,;/&–-]*(?:and\s*)?", masked[prev_end:m.start()]):
            return True  # continuation of an external list: "B3 §1, §5.3–§5.5", "NGA §4/§5"
        if "." not in ref and self.STATUTE_AFTER_RE.match(masked, m.end()):
            return True
        return False

    def check_xrefs(self):
        headings = set()
        for doc in self.docs:
            for i, line in enumerate(doc.lines):
                if doc.in_fence[i]:
                    continue
                m = self.HEADING_RE.match(line)
                if m:
                    parts = m.group(1).split(".")
                    for k in range(1, len(parts) + 1):  # "## 0.1" also establishes §0
                        headings.add(".".join(parts[:k]))
        tops_in_set = {h.split(".")[0] for h in headings}
        for doc in self.docs:
            for i, line in enumerate(doc.lines, 1):
                if doc.in_fence[i - 1]:
                    continue
                masked = INLINE_CODE_RE.sub(lambda mm: " " * len(mm.group(0)), line)
                prev_end, prev_external = None, False
                for m in self.SECREF_RE.finditer(masked):
                    ref, nxt = m.group(1), m.group(2)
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

    # -- unlabelled numbers ------------------------------------------------------------------------------------

    LABEL_RE = re.compile(r"\[(?:FACT|DESIGN|HYP|TARGET|OPEN|computed)\b")
    STRIP_RES = [
        re.compile(r"`[^`]*`"),
        re.compile(r"https?://\S+"),
        re.compile(r"\b[A-Z][A-Z0-9]*(?:-[A-Z0-9]+)*-\d+[A-Za-z]?\b"),       # INV-SUB-01, FPLINE-REF-101, D-08
        re.compile(r"\b[A-Z]{1,4}\d+[A-Za-z]?\b"),                            # E069, M3, B5, P03, C000516, N0
        re.compile(r"§+\s?[\d.]+[a-z]?"),
        re.compile(r"\b\d{1,3}\s+(?:CFR|U\.S\.C\.)\s+(?:Part\s+)?[\d.]+(?:\([^)]*\))*"),
        re.compile(r"\b1?\d{2,3}\.\d{1,4}[a-z]?(?:\([0-9a-zivx]+\))+"),       # 192.933(b), 284.13(d)(1)
        re.compile(r"\b(?:191|192|193|195|154|157|260|284|342|343|358|388|1c)\.\d{1,4}[a-z]?\b"),
        re.compile(r"\b(?:Form|Forms|Page|Pages|p\.|pp\.|Part|Parts|Subpart|Order|Opinion|No\.|Report|Exhibit|"
                   r"Attachment|Schedule|line|lines|row|rows|Version|version|Rev|rev|v|Table)\s?[\d/–.-]+[A-Z]?\b"),
        re.compile(r"\b(?:19|20)\d{2}(?:-\d{2}(?:-\d{2})?)?(?:s|Q[1-4])?\b"),  # years, dates
        re.compile(r"\b\d+\.\d+\.\d+\b"),                                     # versions
        re.compile(r"\b[0-9a-f]{7,}\b"),                                       # hashes
        re.compile(r"^\s*(?:[-*+]|\d+\.)\s+"),                                 # list markers
        re.compile(r"\b(?:fpline1|fmine1)\S*"),
    ]
    NUMBER_RE = re.compile(r"(?<![A-Za-z_])[-−±]?\d[\d,]*(?:\.\d+)?(?:[eE×]10?[⁻\-]?\d+)?")
    SENT_SPLIT_RE = re.compile(r"(?<=[.;!?])\s+(?=[A-Z(*\[])")

    def check_numbers(self):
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


# ---------------------------------------------------------------------------------------------------------------
# Main
# ---------------------------------------------------------------------------------------------------------------

def main(argv=None):
    ap = argparse.ArgumentParser(description="Lint the franken_pipelines plan against its registries (NDJSON out).")
    ap.add_argument("files", nargs="+", help="assembled plan, or draft Parts")
    ap.add_argument("--registry", default=DEFAULT_REGISTRY, help="REGISTRIES.md (default: %(default)s)")
    ap.add_argument("--spine", default=DEFAULT_SPINE, help="PLAN_SPINE.md for planned sections (default: %(default)s)")
    ap.add_argument("--no-spine", action="store_true", help="treat every unresolved § reference as broken")
    ap.add_argument("--remap-applied", default="all",
                    help="comma-separated file keys (P3a,P5) whose REMAP is applied, or 'all' (default since harmonization pass 1)")
    ap.add_argument("--check-remaps", action="store_true", help="re-enable REF-REMAP checks for every file")
    ap.add_argument("--all-numbers", action="store_true", help="one NUM-UNLABELLED finding per sentence")
    ap.add_argument("--quiet", action="store_true", help="print only the summary line")
    args = ap.parse_args(argv)

    try:
        registry = Registry(args.registry)
        docs = [Doc(p) for p in args.files]
    except (OSError, ValueError) as exc:
        print(json.dumps({"check": "INPUT", "severity": ERROR, "msg": str(exc)}))
        return 2
    spine = set() if args.no_spine else spine_sections(args.spine)

    applied = [k.strip() for k in args.remap_applied.split(",") if k.strip()]
    if args.check_remaps:
        applied = []
    elif "all" in applied:
        applied = sorted({d.key for d in docs})
    findings = Linter(docs, registry, spine, all_numbers=args.all_numbers, remap_applied=applied).run()
    if not args.quiet:
        for f in findings:
            print(json.dumps(f, ensure_ascii=False))

    by_check = Counter()
    by_sev = Counter()
    by_file = defaultdict(Counter)
    for f in findings:
        n = f.get("count", 1) if f["check"] == "NUM-UNLABELLED" and not args.all_numbers else 1
        by_check[f["check"]] += n
        by_sev[f["severity"]] += 1
        by_file[f["file"] or "-"][f["check"]] += n
    summary = {
        "files": [d.name for d in docs],
        "registry": os.path.relpath(registry.path),
        "canonical_codes": len(registry.codes),
        "findings_by_severity": dict(by_sev),
        "findings_by_check": dict(sorted(by_check.items())),
        "findings_by_file": {k: dict(sorted(v.items())) for k, v in sorted(by_file.items())},
    }
    print(json.dumps({"summary": summary}, ensure_ascii=False))
    return 1 if by_sev.get(ERROR) else 0


if __name__ == "__main__":
    sys.exit(main())
