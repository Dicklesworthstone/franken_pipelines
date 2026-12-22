import ast
import collections
import json
import os
import re
import sys
import tempfile
from pathlib import Path

import testlog_v1 as tl

REPO_ROOT = os.environ["FPLINE_E2E_REPO_ROOT"]
XTASK_BIN = os.environ["FPLINE_E2E_XTASK_BIN"]
LOG_PATH = os.environ["FPLINE_E2E_LOG_PATH"]
SCRIPT_PATH = os.environ["FPLINE_E2E_SCRIPT_PATH"]
FIX_ROOT = os.path.join(REPO_ROOT, "data", "fixtures", "bd-003")


def fpath(rel: str) -> str:
    return os.path.join(REPO_ROOT, rel)


def parse_flat_array_toml(path: str, table_name: str) -> list[dict]:
    """Minimal stdlib-only parser for flat `[[<table>]]` TOML files (Python 3.9+ safe)."""
    items: list[dict] = []
    curr: dict | None = None
    header = f"[[{table_name}]]"
    with open(path, "r", encoding="utf-8") as f:
        for raw in f:
            line = raw.strip()
            if not line or line.startswith("#"):
                continue
            if line == header:
                curr = {}
                items.append(curr)
                continue
            if curr is None or "=" not in line:
                continue
            key, val_s = line.split("=", 1)
            key = key.strip()
            val_s = val_s.strip()
            if val_s == "true":
                val = True
            elif val_s == "false":
                val = False
            elif val_s.startswith("[") or val_s.startswith('"'):
                val = ast.literal_eval(val_s)
            else:
                val = int(val_s)
            curr[key] = val
    return items


# ============================================================================
# Independent pure-Python non-test Rust LOC counter (REVIEW-falsepass-4 §3.1)
# Token-stream lexer + item-aware cfg(test) stripper + Cargo/rustc walker.
# ============================================================================

def _py_parse_cargo_toml(path: str) -> dict:
    try:
        import tomllib  # Python 3.11+
        with open(path, "rb") as f:
            return tomllib.load(f)
    except Exception:
        pass
    # Minimal stdlib fallback for Python 3.9/3.10 covering [package], [lib], [[bin]].
    data: dict = {}
    cur_section: dict | None = None
    with open(path, "r", encoding="utf-8") as f:
        for raw in f:
            line = raw.split("#", 1)[0].strip()
            if not line:
                continue
            if line.startswith("[[") and line.endswith("]]"):
                sec = line[2:-2].strip()
                arr = data.setdefault(sec, [])
                cur_section = {}
                arr.append(cur_section)
            elif line.startswith("[") and line.endswith("]"):
                sec = line[1:-1].strip()
                cur_section = data.setdefault(sec, {})
            elif "=" in line and cur_section is not None:
                k, v = line.split("=", 1)
                k = k.strip()
                v = v.strip()
                if v == "true":
                    cur_section[k] = True
                elif v == "false":
                    cur_section[k] = False
                elif v.startswith('"') or v.startswith("'"):
                    try:
                        cur_section[k] = ast.literal_eval(v)
                    except Exception:
                        cur_section[k] = v.strip("\"'")
                else:
                    cur_section[k] = v
    return data


def _py_strip_rust_comments(text: str) -> str:
    out: list[str] = []
    i, n = 0, len(text)
    while i < n:
        if text[i:i + 2] == "//":
            nl = text.find("\n", i + 2)
            if nl == -1:
                break
            out.append("\n")
            i = nl + 1
        elif text[i:i + 2] == "/*":
            depth = 1
            i += 2
            while i < n and depth > 0:
                if text[i:i + 2] == "/*":
                    depth += 1
                    i += 2
                elif text[i:i + 2] == "*/":
                    depth -= 1
                    i += 2
                else:
                    i += 1
            out.append(" ")
        else:
            out.append(text[i])
            i += 1
    return "".join(out)


def _py_is_test_attr(attr_body: str) -> bool:
    clean = _py_strip_rust_comments(attr_body)
    compact = "".join(clean.split())
    if compact in ("test", "bench") or compact.endswith("::test") or compact.endswith("::bench"):
        return True
    if compact == "cfg(test)":
        return True
    if compact.startswith("cfg(all(") and compact.endswith("))"):
        inner = compact[len("cfg(all("):-2]
        # Split top-level comma-separated predicates inside cfg(all(...)).
        parts: list[str] = []
        depth = 0
        start = 0
        for idx, ch in enumerate(inner):
            if ch == "(":
                depth += 1
            elif ch == ")":
                depth = max(0, depth - 1)
            elif ch == "," and depth == 0:
                parts.append(inner[start:idx])
                start = idx + 1
        parts.append(inner[start:])
        if "test" in parts:
            return True
    return False


def _py_extract_path_attr(attr_body: str) -> str | None:
    clean = _py_strip_rust_comments(attr_body).strip()
    m = re.match(r'^path\s*=\s*"((?:[^"\\]|\\.)*)"$', clean)
    if m:
        return m.group(1)
    m2 = re.match(r'^path\s*=\s*r(#*)"(.*)"\1$', clean)
    if m2:
        return m2.group(2)
    return None


def _py_match_raw_str(src: str, pos: int) -> int | None:
    n = len(src)
    j = pos
    if j < n and src[j] in ("b", "c") and j + 1 < n and src[j + 1] == "r":
        j += 2
    elif j < n and src[j] == "r":
        j += 1
    else:
        return None
    hashes = 0
    while j < n and src[j] == "#":
        hashes += 1
        j += 1
    if j >= n or src[j] != '"':
        return None
    j += 1
    closing = '"' + ("#" * hashes)
    end = src.find(closing, j)
    if end == -1:
        return n
    return end + len(closing)


def _py_match_quoted_str(src: str, pos: int) -> int | None:
    n = len(src)
    j = pos
    if j < n and src[j] in ("b", "c") and j + 1 < n and src[j + 1] == '"':
        j += 2
    elif j < n and src[j] == '"':
        j += 1
    else:
        return None
    while j < n:
        if src[j] == "\\":
            j += 2
        elif src[j] == '"':
            return j + 1
        else:
            j += 1
    return n


def _py_match_char_lit(src: str, pos: int) -> int | None:
    n = len(src)
    j = pos
    if j < n and src[j] == "b" and j + 1 < n and src[j + 1] == "'":
        j += 2
    elif j < n and src[j] == "'":
        j += 1
    else:
        return None
    if j >= n or src[j] in ("\n", "\r", "'"):
        return None
    if src[j] == "\\":
        j += 1
        if j >= n:
            return None
        if src[j] == "u" and j + 1 < n and src[j + 1] == "{":
            close = src.find("}", j + 2)
            if close == -1 or close + 1 >= n or src[close + 1] != "'":
                return None
            return close + 2
        if src[j] == "x":
            if j + 3 < n and src[j + 3] == "'":
                return j + 4
            return None
        if j + 1 < n and src[j + 1] == "'":
            return j + 2
        return None
    if j + 1 < n and src[j + 1] == "'":
        return j + 2
    return None


def _py_scan_balanced_brackets(src: str, open_idx: int) -> int:
    """Given src[open_idx] == '[', return index just past matching ']'."""
    n = len(src)
    i = open_idx + 1
    depth = 1
    while i < n and depth > 0:
        ch = src[i]
        if ch == "/" and i + 1 < n and src[i + 1] == "/":
            nl = src.find("\n", i + 2)
            i = n if nl == -1 else nl + 1
            continue
        if ch == "/" and i + 1 < n and src[i + 1] == "*":
            cd = 1
            i += 2
            while i < n and cd > 0:
                if src[i:i + 2] == "/*":
                    cd += 1
                    i += 2
                elif src[i:i + 2] == "*/":
                    cd -= 1
                    i += 2
                else:
                    i += 1
            continue
        rs = _py_match_raw_str(src, i)
        if rs is not None:
            i = rs
            continue
        qs = _py_match_quoted_str(src, i)
        if qs is not None:
            i = qs
            continue
        cl = _py_match_char_lit(src, i)
        if cl is not None:
            i = cl
            continue
        if ch == "[":
            depth += 1
        elif ch == "]":
            depth -= 1
        i += 1
    return i


def _py_non_blank_lines(text: str, start_line: int) -> set[int]:
    lines: set[int] = set()
    for off, seg in enumerate(text.split("\n")):
        if seg.strip():
            lines.add(start_line + off)
    return lines


