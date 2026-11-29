#!/usr/bin/env python3
"""Route planning-review change items to the draft Part files they touch.

Usage: route_review.py --round 1 [--review-dir planning/review] [--draft-dir planning/draft]

A review file is planning/review/R<round>-<reviewer>.md. A change item starts at a heading (or bold line) that
carries an id `R<round>-<reviewer>-<nn>`. Inside the item, lines in ```diff fences that begin with "-" (not "---")
are quotes of the original plan. Each quote is searched for, whitespace-normalised, in every draft Part file.
The item is routed to every Part that holds at least one of its quotes; items with no matched quote are routed
to "UNMATCHED" for the lead.

Writes (atomically, never deleting anything):
  <review-dir>/R<round>_ROUTING.md            one row per item: id, title, Parts, quote hits, unmatched quotes
  <review-dir>/R<round>_bundle_<Part>.md      the full text of every item routed to that Part
"""
import argparse
import glob
import os
import re
import sys
import tempfile


def norm(s):
    s = s.replace(" ", " ")
    s = re.sub(r"\s+", " ", s).strip()
    return s


def part_key(path):
    return os.path.basename(path).split("_", 1)[0]


def atomic_write(path, text):
    d = os.path.dirname(path) or "."
    fd, tmp = tempfile.mkstemp(dir=d, prefix=".route.", suffix=".tmp")
    with os.fdopen(fd, "w", encoding="utf-8") as fh:
        fh.write(text)
    os.replace(tmp, path)


def split_items(text, rnd):
    id_re = re.compile(r"R%d-[A-Za-z0-9]+(?:-[A-Za-z]+[0-9]*)*-(\d+)" % rnd)
    lines = text.split("\n")
    starts = []
    for i, line in enumerate(lines):
        s = line.strip()
        if not (s.startswith("#") or s.startswith("**")):
            continue
        m = id_re.search(s[:120])
        if m:
            starts.append((i, m.group(0), s))
    items = []
    for k, (i, ident, head) in enumerate(starts):
        j = starts[k + 1][0] if k + 1 < len(starts) else len(lines)
        body = "\n".join(lines[i:j])
        title = re.sub(r"^[#*\s]+", "", head)
        title = title.replace(ident, "").strip(" :—-*·.|")
        items.append((ident, title[:110], body))
    # merge repeated ids (a heading and a bold restatement)
    merged, order = {}, []
    for ident, title, body in items:
        if ident in merged:
            merged[ident] = (merged[ident][0] or title, merged[ident][1] + "\n" + body)
        else:
            merged[ident] = (title, body)
            order.append(ident)
    return [(i, merged[i][0], merged[i][1]) for i in order]