def _py_tokenize_rust(src: str) -> list[tuple[str, str, set[int], int]]:
    """Return list of (kind, text, non_blank_lines, start_offset)."""
    tokens: list[tuple[str, str, set[int], int]] = []
    n = len(src)
    i = 0
    line = 1
    while i < n:
        ch = src[i]
        if ch == "\n":
            line += 1
            i += 1
            continue
        if ch in (" ", "\t", "\r"):
            i += 1
            continue
        # Line comment
        if ch == "/" and i + 1 < n and src[i + 1] == "/":
            nl = src.find("\n", i + 2)
            if nl == -1:
                break
            i = nl
            continue
        # Nested block comment
        if ch == "/" and i + 1 < n and src[i + 1] == "*":
            depth = 1
            i += 2
            while i < n and depth > 0:
                if src[i] == "\n":
                    line += 1
                    i += 1
                elif src[i:i + 2] == "/*":
                    depth += 1
                    i += 2
                elif src[i:i + 2] == "*/":
                    depth -= 1
                    i += 2
                else:
                    i += 1
            continue
        # Raw string
        rs = _py_match_raw_str(src, i)
        if rs is not None:
            raw = src[i:rs]
            tokens.append(("RAW_STR", raw, _py_non_blank_lines(raw, line), i))
            line += raw.count("\n")
            i = rs
            continue
        # Quoted string
        qs = _py_match_quoted_str(src, i)
        if qs is not None:
            raw = src[i:qs]
            tokens.append(("STR", raw, _py_non_blank_lines(raw, line), i))
            line += raw.count("\n")
            i = qs
            continue
        # Char / byte-char literal
        cl = _py_match_char_lit(src, i)
        if cl is not None:
            raw = src[i:cl]
            tokens.append(("CHAR", raw, {line}, i))
            i = cl
            continue
        # Inner / outer attributes #![...] or #[...]
        if ch == "#":
            j = i + 1
            is_inner = False
            if j < n and src[j] == "!":
                is_inner = True
                j += 1
            while j < n and src[j] in (" ", "\t", "\r", "\n"):
                j += 1
            if j < n and src[j] == "[":
                end = _py_scan_balanced_brackets(src, j)
                raw = src[i:end]
                body = src[j + 1:end - 1] if end > j + 1 and src[end - 1] == "]" else src[j + 1:end]
                kind = "INNER_ATTR" if is_inner else "OUTER_ATTR"
                tokens.append((kind, body, _py_non_blank_lines(raw, line), i))
                line += raw.count("\n")
                i = end
                continue
        # Raw identifier r#ident
        if ch == "r" and i + 2 < n and src[i + 1] == "#" and (src[i + 2].isalpha() or src[i + 2] == "_"):
            j = i + 3
            while j < n and (src[j].isalnum() or src[j] == "_"):
                j += 1
            ident = src[i + 2:j]
            tokens.append(("IDENT", ident, {line}, i))
            i = j
            continue
        # Regular identifier
        if ch.isalpha() or ch == "_":
            j = i + 1
            while j < n and (src[j].isalnum() or src[j] == "_"):
                j += 1
            tokens.append(("IDENT", src[i:j], {line}, i))
            i = j
            continue
        # Two-char operators relevant to angle/generic disambiguation
        two = src[i:i + 2]
        if two in ("->", "=>", "<=", ">=", "<<", "::"):
            tokens.append(("OP", two, {line}, i))
            i += 2
            continue
        tokens.append(("PUNCT", ch, {line}, i))
        i += 1
    return tokens


def _py_parse_include_tokens(tokens: list[tuple[str, str, set[int], int]], idx: int) -> tuple[tuple[str, bool], int] | None:
    """If tokens[idx] is IDENT 'include' followed by '!' and '(...)', extract (path, from_manifest_dir)."""
    n = len(tokens)
    if idx + 3 >= n:
        return None
    if tokens[idx][0] != "IDENT" or tokens[idx][1] != "include":
        return None
    if tokens[idx + 1][1] != "!" or tokens[idx + 2][1] != "(":
        return None
    depth = 1
    j = idx + 3
    while j < n and depth > 0:
        t = tokens[j][1]
        if t == "(":
            depth += 1
        elif t == ")":
            depth -= 1
        j += 1
    if depth != 0:
        return None
    inner = tokens[idx + 3:j - 1]
    if len(inner) == 1 and inner[0][0] in ("STR", "RAW_STR"):
        s = _py_unquote_rust_str(inner[0][1])
        if s is not None:
            return ((s, False), j)
    # Match concat!(env!("CARGO_MANIFEST_DIR"), "/path.rs")
    if (
        len(inner) >= 7
        and inner[0][0] == "IDENT" and inner[0][1] == "concat"
        and inner[1][1] == "!" and inner[2][1] == "("
        and inner[-1][1] == ")"
    ):
        args = inner[3:-1]
        if (
            len(args) >= 6
            and args[0][0] == "IDENT" and args[0][1] == "env"
            and args[1][1] == "!" and args[2][1] == "("
            and args[3][0] in ("STR", "RAW_STR")
            and _py_unquote_rust_str(args[3][1]) == "CARGO_MANIFEST_DIR"
            and args[4][1] == ")"
        ):
            parts: list[str] = []
            for tok in args[5:]:
                if tok[1] == ",":
                    continue
                if tok[0] in ("STR", "RAW_STR"):
                    u = _py_unquote_rust_str(tok[1])
                    if u is None:
                        return None
                    parts.append(u)
                else:
                    return None
            if parts:
                return (("".join(parts), True), j)
    return None


def _py_unquote_rust_str(raw: str) -> str | None:
    if raw.startswith('"') and raw.endswith('"'):
        try:
            return ast.literal_eval(raw)
        except Exception:
            return raw[1:-1]
    m = re.match(r'^r(#*)"(.*)"\1$', raw, re.DOTALL)
    if m:
        return m.group(2)
    return None