def quotes(body):
    out, fenced = [], False
    for line in body.split("\n"):
        if line.strip().startswith("```") or line.strip().startswith("~~~"):
            fenced = not fenced
            continue
        if not fenced:
            continue
        if line.startswith("---") or line.startswith("@@"):
            continue
        if line.startswith("-"):
            q = norm(line[1:])
            if len(q) >= 12:
                out.append(q)
    return out


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--round", type=int, required=True)
    ap.add_argument("--review-dir", default="planning/review")
    ap.add_argument("--draft-dir", default="planning/draft")
    ap.add_argument("--exclude", action="append", default=[],
                    help="reviewer file stem to leave out of the Part bundles (still listed in the routing table)")
    ap.add_argument("--suffix", default="", help="bundle file suffix, e.g. _stats for a separate bundle set")
    ap.add_argument("--no-bundles", action="store_true", help="write only the routing table")
    ap.add_argument("--route", action="append", default=[],
                    help="manual route for an item with no quotes: ID=P1,P5 (overrides UNMATCHED)")
    a = ap.parse_args()

    parts = {}
    for p in sorted(glob.glob(os.path.join(a.draft_dir, "P[0-9]*.md"))):
        with open(p, encoding="utf-8") as fh:
            parts[part_key(p)] = (os.path.basename(p), norm(fh.read()))
    # section number -> Part, from the real headings ("## 20. …" lives in P3b), for hunks that name a section
    sec_part = {}
    for p in sorted(glob.glob(os.path.join(a.draft_dir, "P[0-9]*.md"))):
        with open(p, encoding="utf-8") as fh:
            for line in fh:
                mh = re.match(r"^##\s+(\d+)\.", line)
                if mh:
                    sec_part.setdefault(mh.group(1), part_key(p))
    sec_part.setdefault("0", "P0")
    files = sorted(f for f in glob.glob(os.path.join(a.review_dir, "R%d-*.md" % a.round))
                   if "-dispositions-" not in f and "reaudit" not in f)
    if not files:
        print("no review files", file=sys.stderr)
        return 1

    rows, bundles = [], {}
    for f in files:
        with open(f, encoding="utf-8") as fh:
            text = fh.read()
        items = split_items(text, a.round)
        if not items:
            rows.append((os.path.basename(f), "(no items parsed)", "UNMATCHED", "", ""))
            continue
        for ident, title, body in items:
            qs = quotes(body)
            hits = {}
            miss = 0
            for q in qs:
                found = [k for k, (_, t) in parts.items() if q in t]
                if not found:
                    miss += 1
                for k in found:
                    hits[k] = hits.get(k, 0) + 1
            for h in re.findall(r"^@@[^\n]*", body, re.M):
                for sn in re.findall(r"§(\d+)", h):
                    if sn in sec_part:
                        hits.setdefault(sec_part[sn], 0)
                if re.search(r"Appendix|\b[A-K]\.\d", h):
                    hits.setdefault("P9", 0)
            manual = dict(r.split("=", 1) for r in a.route)
            dest = sorted(hits) or (manual[ident].split(",") if ident in manual else ["UNMATCHED"])
            if hits and ident in manual:
                dest = sorted(set(dest) | set(manual[ident].split(",")))
            rows.append((ident, title, ",".join(dest),
                         " ".join(f"{k}:{v}" for k, v in sorted(hits.items())), f"{miss}/{len(qs)}"))
            stem = os.path.splitext(os.path.basename(f))[0]
            if any(x in stem for x in a.exclude):
                continue
            for k in dest:
                bundles.setdefault(k, []).append(f"<!-- from {os.path.basename(f)} -->\n{body}\n")

    out = ["# Review round %d routing" % a.round, "",
           "Generated by `planning/tools/route_review.py`. A quote is a `-` line in a diff fence; it is matched,",
           "whitespace-normalised, against the draft Parts. \"Unmatched\" counts quotes found in no Part.", "",
           "| Item | Title | Routed to | Quote hits | Unmatched |", "|---|---|---|---|---|"]
    for r in rows:
        out.append("| " + " | ".join(x.replace("|", "\\|") for x in r) + " |")
    tot = len(rows)
    um = sum(1 for r in rows if r[2] == "UNMATCHED")
    out += ["", f"{tot} items; {um} unmatched."]
    atomic_write(os.path.join(a.review_dir, "R%d_ROUTING%s.md" % (a.round, a.suffix)), "\n".join(out) + "\n")
    if a.no_bundles:
        print(f"{tot} items from {len(files)} files; {um} unmatched; routing table only")
        return 0
    bundles.setdefault("UNMATCHED", [])  # always rewritten, so a stale bundle from an earlier run cannot linger
    for k, items in bundles.items():
        atomic_write(os.path.join(a.review_dir, "R%d_bundle_%s%s.md" % (a.round, k, a.suffix)),
                     f"# Round {a.round} items routed to {k}\n\n" + "\n---\n\n".join(items))
    print(f"{tot} items from {len(files)} files; {um} unmatched; bundles: {', '.join(sorted(bundles))}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