def _py_analyze_rust_source(src: str) -> dict:
    tokens = _py_tokenize_rust(src)
    n = len(tokens)
    counted_lines: set[int] = set()
    test_mods: list[tuple[str, str | None, list[tuple[str, str | None]]]] = []
    non_test_mods: list[tuple[str, str | None, list[tuple[str, str | None]]]] = []
    test_includes: list[tuple[str, bool]] = []
    non_test_includes: list[tuple[str, bool]] = []
    whole_file_cfg_test = False

    brace_depth = 0
    # Stack of inline mods: [(brace_depth_inside, mod_name, opt_path)]
    inline_mods: list[tuple[int, str, str | None]] = []
    # Stack of block headers: [(brace_depth_inside, header_lines_added, is_fresh_mod)]
    block_snapshots: list[list] = []

    pending_path: str | None = None
    saw_mod = False
    mod_name = ""
    mod_header_lines: set[int] = set()

    def pop_closed(depth: int) -> None:
        while inline_mods and inline_mods[-1][0] > depth:
            inline_mods.pop()
        while block_snapshots and block_snapshots[-1][0] > depth:
            block_snapshots.pop()

    def mark_not_fresh(depth: int) -> None:
        if block_snapshots and block_snapshots[-1][0] == depth:
            block_snapshots[-1][2] = False

    def cur_stack() -> list[tuple[str, str | None]]:
        return [(nm, p) for _, nm, p in inline_mods]

    def skip_braced_body(start_idx: int, target_depth: int, start_depth: int) -> tuple[int, int]:
        """Skip tokens inside a test braced block until brace depth returns to target_depth."""
        j = start_idx
        bd = start_depth
        s_mod = False
        s_name = ""
        s_path: str | None = None
        while j < n and bd > target_depth:
            k, t, _lines, _off = tokens[j]
            if k == "OUTER_ATTR":
                ep = _py_extract_path_attr(t)
                if ep is not None:
                    s_path = ep
                j += 1
                continue
            if k == "IDENT" and t == "include":
                inc = _py_parse_include_tokens(tokens, j)
                if inc is not None:
                    test_includes.append(inc[0])
                    j = inc[1]
                    continue
            if t == "{":
                bd += 1
                if s_mod and s_name:
                    inline_mods.append((bd, s_name, s_path))
                s_mod = False
                s_name = ""
                s_path = None
                j += 1
                continue
            if t == "}":
                bd = max(0, bd - 1)
                pop_closed(bd)
                s_mod = False
                s_name = ""
                s_path = None
                j += 1
                continue
            if t == ";":
                if s_mod and s_name:
                    test_mods.append((s_name, s_path, cur_stack()))
                s_mod = False
                s_name = ""
                s_path = None
                j += 1
                continue
            if k == "IDENT":
                if t == "mod":
                    s_mod = True
                    s_name = ""
                elif s_mod and not s_name:
                    s_name = t
                elif s_mod:
                    s_mod = False
                    s_name = ""
            j += 1
        return j, bd

    i = 0
    while i < n:
        kind, text, tlines, off = tokens[i]

        if kind == "INNER_ATTR":
            if _py_is_test_attr(text):
                if brace_depth == 0:
                    whole_file_cfg_test = True
                    counted_lines.clear()
                    # Still scan remaining tokens for `mod x;` / `include!` so they get excluded.
                    j = i + 1
                    s_mod = False
                    s_name = ""
                    s_path: str | None = None
                    bd = 0
                    while j < n:
                        tk, tt, _, _ = tokens[j]
                        if tk == "OUTER_ATTR":
                            ep = _py_extract_path_attr(tt)
                            if ep is not None:
                                s_path = ep
                        elif tk == "IDENT" and tt == "include":
                            inc = _py_parse_include_tokens(tokens, j)
                            if inc is not None:
                                test_includes.append(inc[0])
                                j = inc[1]
                                continue
                        elif tt == "{":
                            bd += 1
                            if s_mod and s_name:
                                inline_mods.append((bd, s_name, s_path))
                            s_mod = False
                            s_name = ""
                            s_path = None
                        elif tt == "}":
                            bd = max(0, bd - 1)
                            pop_closed(bd)
                            s_mod = False
                            s_name = ""
                            s_path = None
                        elif tt == ";":
                            if s_mod and s_name:
                                test_mods.append((s_name, s_path, cur_stack()))
                            s_mod = False
                            s_name = ""
                            s_path = None
                        elif tk == "IDENT":
                            if tt == "mod":
                                s_mod = True
                                s_name = ""
                            elif s_mod and not s_name:
                                s_name = tt
                            elif s_mod:
                                s_mod = False
                                s_name = ""
                        j += 1
                    break
                else:
                    # Nested `#![cfg(test)]`: roll back fresh `mod name {` header lines, skip to matching `}`.
                    if block_snapshots and block_snapshots[-1][0] == brace_depth and block_snapshots[-1][2]:
                        counted_lines.difference_update(block_snapshots[-1][1])
                    i, brace_depth = skip_braced_body(i + 1, brace_depth - 1, brace_depth)
                    saw_mod = False
                    mod_name = ""
                    pending_path = None
                    mod_header_lines.clear()
                    continue
            counted_lines.update(tlines)
            i += 1
            continue

        if kind == "OUTER_ATTR":
            ep = _py_extract_path_attr(text)
            if ep is not None:
                pending_path = ep
            if _py_is_test_attr(text):
                # Skip attached test item.
                j = i + 1
                s_path = pending_path
                pending_path = None
                saw_mod = False
                mod_name = ""
                mod_header_lines.clear()

                rb = rp = rk = ra = 0
                decl_kind = "unknown"  # "semi", "brace_or_semi", "non_decl"
                saw_const = False
                s_mod = False
                s_name = ""

                while j < n:
                    tk, tt, _, toff = tokens[j]
                    if tk == "OUTER_ATTR":
                        ep2 = _py_extract_path_attr(tt)
                        if ep2 is not None:
                            s_path = ep2
                        j += 1
                        continue
                    if tk == "INNER_ATTR":
                        j += 1
                        continue
                    if tk == "OP":
                        if tt == "=>":
                            ra = 0
                        j += 1
                        continue
                    if tk == "IDENT" and tt == "include":
                        inc = _py_parse_include_tokens(tokens, j)
                        if inc is not None:
                            test_includes.append(inc[0])
                            j = inc[1]
                            continue
                    if tt == "(":
                        rp += 1
                        j += 1
                        continue
                    if tt == ")":
                        if rp > 0:
                            rp -= 1
                            if rp == 0:
                                ra = 0
                            j += 1
                            continue
                        if rb == 0 and rk == 0:
                            break  # leave enclosing `)` unconsumed
                        j += 1
                        continue
                    if tt == "[":
                        rk += 1
                        j += 1
                        continue
                    if tt == "]":
                        if rk > 0:
                            rk -= 1
                            j += 1
                            continue
                        if rb == 0 and rp == 0:
                            break  # leave enclosing `]` unconsumed
                        j += 1
                        continue
                    if tt == "<" and rb == 0 and rp == 0 and rk == 0:
                        prev_ok = toff > 0 and (src[toff - 1].isalnum() or src[toff - 1] in ("_", ":"))
                        if prev_ok:
                            ra += 1
                        j += 1
                        continue
                    if tt == ">" and rb == 0 and rp == 0 and rk == 0 and ra > 0:
                        ra -= 1
                        j += 1
                        continue
                    if tt == "," and rb == 0 and rp == 0 and rk == 0 and ra == 0 and decl_kind in ("non_decl", "unknown"):
                        j += 1
                        break
                    if tt == ";" and rb == 0 and rp == 0 and rk == 0:
                        if s_mod and s_name:
                            test_mods.append((s_name, s_path, cur_stack()))
                        j += 1
                        break
                    if tt == "{":
                        brace_depth += 1
                        if rb == 0 and rp == 0 and rk == 0:
                            if decl_kind == "semi":
                                rb = 1
                                j += 1
                                continue
                            if s_mod and s_name:
                                inline_mods.append((brace_depth, s_name, s_path))
                            j, brace_depth = skip_braced_body(j + 1, brace_depth - 1, brace_depth)
                            # Consume optional trailing `;` or `,` after braced item.
                            if j < n and tokens[j][1] in (";", ","):
                                j += 1
                            break
                        rb += 1
                        j += 1
                        continue
                    if tt == "}":
                        if rb > 0:
                            brace_depth = max(0, brace_depth - 1)
                            pop_closed(brace_depth)
                            rb -= 1
                            j += 1
                            continue
                        if rp == 0 and rk == 0:
                            break  # leave enclosing `}` unconsumed
                        brace_depth = max(0, brace_depth - 1)
                        pop_closed(brace_depth)
                        j += 1
                        continue
                    if tk == "IDENT" and rb == 0 and rp == 0 and rk == 0:
                        if decl_kind == "unknown":
                            if tt in ("pub", "unsafe", "async", "default", "extern"):
                                pass
                            elif tt == "const":
                                saw_const = True
                            elif tt in ("fn", "struct", "enum", "union", "trait", "impl", "mod", "macro_rules"):
                                decl_kind = "brace_or_semi"
                                if tt == "mod":
                                    s_mod = True
                                    s_name = ""
                            elif tt in ("use", "type", "static"):
                                decl_kind = "semi"
                            elif saw_const:
                                decl_kind = "semi"
                            else:
                                decl_kind = "non_decl"
                        elif s_mod and not s_name:
                            s_name = tt
                    j += 1
                i = j
                continue
            mark_not_fresh(brace_depth)
            counted_lines.update(tlines)
            i += 1
            continue

        # Non-test token processing
        mark_not_fresh(brace_depth)
        if kind == "IDENT" and text == "include":
            inc = _py_parse_include_tokens(tokens, i)
            if inc is not None:
                non_test_includes.append(inc[0])
                for k_idx in range(i, inc[1]):
                    counted_lines.update(tokens[k_idx][2])
                i = inc[1]
                continue

        if text == "{":
            brace_depth += 1
            fresh_mod = saw_mod and bool(mod_name)
            added_hdr = mod_header_lines | (tlines - counted_lines)
            counted_lines.update(tlines)
            block_snapshots.append([brace_depth, added_hdr if fresh_mod else set(), fresh_mod])
            if fresh_mod:
                inline_mods.append((brace_depth, mod_name, pending_path))
            saw_mod = False
            mod_name = ""
            pending_path = None
            mod_header_lines.clear()
            i += 1
            continue

        if text == "}":
            brace_depth = max(0, brace_depth - 1)
            pop_closed(brace_depth)
            saw_mod = False
            mod_name = ""
            pending_path = None
            mod_header_lines.clear()
            counted_lines.update(tlines)
            i += 1
            continue

        if text == ";":
            if saw_mod and mod_name:
                non_test_mods.append((mod_name, pending_path, cur_stack()))
            saw_mod = False
            mod_name = ""
            pending_path = None
            mod_header_lines.clear()
            counted_lines.update(tlines)
            i += 1
            continue

        if kind == "IDENT":
            if text == "mod":
                saw_mod = True
                mod_name = ""
                mod_header_lines = set(tlines) - counted_lines
            elif saw_mod and not mod_name:
                mod_name = text
                mod_header_lines.update(tlines - counted_lines)
            elif saw_mod:
                saw_mod = False
                mod_name = ""
                pending_path = None
                mod_header_lines.clear()
            elif text not in ("pub", "crate", "super", "self", "in"):
                pending_path = None
        counted_lines.update(tlines)
        i += 1

    return {
        "loc": 0 if whole_file_cfg_test else len(counted_lines),
        "whole_file_cfg_test": whole_file_cfg_test,
        "test_mods": test_mods,
        "non_test_mods": non_test_mods,
        "test_includes": test_includes,
        "non_test_includes": non_test_includes,
    }


def _py_discover_target_roots(crate_dir: str) -> list[str]:
    roots: set[str] = set()
    cargo_toml = os.path.join(crate_dir, "Cargo.toml")
    custom_lib = False
    autobins = True
    build_disabled = False
    custom_build = False
    pkg_name = ""
    if os.path.isfile(cargo_toml):
        doc = _py_parse_cargo_toml(cargo_toml)
        pkg = doc.get("package", {}) if isinstance(doc.get("package"), dict) else {}
        pkg_name = str(pkg.get("name", ""))
        if isinstance(pkg.get("autobins"), bool):
            autobins = pkg["autobins"]
        bval = pkg.get("build")
        if bval is False:
            build_disabled = True
        elif isinstance(bval, str):
            custom_build = True
            roots.add(os.path.normpath(os.path.join(crate_dir, bval)))
        lib_tbl = doc.get("lib")
        if isinstance(lib_tbl, dict) and isinstance(lib_tbl.get("path"), str):
            custom_lib = True
            roots.add(os.path.normpath(os.path.join(crate_dir, lib_tbl["path"])))
        bins = doc.get("bin")
        if isinstance(bins, list):
            for b in bins:
                if not isinstance(b, dict):
                    continue
                if isinstance(b.get("path"), str):
                    roots.add(os.path.normpath(os.path.join(crate_dir, b["path"])))
                elif isinstance(b.get("name"), str):
                    bn = b["name"]
                    for cand in (
                        os.path.join(crate_dir, "src", "bin", f"{bn}.rs"),
                        os.path.join(crate_dir, "src", "bin", bn, "main.rs"),
                    ):
                        if os.path.isfile(cand):
                            roots.add(os.path.normpath(cand))
                            break
                    else:
                        c3 = os.path.join(crate_dir, "src", "main.rs")
                        if bn == pkg_name and os.path.isfile(c3):
                            roots.add(os.path.normpath(c3))
    if not custom_lib:
        dl = os.path.normpath(os.path.join(crate_dir, "src", "lib.rs"))
        if os.path.isfile(dl):
            roots.add(dl)
    if autobins:
        dm = os.path.normpath(os.path.join(crate_dir, "src", "main.rs"))
        if os.path.isfile(dm):
            roots.add(dm)
        bd = os.path.join(crate_dir, "src", "bin")
        if os.path.isdir(bd):
            for ent in sorted(os.listdir(bd)):
                ep = os.path.join(bd, ent)
                if os.path.isfile(ep) and ent.endswith(".rs"):
                    roots.add(os.path.normpath(ep))
                elif os.path.isdir(ep) and os.path.isfile(os.path.join(ep, "main.rs")):
                    roots.add(os.path.normpath(os.path.join(ep, "main.rs")))
    if not build_disabled and not custom_build:
        db = os.path.normpath(os.path.join(crate_dir, "build.rs"))
        if os.path.isfile(db):
            roots.add(db)
    return sorted(roots)


def _py_resolve_mod(owner_file: str, is_root: bool, mod_decl: tuple[str, str | None, list[tuple[str, str | None]]]) -> tuple[list[str], list[str]]:
    name, explicit_path, stack = mod_decl
    parent = os.path.dirname(owner_file) or "."
    fname = os.path.basename(owner_file)
    is_root_or_mod = is_root or fname in ("lib.rs", "main.rs", "mod.rs")
    cur_dir = parent if is_root_or_mod else os.path.join(parent, os.path.splitext(fname)[0])
    for idx, (in_name, opt_p) in enumerate(stack):
        if opt_p is not None:
            base = parent if idx == 0 else cur_dir
            cur_dir = os.path.normpath(os.path.join(base, opt_p))
        else:
            cur_dir = os.path.normpath(os.path.join(cur_dir, in_name))
    if explicit_path is not None:
        pbase = parent if not stack else cur_dir
        c1 = os.path.normpath(os.path.join(pbase, explicit_path))
        c2 = os.path.normpath(os.path.join(cur_dir, explicit_path))
        return ([c1] if c1 == c2 else [c1, c2], [])
    f1 = os.path.normpath(os.path.join(cur_dir, f"{name}.rs"))
    f2 = os.path.normpath(os.path.join(cur_dir, name, "mod.rs"))
    sub = os.path.normpath(os.path.join(cur_dir, name))
    return ([f1, f2], [sub])


def _py_resolve_include(owner_file: str, crate_dir: str, inc: tuple[str, bool]) -> str:
    rel, from_manifest = inc
    if from_manifest:
        return os.path.normpath(os.path.join(crate_dir, rel.lstrip("/")))
    return os.path.normpath(os.path.join(os.path.dirname(owner_file) or crate_dir, rel))


def _py_is_under_dir(path: str, d: str) -> bool:
    return path == d or path.startswith(d + os.sep)


def py_count_crate_non_test_loc(crate_dir: str) -> tuple[int, dict[str, int]]:
    target_roots = set(_py_discover_target_roots(crate_dir))
    visited: set[str] = set()
    scans: dict[str, dict] = {}
    excl_files: set[str] = set()
    excl_dirs: set[str] = set()
    queue: collections.deque[str] = collections.deque(sorted(target_roots))

    def drain() -> None:
        while queue:
            p = os.path.normpath(queue.popleft())
            if p in visited:
                continue
            visited.add(p)
            with open(p, "r", encoding="utf-8") as f:
                text = f.read()
            sc = _py_analyze_rust_source(text)
            is_root = p in target_roots
            for tm in sc["test_mods"]:
                cands, dirs = _py_resolve_mod(p, is_root, tm)
                excl_files.update(cands)
                excl_dirs.update(dirs)
            for ti in sc["test_includes"]:
                excl_files.add(_py_resolve_include(p, crate_dir, ti))
            if not sc["whole_file_cfg_test"]:
                for nm in sc["non_test_mods"]:
                    cands, _ = _py_resolve_mod(p, is_root, nm)
                    for cf in cands:
                        if os.path.isfile(cf) and cf not in visited:
                            queue.append(cf)
                            break
                for ni in sc["non_test_includes"]:
                    resolved = _py_resolve_include(p, crate_dir, ni)
                    if os.path.isfile(resolved) and resolved not in visited:
                        queue.append(resolved)
            scans[p] = sc

    drain()
    src_dir = os.path.join(crate_dir, "src")
    if os.path.isdir(src_dir):
        src_files: list[str] = []
        for dp, _, fns in os.walk(src_dir):
            for fn in sorted(fns):
                if fn.endswith(".rs"):
                    src_files.append(os.path.normpath(os.path.join(dp, fn)))
        for sf in sorted(src_files):
            if sf not in visited and sf not in excl_files and not any(_py_is_under_dir(sf, d) for d in excl_dirs):
                queue.append(sf)
        drain()

    total = 0
    per_file: dict[str, int] = {}
    for p, sc in sorted(scans.items()):
        if sc["whole_file_cfg_test"]:
            continue
        if p in excl_files or any(_py_is_under_dir(p, d) for d in excl_dirs):
            continue
        total += sc["loc"]
        per_file[os.path.relpath(p, crate_dir)] = sc["loc"]
    return total, per_file


# ============================================================================
# Initialize FMT-TESTLOG-1 writer
# ============================================================================

manifest_path = os.path.join(FIX_ROOT, "manifest.toml")
expected_path = os.path.join(FIX_ROOT, "expected_verdicts.toml")
template_path = fpath("docs/adr/BUDGET-AMEND-template.md")

py_expected_digest = tl.blake3_file(expected_path)
bin_digest = tl.blake3_file(XTASK_BIN)
manifest_digest = tl.blake3_file(manifest_path)
budgets_digest = tl.blake3_file(fpath("registries/budgets.toml"))
profiles_digest = tl.blake3_file(fpath("registries/build_profiles.toml"))
stack_lock_digest = tl.blake3_file(fpath("franken-stack.lock"))
lifts_digest = tl.blake3_file(fpath("registries/lifts.toml"))
template_digest = tl.blake3_file(template_path)

git_label, commit_dig = tl.commit_digest(
    REPO_ROOT,
    [stack_lock_digest, budgets_digest, profiles_digest, manifest_digest, lifts_digest],
)

writer = tl.TestlogWriter(
    bead="BD-003",
    repo_root=REPO_ROOT,
    script_path=SCRIPT_PATH,
    build_profile="m0",
    start_inputs={
        "bin:xtask": bin_digest,
        "commit": commit_dig,
        "fixtures": manifest_digest,
        "mutation_library": manifest_digest,
        "registry": budgets_digest,
        "registry:build_profiles": profiles_digest,
        "registry:lifts": lifts_digest,
        "stack_lock": stack_lock_digest,
        "template": template_digest,
    },
    git_label=git_label,
)

# Step 1: Cross-check shared pure-Python BLAKE3 against `xtask check-budgets --hash`.
proc_h, exec_h, dt_h = tl.run_binary(
    "xtask",
    XTASK_BIN,
    bin_digest,
    ["check-budgets", "--hash", "data/fixtures/bd-003/expected_verdicts.toml"],
    REPO_ROOT,
)
xt_expected_digest = proc_h.stdout.strip()
hash_ok = proc_h.returncode == 0 and xt_expected_digest == py_expected_digest
writer.emit(
    step="fixtures.blake3_crosscheck_xtask",
    inputs={"expected_verdicts": py_expected_digest},
    expected={"t": "str", "v": py_expected_digest, "src": f"fixture:{py_expected_digest}"},
    observed={"t": "str", "v": xt_expected_digest or f"rc={proc_h.returncode}"},
    cmp_op="eq",
    verdict="PASS" if hash_ok else "FAIL",
    decision="accepted" if hash_ok else "refused",
    reason=None if hash_ok else f"rc={proc_h.returncode} got={xt_expected_digest!r} stderr={proc_h.stderr.strip()[:200]}",
    refusal=None,
    fault=None,
    exec_rec=exec_h,
    elapsed_ms=dt_h,
    gate="GATE-SCOPE-01",
    stage="GATE-SCOPE-01/M0/fixtures",
)

# Step 2: Verify pinned BLAKE3 fixture manifest and BUDGET-AMEND ADR template fields.
t0 = tl.time.monotonic_ns()
manifest_rows = parse_flat_array_toml(manifest_path, "file")
digest_mismatches: list[str] = []
for row in manifest_rows:
    full = os.path.join(FIX_ROOT, row["path"])
    if not os.path.isfile(full):
        digest_mismatches.append(f"missing:{row['path']}")
        continue
    actual = tl.blake3_file(full)
    if actual != row["blake3"]:
        digest_mismatches.append(f"mismatch:{row['path']}")

with open(template_path, "r", encoding="utf-8") as tf:
    tmpl_text = tf.read()
required_tmpl_tokens = [
    "BUDGET-AMEND-",
    "**Record ID:**",
    "**Crate:**",
    "**Current kLOC:**",
    "**Proposed kLOC:**",
    "**Raise-or-Split:**",
    "**Consuming beads affected:**",
    "## Reason",
    "115%",
]
missing_tmpl = [tok for tok in required_tmpl_tokens if tok not in tmpl_text]
dt_verify = (tl.time.monotonic_ns() - t0) / 1_000_000.0
pin_ok = len(manifest_rows) > 0 and not digest_mismatches and not missing_tmpl

writer.emit(
    step="fixtures.verify_blake3_pins_and_template",
    inputs={
        "expected_verdicts": py_expected_digest,
        "manifest": manifest_digest,
        "template": template_digest,
    },
    expected={
        "t": "map",
        "v": {
            "digest_mismatches": {"t": "int", "v": "0"},
            "missing_template_fields": {"t": "int", "v": "0"},
        },
        "src": f"fixture:{manifest_digest}",
    },
    observed={
        "t": "map",
        "v": {
            "digest_mismatches": {"t": "int", "v": str(len(digest_mismatches))},
            "missing_template_fields": {"t": "int", "v": str(len(missing_tmpl))},
        },
    },
    cmp_op="eq",
    verdict="PASS" if pin_ok else "FAIL",
    decision="accepted" if pin_ok else "refused",
    reason=None if pin_ok else f"mismatches={digest_mismatches[:5]} missing_tmpl={missing_tmpl}",
    refusal=None,
    fault=None,
    exec_rec=None,
    elapsed_ms=dt_verify,
    gate="GATE-SCOPE-01",
    stage="GATE-SCOPE-01/M0/fixtures",
)


def extract_diag_checks(parsed: dict) -> set[str]:
    out: set[str] = set()
    for pr in parsed.get("profiles", []):
        for d in pr.get("diagnostics", []):
            if "check" in d:
                out.add(d["check"])
    return out


def run_case(case: dict, step_prefix: str, trial_idx: int | None) -> None:
    check = case["check"]
    profile = case["profile"]
    profiles_rel = os.path.join("data", "fixtures", "bd-003", case["profiles_file"])
    meta_rel = os.path.join("data", "fixtures", "bd-003", case["metadata"])
    fix_root_rel = os.path.join("data", "fixtures", "bd-003", case["fixture_root"])
    budgets_rel = os.path.join("data", "fixtures", "bd-003", "budgets.toml")

    argv = [
        check,
        "--budgets", budgets_rel,
        "--profiles", profiles_rel,
        "--profile", profile,
        "--metadata", f"{profile}={meta_rel}",
        "--fixture-root", fix_root_rel,
        "--repo-root", ".",
        "--json",
    ]
    if check == "check-layers" and case.get("skip_disk_contracts", False):
        argv.append("--skip-disk-contracts")
    if "variances" in case:
        argv.extend(["--variances", os.path.join("data", "fixtures", "bd-003", case["variances"])])
    if "adr_dir" in case:
        argv.extend(["--adr-dir", os.path.join("data", "fixtures", "bd-003", case["adr_dir"])])

    proc, exec_rec, dt = tl.run_binary("xtask", XTASK_BIN, bin_digest, argv, REPO_ROOT)
    stdout_text = proc.stdout.strip()
    stderr_text = proc.stderr.strip()
    combined = stdout_text + "\n" + stderr_text
    no_ref_code = "FPLINE-REF-" not in combined

    parsed = json.loads(stdout_text) if stdout_text.startswith("{") else {}
    observed_verdict = str(parsed.get("verdict", "ERR"))
    diag_checks = extract_diag_checks(parsed)

    expected_verdict = case["expected_verdict"]
    expected_exit = int(case["expected_exit"])
    req_checks = list(case.get("expected_checks", []))
    req_subs = list(case.get("expected_substrings", []))

    checks_ok = all(c in diag_checks for c in req_checks)
    subs_ok = all(s in combined for s in req_subs)
    verdict_ok = (
        proc.returncode == expected_exit
        and observed_verdict == expected_verdict
        and checks_ok
        and subs_ok
        and no_ref_code
    )

    # Extra semantic assertions for clean scope runs (GateRecord + D-12 + variance classes)
    extra_note = ""
    if check == "check-scope" and expected_verdict == "PASS" and verdict_ok:
        prs = parsed.get("profiles", [])
        if not prs:
            verdict_ok = False
            extra_note = "empty profiles array"
        else:
            pr0 = prs[0]
            gr = pr0.get("gate_record", {})
            ci = pr0.get("closure_inspection", {})
            units_row = next((c for c in pr0.get("crates", []) if c.get("crate") == "fpline-units"), None)
            if gr.get("gate_id") != "GATE-SCOPE-01":
                verdict_ok = False
                extra_note = "missing GateRecord gate_id=GATE-SCOPE-01"
            elif ci.get("certifies_rider_free") is not False:
                verdict_ok = False
                extra_note = "closure_inspection must set certifies_rider_free=false"
            elif not units_row or (units_row.get("variance") or {}).get("class") != 5:
                verdict_ok = False
                extra_note = "expected unclassified fpline-units to report open class 5 variance"

    # Anti-false-pass check: 115%/116% ceiling fixtures MUST prove BUDGET-AMEND-001 was loaded
    # AND the hard 1.15x ceiling still blocked even with the valid approved ADR attached (PR2).
    if case["id"] in ("seeded_exact_115x_with_adr", "seeded_over_116x_with_adr") and verdict_ok:
        prs = parsed.get("profiles", [])
        env_row = next(
            (c for c in (prs[0].get("crates", []) if prs else []) if c.get("crate") == "fpline-envelope"),
            None,
        )
        if not env_row or env_row.get("budget_amend_adr") != "BUDGET-AMEND-001" or env_row.get("threshold") != "block_ceiling":
            verdict_ok = False
            extra_note = f"ceiling test must prove BUDGET-AMEND-001 loaded and threshold=block_ceiling; got {env_row}"

    is_mutation = expected_verdict == "FAIL"
    step_name = f"{step_prefix}.{case['id']}"
    scope_failures = []
    if check == "check-scope" and not verdict_ok:
        for row in parsed.get("profiles", []):
            for diag in row.get("diagnostics", []):
                if diag.get("severity") == "FAIL":
                    detail = f"{diag['check']} [{diag['crate']}]: {diag['message']}"
                    scope_failures.append(detail)
                    print(f"{step_name}: {detail}", file=sys.stderr)
    inputs_map = {
        "budgets": tl.blake3_file(fpath(budgets_rel)),
        "expected_verdicts": py_expected_digest,
        "metadata": tl.blake3_file(fpath(meta_rel)),
        "profiles": tl.blake3_file(fpath(profiles_rel)),
    }

    if is_mutation:
        fault_class = case.get("fault_class", case["id"])
        writer.emit(
            step=step_name,
            inputs=inputs_map,
            expected={"t": "enum", "of": "mutation_outcome", "v": "caught", "src": f"fixture:{py_expected_digest}"},
            observed={"t": "enum", "of": "mutation_outcome", "v": "caught" if verdict_ok else "missed"},
            cmp_op="eq",
            verdict="PASS" if verdict_ok else "FAIL",
            decision="caught" if verdict_ok else "missed",
            reason=None if verdict_ok else (
                f"rc={proc.returncode} verdict={observed_verdict} diag_checks={sorted(diag_checks)} "
                f"req_checks={req_checks} req_subs={req_subs} no_ref={no_ref_code} {extra_note}"
            )[:500],
            refusal=None,
            fault={
                "class": fault_class,
                "library": manifest_digest,
                "trial": int(trial_idx or 0),
                "control": f"xtask.{check}" if verdict_ok else "missed",
            },
            exec_rec=exec_rec,
            elapsed_ms=dt,
            gate="GATE-SCOPE-01",
            stage=f"GATE-SCOPE-01/{profile}/{case['id']}",
        )
    else:
        writer.emit(
            step=step_name,
            inputs=inputs_map,
            expected={
                "t": "map",
                "v": {
                    "exit": {"t": "int", "v": str(expected_exit)},
                    "verdict": {"t": "str", "v": expected_verdict},
                },
                "src": f"fixture:{py_expected_digest}",
            },
            observed={
                "t": "map",
                "v": {
                    "exit": {"t": "int", "v": str(proc.returncode)},
                    "verdict": {"t": "str", "v": observed_verdict},
                },
            },
            cmp_op="eq",
            verdict="PASS" if verdict_ok else "FAIL",
            decision="accepted" if verdict_ok else "refused",
            reason=None if verdict_ok else (
                f"{extra_note} {' | '.join(scope_failures) or combined.strip() or f'rc={proc.returncode} verdict={observed_verdict}'}"
            ).strip()[:500],
            refusal=None,
            fault=None,
            exec_rec=exec_rec,
            elapsed_ms=dt,
            gate="GATE-SCOPE-01",
            stage=f"GATE-SCOPE-01/{profile}/{step_prefix}",
        )


cases = parse_flat_array_toml(expected_path, "case")
clean_cases = [c for c in cases if c["expected_verdict"] == "PASS"]
seeded_cases = [c for c in cases if c["expected_verdict"] == "FAIL"]

# Phase 1: Clean M0 profiles pass both check-layers and check-scope --json.
for c in clean_cases:
    run_case(c, "clean", None)

# Phase 2: Apply each seeded violation fixture in turn and expect exact CI failure.
for idx, c in enumerate(seeded_cases):
    run_case(c, "mutation", idx)

# Phase 2b: REVIEW-falsepass-4 §3.4 & §3.5 end-to-end mutation checks (using small temp files
# colocated with LOG_PATH so no scratch writes ever land on an unrelated volume).
scratch_parent = os.path.dirname(os.path.abspath(LOG_PATH))
with tempfile.TemporaryDirectory(prefix="bd003-rework-", dir=scratch_parent) as tmp_dir:
    def emit_inline_mutation(
        step_name: str,
        fault_class: str,
        trial_num: int,
        argv: list[str],
        req_checks: list[str],
        req_subs: list[str],
        inputs_map: dict[str, str],
    ) -> None:
        proc, exec_rec, dt = tl.run_binary("xtask", XTASK_BIN, bin_digest, argv, REPO_ROOT)
        out_s = proc.stdout.strip()
        err_s = proc.stderr.strip()
        comb = out_s + "\n" + err_s
        parsed = json.loads(out_s) if out_s.startswith("{") else {}
        obs_v = str(parsed.get("verdict", "ERR"))
        dchecks = extract_diag_checks(parsed)
        ok = (
            proc.returncode == 1
            and obs_v == "FAIL"
            and all(c in dchecks for c in req_checks)
            and all(s in comb for s in req_subs)
            and "FPLINE-REF-" not in comb
        )
        writer.emit(
            step=step_name,
            inputs=inputs_map,
            expected={"t": "enum", "of": "mutation_outcome", "v": "caught", "src": f"fixture:{manifest_digest}"},
            observed={"t": "enum", "of": "mutation_outcome", "v": "caught" if ok else "missed"},
            cmp_op="eq",
            verdict="PASS" if ok else "FAIL",
            decision="caught" if ok else "missed",
            reason=None if ok else (
                f"rc={proc.returncode} verdict={obs_v} diag_checks={sorted(dchecks)} "
                f"req_checks={req_checks} req_subs={req_subs} stderr={err_s[:180]}"
            )[:500],
            refusal=None,
            fault={
                "class": fault_class,
                "library": manifest_digest,
                "trial": trial_num,
                "control": "xtask.check-scope" if ok else "missed",
            },
            exec_rec=exec_rec,
            elapsed_ms=dt,
            gate="GATE-SCOPE-01",
            stage=f"GATE-SCOPE-01/rework/{fault_class}",
        )

    fix_budgets = "data/fixtures/bd-003/budgets.toml"
    fix_profiles = "data/fixtures/bd-003/build_profiles.toml"
    fix_meta_m0 = "data/fixtures/bd-003/metadata/m0.json"
    base_inputs = {
        "budgets": tl.blake3_file(fpath(fix_budgets)),
        "metadata": tl.blake3_file(fpath(fix_meta_m0)),
        "profiles": tl.blake3_file(fpath(fix_profiles)),
    }

    # 3.4a: Missing CONTRACT.md MUST fail check-scope (never silently pass).
    emit_inline_mutation(
        step_name="mutation.check_scope_missing_contract",
        fault_class="check_scope_missing_contract",
        trial_num=len(seeded_cases),
        argv=[
            "check-scope",
            "--budgets", fix_budgets,
            "--profiles", fix_profiles,
            "--profile", "m0",
            "--metadata", f"m0={fix_meta_m0}",
            "--fixture-root", "data/fixtures/bd-003/seeded/missing_contract",
            "--variances", "data/fixtures/bd-003/variances_clean.toml",
            "--adr-dir", "data/fixtures/bd-003/adrs",
            "--repo-root", ".",
            "--json",
        ],
        req_checks=["check-scope::contract_missing"],
        req_subs=["fpline-units"],
        inputs_map=base_inputs,
    )

    # 3.4b: Corrupt lifts.toml MUST fail check-scope (never silently return 0 lifts).
    corrupt_lifts = os.path.join(tmp_dir, "corrupt_lifts.toml")
    with open(corrupt_lifts, "w", encoding="utf-8") as cf:
        cf.write("[[lift\nnot valid toml\n")
    emit_inline_mutation(
        step_name="mutation.check_scope_corrupt_lifts",
        fault_class="check_scope_corrupt_lifts",
        trial_num=len(seeded_cases) + 1,
        argv=[
            "check-scope",
            "--budgets", fix_budgets,
            "--profiles", fix_profiles,
            "--profile", "m0",
            "--metadata", f"m0={fix_meta_m0}",
            "--fixture-root", "data/fixtures/bd-003/workspace_clean",
            "--variances", "data/fixtures/bd-003/variances_clean.toml",
            "--adr-dir", "data/fixtures/bd-003/adrs",
            "--lifts", corrupt_lifts,
            "--repo-root", ".",
            "--json",
        ],
        req_checks=["check-scope::lifts_load_error"],
        req_subs=["corrupt_lifts.toml"],
        inputs_map={**base_inputs, "lifts": tl.blake3_file(corrupt_lifts)},
    )

    # 3.5a: Proposed (unapproved) BUDGET-AMEND ADR MUST be rejected in 100%..115% band.
    mini_root = os.path.join(tmp_dir, "mini_unapproved")
    mini_crate_src = os.path.join(mini_root, "crates", "fpline-core", "src")
    mini_adr_dir = os.path.join(mini_root, "adrs")
    os.makedirs(mini_crate_src, exist_ok=True)
    os.makedirs(mini_adr_dir, exist_ok=True)
    with open(os.path.join(mini_root, "crates", "fpline-core", "Cargo.toml"), "w", encoding="utf-8") as cmf:
        cmf.write('[package]\nname = "fpline-core"\nversion = "0.0.1"\nedition = "2024"\n')
    with open(os.path.join(mini_crate_src, "lib.rs"), "w", encoding="utf-8") as lf:
        # 11 non-test lines -> 110% of 0.010 kLOC (10 LOC) governing budget.
        for ln_i in range(11):
            lf.write(f"pub const K{ln_i}: u32 = {ln_i};\n")
    with open(os.path.join(mini_root, "crates", "fpline-core", "CONTRACT.md"), "w", encoding="utf-8") as cf:
        cf.write(
            "# Crate Contract: `fpline-core`\n"
            "- **Authoring bead:** `BD-012`\n"
            "- **Earliest consuming bead:** `BD-013`\n\n"
            "## Purpose\nMini fixture.\n\n"
            "## Inputs\nNone.\n\n"
            "## Outputs\nConstants.\n\n"
            "## Invariants\nDeterministic.\n\n"
            "## Refusals\nNone.\n\n"
            "## Determinism class\nExact.\n\n"
            "## Evidence class of outputs\nNeutral fixture data.\n\n"
            "## Validity domain\nBounded constants.\n\n"
            "## Oracles\nOwned by BD-003.\n\n"
            "## Known gaps\nNone.\n"
        )
    mini_budgets = os.path.join(mini_root, "budgets.toml")
    with open(mini_budgets, "w", encoding="utf-8") as bf:
        bf.write(
            "schema = 1\n\n"
            "[targets]\n"
            "total_crates = 1\n"
            "total_kloc_target = 0.010\n"
            "ceiling_multiplier = 1.15\n"
            "ceiling_kloc_target = 0.012\n"
            "m0_first_ship_crates = 1\n"
            "m0_full_budget_kloc_target = 0.010\n"
            "m0_slice_kloc_target = 0.010\n"
            'cx_crates = ["fpline-runtime"]\n'
            "cx_kloc_target = 0.0\n\n"
            "[[crate]]\n"
            'crate = "fpline-core"\n'
            'layer = "S0"\n'
            'subsystem = "Trench"\n'
            'main_deps = ["std"]\n'
            "kloc_target = 0.010\n"
            'first_ship = "M0"\n'
            'first_ship_slices = ["M0"]\n'
            'status = "active"\n'
            'contract = "crates/fpline-core/CONTRACT.md"\n'
        )
    mini_profiles = os.path.join(mini_root, "profiles.toml")
    with open(mini_profiles, "w", encoding="utf-8") as pf:
        pf.write(
            "schema = 1\n\n"
            "[[profile]]\n"
            'id = "m0"\n'
            'binaries = ["fplined"]\n'
            'target_triple = "x86_64-unknown-linux-gnu"\n'
            'milestone = "M0"\n'
            "fallbacks = []\n"
            'edge_classes_allowed = ["normal", "build"]\n\n'
            "[profile.features]\n\n"
            "[profile.process]\n"
            'fplined = { os_user = "fplined", role = "daemon", package = "fpline-core", uses_runtime = false }\n'
        )
    mini_meta = os.path.join(mini_root, "meta.json")
    core_id = "path+file:///mini/crates/fpline-core#0.0.1"
    with open(mini_meta, "w", encoding="utf-8") as mf:
        json.dump(
            {
                "packages": [
                    {
                        "id": core_id,
                        "name": "fpline-core",
                        "version": "0.0.1",
                        "source": None,
                        "manifest_path": os.path.join(mini_root, "crates", "fpline-core", "Cargo.toml"),
                        "dependencies": [],
                        "targets": [{"kind": ["lib"], "name": "fpline_core"}],
                        "features": {},
                    }
                ],
                "workspace_members": [core_id],
                "resolve": {
                    "root": core_id,
                    "nodes": [{"id": core_id, "deps": [], "features": []}],
                },
            },
            mf,
        )
    unapproved_adr = os.path.join(mini_adr_dir, "BUDGET-AMEND-099.md")
    with open(unapproved_adr, "w", encoding="utf-8") as af:
        af.write(
            "# `BUDGET-AMEND-099`: Proposed amendment for `fpline-core`\n\n"
            "- **Record ID:** `BUDGET-AMEND-099`\n"
            "- **Status:** `proposed`\n"
            "- **Crate:** `fpline-core`\n"
            "- **Current kLOC:** `0.010`\n"
            "- **Proposed kLOC:** `0.012`\n"
        )
    mini_catalog = os.path.join(mini_root, ".beads", "issues.jsonl")
    os.makedirs(os.path.dirname(mini_catalog), exist_ok=True)
    with open(mini_catalog, "w", encoding="utf-8") as export:
        export.write('{"id":"fixture-other-bead","external_ref":"BD-999","labels":["m0"]}\n')
    mini_scope_args = [
        "check-scope",
        "--budgets", mini_budgets,
        "--profiles", mini_profiles,
        "--profile", "m0",
        "--metadata", f"m0={mini_meta}",
        "--adr-dir", mini_adr_dir,
        "--lifts", "registries/lifts.toml",
        "--repo-root", mini_root,
        "--json",
    ]
    mini_scope_inputs = {
        "adr": tl.blake3_file(unapproved_adr),
        "budgets": tl.blake3_file(mini_budgets),
        "metadata": tl.blake3_file(mini_meta),
        "profiles": tl.blake3_file(mini_profiles),
    }
    emit_inline_mutation(
        step_name="mutation.check_scope_wrong_consumer_catalog_root",
        fault_class="wrong_consumer_catalog_root",
        trial_num=len(seeded_cases) + 4,
        argv=mini_scope_args,
        req_checks=["check-scope::missing_first_consumer_bead"],
        req_subs=["consumer BD-013 is absent from the checked-in bead export"],
        inputs_map={**mini_scope_inputs, "consumer_catalog": tl.blake3_file(mini_catalog)},
    )
    emit_inline_mutation(
        step_name="mutation.check_scope_unapproved_budget_amend",
        fault_class="unapproved_budget_amend_adr",
        trial_num=len(seeded_cases) + 2,
        argv=[*mini_scope_args, "--consumer-catalog-root", REPO_ROOT],
        req_checks=["check-scope::over_budget_no_adr"],
        req_subs=["fpline-core", "BUDGET-AMEND-099", "proposed", '"earliest_consuming_bead":"BD-013"'],
        inputs_map=mini_scope_inputs,
    )

    # 3.5b: Class-4 variance pointing to a rejected scope-change ADR MUST fail.
    rej_adr_dir = os.path.join(tmp_dir, "rejected_adrs")
    os.makedirs(rej_adr_dir, exist_ok=True)
    rej_adr = os.path.join(rej_adr_dir, "ADR-SCOPE-999.md")
    with open(rej_adr, "w", encoding="utf-8") as af:
        af.write(
            "# `ADR-SCOPE-999`: Scope removal\n\n"
            "- **Record ID:** `ADR-SCOPE-999`\n"
            "- **Status:** `rejected`\n"
        )
    rej_var = os.path.join(tmp_dir, "variances_class4_rejected.toml")
    with open(rej_var, "w", encoding="utf-8") as vf:
        vf.write(
            "[[variance]]\n"
            'crate = "fpline-units"\n'
            "class = 4\n"
            'evidence = "Attempted scope removal backed by rejected ADR."\n'
            'scope_change_adr = "ADR-SCOPE-999"\n'
        )
    emit_inline_mutation(
        step_name="mutation.check_scope_rejected_scope_adr",
        fault_class="rejected_scope_change_adr",
        trial_num=len(seeded_cases) + 3,
        argv=[
            "check-scope",
            "--budgets", fix_budgets,
            "--profiles", fix_profiles,
            "--profile", "m0",
            "--metadata", f"m0={fix_meta_m0}",
            "--fixture-root", "data/fixtures/bd-003/workspace_clean",
            "--variances", rej_var,
            "--adr-dir", rej_adr_dir,
            "--repo-root", ".",
            "--json",
        ],
        req_checks=["check-scope::removed_scope_requires_adr"],
        req_subs=["fpline-units", "class 4"],
        inputs_map={
            **base_inputs,
            "adr": tl.blake3_file(rej_adr),
            "variances": tl.blake3_file(rej_var),
        },
    )

    # AC1: Check provenance through an include with trailing trivia, then refuse an
    # include whose path requires macro expansion.
    mini_lib = Path(mini_crate_src) / "lib.rs"
    mini_asset = Path(mini_crate_src) / "record.bin"
    mini_asset.write_bytes(
        b"\xff\n//! Provenance: frankensim illustrative copied-source marker\n",
    )
    include_argv = [*mini_scope_args, "--consumer-catalog-root", REPO_ROOT]
    include_inputs = {
        **mini_scope_inputs,
        "consumer_catalog": tl.blake3_file(fpath(".beads/issues.jsonl")),
        "asset": tl.blake3_file(str(mini_asset)),
    }
    mini_lib.write_text(
        "pub const BYTES: &[u8] = include_bytes!("
        'concat!(env!("CARGO_MANIFEST_DIR"), "/src/record.bin")'
        " /* fixture origin */);\n",
        encoding="utf-8",
    )
    emit_inline_mutation(
        step_name="mutation.check_scope_included_fixture_provenance",
        fault_class="included_fixture_provenance",
        trial_num=len(seeded_cases) + 5,
        argv=include_argv,
        req_checks=["check-scope::frankensim_copied_in_m0_m2"],
        req_subs=["record.bin:2:"],
        inputs_map={**include_inputs, "source": tl.blake3_file(str(mini_lib))},
    )
    mini_lib.write_text(
        'macro_rules! fixture_path { () => { "record.bin" }; }\n'
        "pub const BYTES: &[u8] = include_bytes!(fixture_path!());\n",
        encoding="utf-8",
    )
    emit_inline_mutation(
        step_name="mutation.check_scope_unresolved_data_include",
        fault_class="unresolved_data_include",
        trial_num=len(seeded_cases) + 6,
        argv=include_argv,
        req_checks=["check-scope::unresolved_data_include"],
        req_subs=["lib.rs:2:", "include_bytes!"],
        inputs_map={**include_inputs, "source": tl.blake3_file(str(mini_lib))},
    )

    # Phase 3: Restore clean M0 profiles and confirm both check-layers and check-scope pass again.
    for c in clean_cases:
        run_case(c, "restore", None)

    # ========================================================================
    # Phase 4: Live workspace check-scope + independent Python LOC cross-check
    # (REVIEW-falsepass-4 §3.1 & §3.2)
    # ========================================================================
    ws_doc = _py_parse_cargo_toml(fpath("Cargo.toml"))
    ws_members = ws_doc.get("workspace", {}).get("members", [])
    live_crates: dict[str, str] = {}
    for rel_member in ws_members:
        m_dir = fpath(str(rel_member))
        m_doc = _py_parse_cargo_toml(os.path.join(m_dir, "Cargo.toml"))
        pkg_name = str(m_doc.get("package", {}).get("name", "")).strip()
        if pkg_name:
            live_crates[pkg_name] = m_dir

    # Judge each crate at the milestone the registry says it first ships in. One
    # M0 profile over the whole workspace refuses every M1 crate for being M1.
    # An M0 crate that reaches an M1 crate is still refused in the M0 profile.
    first_ship: dict[str, str] = {}
    with open(fpath("registries/budgets.toml"), "r", encoding="utf-8") as btf:
        for block in btf.read().split("[[crate]]")[1:]:
            m_name = re.search(r'^crate\s*=\s*"([^"]+)"', block, re.M)
            m_ship = re.search(r'^first_ship\s*=\s*"(M[0-6])"', block, re.M)
            if m_name and m_ship:
                first_ship[m_name.group(1)] = m_ship.group(1)
    live_groups: dict[str, list[str]] = {}
    for pkg in sorted(live_crates):
        live_groups.setdefault(first_ship.get(pkg, "M0"), []).append(pkg)

    def live_profile(profile_id: str, milestone: str, pkgs: list[str]) -> str:
        bins_toml = ", ".join(f'"{p}"' for p in pkgs)
        proc_lines = "\n".join(
            f'{p} = {{ os_user = "fplined", role = "service", package = "{p}", uses_runtime = false }}'
            for p in pkgs
        )
        return (
            "[[profile]]\n"
            f'id = "{profile_id}"\n'
            f"binaries = [{bins_toml}]\n"
            'target_triple = "x86_64-unknown-linux-gnu"\n'
            f'milestone = "{milestone}"\n'
            "fallbacks = []\n"
            'edge_classes_allowed = ["normal", "build"]\n\n'
            "[profile.features]\n\n"
            "[profile.process]\n"
            f"{proc_lines}\n\n"
        )

    live_ids = {ms: f"live-{ms.lower()}-workspace" for ms in sorted(live_groups)}
    later_pkgs = [p for ms, pkgs in sorted(live_groups.items()) if ms != "M0" for p in pkgs]
    live_profiles_path = os.path.join(tmp_dir, "live_workspace_profiles.toml")
    with open(live_profiles_path, "w", encoding="utf-8") as lpf:
        lpf.write("schema = 1\n\n")
        for ms, pkgs in sorted(live_groups.items()):
            lpf.write(live_profile(live_ids[ms], ms, pkgs))
        if later_pkgs:
            lpf.write(live_profile("live-early-crates", "M0", later_pkgs))
    live_profiles_digest = tl.blake3_file(live_profiles_path)

    py_counts: dict[str, int] = {}
    for cname, cpath in sorted(live_crates.items()):
        py_loc, _ = py_count_crate_non_test_loc(cpath)
        py_counts[cname] = py_loc

    def scope_argv(profile_ids: list[str]) -> list[str]:
        return [
            "check-scope",
            "--live",
            "--budgets", "registries/budgets.toml",
            "--profiles", live_profiles_path,
            *(arg for profile_id in profile_ids for arg in ("--profile", profile_id)),
            "--adr-dir", "docs/adr",
            "--lifts", "registries/lifts.toml",
            "--repo-root", ".",
            "--json",
        ]

    proc_live, exec_live, dt_live = tl.run_binary(
        "xtask", XTASK_BIN, bin_digest, scope_argv(sorted(live_ids.values())), REPO_ROOT
    )
    live_out = proc_live.stdout.strip()
    live_err = proc_live.stderr.strip()
    live_parsed = json.loads(live_out) if live_out.startswith("{") else {}
    live_reports = (live_parsed.get("profiles") or []) if live_parsed else []
    live_rows = {c["crate"]: c for report in live_reports for c in report.get("crates", []) if "crate" in c}
    live_diags = [d for report in live_reports for d in report.get("diagnostics", [])]

    # Step 4a (§3.1): Independent Python vs Rust LOC cross-check across all live workspace crates.
    loc_mismatches: list[str] = []
    for cname, py_loc in sorted(py_counts.items()):
        row = live_rows.get(cname)
        if row is None:
            loc_mismatches.append(f"{cname}:missing_from_xtask(py={py_loc})")
        elif int(row.get("non_test_loc", -1)) != py_loc:
            loc_mismatches.append(f"{cname}:xtask={row.get('non_test_loc')}!=py={py_loc}")
    source_scan_errors = [
        d.get("message", d["check"])
        for d in live_diags
        if d.get("check") in {
            "check-scope::unresolved_data_include",
            "check-scope::source_scan_error",
        }
    ]
    crosscheck_ok = (
        len(live_reports) == len(live_groups)
        and len(live_rows) >= len(py_counts)
        and not loc_mismatches
        and not source_scan_errors
    )
    writer.emit(
        step="live.loc_counter_independent_crosscheck",
        inputs={
            "budgets": budgets_digest,
            "lifts": lifts_digest,
            "profiles": live_profiles_digest,
        },
        expected={
            "t": "map",
            "v": {
                "crates_checked": {"t": "int", "v": str(len(py_counts))},
                "mismatches": {"t": "int", "v": "0"},
                "source_scan_errors": {"t": "int", "v": "0"},
                **{f"loc_{k}": {"t": "int", "v": str(v)} for k, v in sorted(py_counts.items())},
            },
            "src": f"oracle:python-loc:{commit_dig}",
        },
        observed={
            "t": "map",
            "v": {
                "crates_checked": {"t": "int", "v": str(len(live_rows))},
                "mismatches": {"t": "int", "v": str(len(loc_mismatches))},
                "source_scan_errors": {"t": "int", "v": str(len(source_scan_errors))},
                **{
                    f"loc_{k}": {"t": "int", "v": str(live_rows[k]["non_test_loc"]) if k in live_rows else "-1"}
                    for k in sorted(py_counts)
                },
            },
        },
        cmp_op="eq",
        verdict="PASS" if crosscheck_ok else "FAIL",
        decision="accepted" if crosscheck_ok else "refused",
        reason=None if crosscheck_ok else (
            f"rc={proc_live.returncode} source_scan_errors={source_scan_errors} "
            f"mismatches={loc_mismatches} stderr={live_err[:200]}"
        )[:500],
        refusal=None,
        fault=None,
        exec_rec=exec_live,
        elapsed_ms=dt_live,
        gate="GATE-SCOPE-01",
        stage="GATE-SCOPE-01/live/loc-crosscheck",
    )

    # Step 4b (§3.2 + msg 40663): Live GATE-SCOPE-01 checker-correctness oracle against
    # live registries/budgets.toml and docs/adr (independent of check-scope; CI's live
    # check-scope step remains the hard compliance gate).
    # Independently parse xtask's kloc_target from registries/budgets.toml.
    py_xtask_gov = -1
    py_xtask_kloc = None
    with open(fpath("registries/budgets.toml"), "r", encoding="utf-8") as btf:
        for block in btf.read().split("[[crate]]")[1:]:
            if 'crate = "xtask"' in block:
                m_kloc = re.search(r"kloc_target\s*=\s*([0-9]+(?:\.[0-9]+)?)", block)
                if m_kloc:
                    py_xtask_kloc = float(m_kloc.group(1))
                    py_xtask_gov = int(round(py_xtask_kloc * 1000.0))
                break

    py_xtask_loc = py_counts["xtask"]
    py_has_accepted_amend = False
    adr_dir_live = fpath("docs/adr")
    if os.path.isdir(adr_dir_live):
        for fname in sorted(os.listdir(adr_dir_live)):
            if (
                not fname.startswith("BUDGET-AMEND")
                or not fname.endswith(".md")
                or fname.lower() == "budget-amend-template.md"
            ):
                continue
            with open(os.path.join(adr_dir_live, fname), "r", encoding="utf-8") as af:
                body = af.read()
            adr_crate = ""
            adr_status = ""
            adr_current = None
            adr_proposed = None
            for raw_line in body.splitlines():
                t = raw_line.strip().lstrip("-").strip()
                lo = t.lower()
                if lo.startswith("**crate:**") or lo.startswith("crate:"):
                    adr_crate = t.split(":", 1)[1].replace("`", "").replace("*", "").strip()
                elif lo.startswith("**status:**") or lo.startswith("status:"):
                    adr_status = t.split(":", 1)[1].replace("`", "").replace("*", "").strip().lower()
                elif lo.startswith("**current kloc:**") or lo.startswith("current kloc:"):
                    val_s = t.split(":", 1)[1].replace("`", "").replace("*", "").strip()
                    try:
                        adr_current = float(val_s)
                    except ValueError:
                        adr_current = None
                elif lo.startswith("**proposed kloc:**") or lo.startswith("proposed kloc:"):
                    val_s = t.split(":", 1)[1].replace("`", "").replace("*", "").strip().split()
                    if val_s:
                        try:
                            adr_proposed = float(val_s[0])
                        except ValueError:
                            adr_proposed = None
            bad_statuses = ("proposed", "rejected", "superseded", "draft", "candidate", "pending", "denied", "not", "revoked")
            status_ok = (adr_status.startswith("approved") or adr_status.startswith("accepted")) and not any(
                b in adr_status for b in bad_statuses
            )
            covers = (
                adr_proposed is not None
                and adr_proposed > 0.0
                and int(round(adr_proposed * 1000.0)) >= py_xtask_loc
                and int(round(adr_proposed * 1000.0)) > py_xtask_gov
            )
            if adr_crate == "xtask" and status_ok and covers and adr_current == py_xtask_kloc:
                py_has_accepted_amend = True

    if py_xtask_gov <= 0 or py_xtask_loc * 100 >= py_xtask_gov * 115:
        exp_thr, exp_verdict, exp_exit, exp_diag_check = ("block_ceiling", "FAIL", 1, "check-scope::ceiling_exceeded")
    elif py_xtask_loc * 100 >= py_xtask_gov * 100:
        if py_has_accepted_amend:
            exp_thr, exp_verdict, exp_exit, exp_diag_check = ("pass_amended", "PASS", 0, None)
        else:
            exp_thr, exp_verdict, exp_exit, exp_diag_check = ("fail_no_adr", "FAIL", 1, "check-scope::over_budget_no_adr")
    elif py_xtask_loc * 100 >= py_xtask_gov * 80:
        exp_thr, exp_verdict, exp_exit, exp_diag_check = ("warn", "PASS", 0, "check-scope::warning_threshold_80pct")
    else:
        exp_thr, exp_verdict, exp_exit, exp_diag_check = ("pass", "PASS", 0, None)

    live_verdict = str(live_parsed.get("verdict", "ERR"))
    xtask_row = live_rows.get("xtask", {})
    xtask_loc = int(xtask_row.get("non_test_loc", -1)) if xtask_row else -1
    xtask_gov = int(xtask_row.get("governing_budget_loc", -1)) if xtask_row else -1
    xtask_thr = str(xtask_row.get("threshold", "missing")) if xtask_row else "missing"
    xtask_ratio = str(xtask_row.get("ratio_pct", "missing")) if xtask_row else "missing"
    other_fails = sorted({
        f"{d.get('crate')}:{d.get('check')}"
        for d in live_diags
        if d.get("severity") == "FAIL" and d.get("crate") != "xtask"
    })
    diag_matches = True
    if exp_diag_check is not None:
        exp_sev = "FAIL" if exp_verdict == "FAIL" else "WARN"
        diag_matches = any(
            d.get("severity") == exp_sev
            and d.get("check") == exp_diag_check
            and d.get("crate") == "xtask"
            and str(py_xtask_loc) in str(d.get("message", ""))
            for d in live_diags
        )
    live_gate_ok = (
        bool(live_parsed)
        and bool(xtask_row)
        and proc_live.returncode == exp_exit
        and live_verdict == exp_verdict
        and xtask_gov == py_xtask_gov
        and xtask_loc == py_xtask_loc
        and xtask_thr == exp_thr
        and diag_matches
        and not other_fails
    )
    writer.emit(
        step="live.scope_checker_workspace_budget_oracle",
        inputs={
            "budgets": budgets_digest,
            "lifts": lifts_digest,
            "profiles": live_profiles_digest,
        },
        expected={
            "t": "map",
            "v": {
                "exit": {"t": "int", "v": str(exp_exit)},
                "verdict": {"t": "str", "v": exp_verdict},
                "xtask_non_test_loc": {"t": "int", "v": str(py_xtask_loc)},
                "xtask_governing_budget_loc": {"t": "int", "v": str(py_xtask_gov)},
                "xtask_threshold": {"t": "str", "v": exp_thr},
                "xtask_diag_present": {"t": "str", "v": "true"},
                "other_crate_fails": {"t": "int", "v": "0"},
            },
            "src": f"registry:{budgets_digest}",
        },
        observed={
            "t": "map",
            "v": {
                "exit": {"t": "int", "v": str(proc_live.returncode)},
                "verdict": {"t": "str", "v": live_verdict},
                "xtask_non_test_loc": {"t": "int", "v": str(xtask_loc)},
                "xtask_governing_budget_loc": {"t": "int", "v": str(xtask_gov)},
                "xtask_threshold": {"t": "str", "v": xtask_thr},
                "xtask_diag_present": {"t": "str", "v": "true" if diag_matches else "false"},
                "other_crate_fails": {"t": "int", "v": str(len(other_fails))},
            },
        },
        cmp_op="eq",
        verdict="PASS" if live_gate_ok else "FAIL",
        decision="accepted" if live_gate_ok else "refused",
        reason=None if live_gate_ok else (
            f"expected(rc={exp_exit} verdict={exp_verdict} thr={exp_thr} loc={py_xtask_loc}/{py_xtask_gov}) "
            f"observed(rc={proc_live.returncode} verdict={live_verdict} thr={xtask_thr} loc={xtask_loc}/{xtask_gov} "
            f"ratio={xtask_ratio}% diag_ok={diag_matches} other_fails={other_fails[:5]}) stderr={live_err[:150]}"
        )[:500],
        refusal=None,
        fault=None,
        exec_rec=exec_live,
        elapsed_ms=dt_live,
        gate="GATE-SCOPE-01",
        stage="GATE-SCOPE-01/live/budget",
    )

    # Step 4c: the same crates put into an M0 profile must each be refused as too
    # early, so splitting the live profile by milestone hides no such crate.
    if later_pkgs:
        proc_early, exec_early, dt_early = tl.run_binary(
            "xtask", XTASK_BIN, bin_digest, scope_argv(["live-early-crates"]), REPO_ROOT
        )
        early_out = proc_early.stdout.strip()
        early_parsed = json.loads(early_out) if early_out.startswith("{") else {}
        too_early = sorted({
            str(d.get("crate"))
            for report in early_parsed.get("profiles") or []
            for d in report.get("diagnostics", [])
            if d.get("check") == "check-scope::ineligible_milestone_consumer" and d.get("severity") == "FAIL"
        })
        early_ok = proc_early.returncode == 1 and too_early == sorted(later_pkgs)
        writer.emit(
            step="live.later_crate_in_m0_profile_refused",
            inputs={"budgets": budgets_digest, "profiles": live_profiles_digest},
            expected={
                "t": "map",
                "v": {
                    "exit": {"t": "int", "v": "1"},
                    "refused_crates": {"t": "str", "v": ",".join(sorted(later_pkgs))},
                },
                "src": f"registry:{budgets_digest}",
            },
            observed={
                "t": "map",
                "v": {
                    "exit": {"t": "int", "v": str(proc_early.returncode)},
                    "refused_crates": {"t": "str", "v": ",".join(too_early)},
                },
            },
            cmp_op="eq",
            verdict="PASS" if early_ok else "FAIL",
            decision="accepted" if early_ok else "refused",
            reason=None if early_ok else f"rc={proc_early.returncode} refused={too_early} stderr={proc_early.stderr.strip()[:200]}",
            refusal=None,
            fault=None,
            exec_rec=exec_early,
            elapsed_ms=dt_early,
            gate="GATE-SCOPE-01",
            stage="GATE-SCOPE-01/live/first-ship",
        )

receipt = writer.finish_and_write(LOG_PATH)
print(tl.canonical_json(receipt))
if (
    receipt["verdict"] != "PASS"
    or receipt.get("steps_not_run", 1) != 0
    or receipt.get("steps_pass", 0) <= 0
    or receipt.get("steps_fail", 1) != 0
):
    try:
        with open(LOG_PATH, "r", encoding="utf-8") as lf:
            for line in lf:
                rec = json.loads(line)
                if rec.get("kind") == "step" and rec.get("verdict") != "PASS":
                    print(
                        f"NON-PASS STEP {rec.get('step')}: verdict={rec.get('verdict')} reason={rec.get('reason')}",
                        file=sys.stderr,
                    )
    except Exception as exc:
        print(f"failed to dump non-PASS steps: {exc}", file=sys.stderr)
    sys.exit(1)
