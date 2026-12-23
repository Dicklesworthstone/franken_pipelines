#!/usr/bin/env python3
"""BD-061: capture the Federal Register documents data/fixtures/bd-061/search_plan.toml selects.

A lab-lane tool, outside every product closure. Keyless GETs only, to the two hosts the plan names, inside its
request budget. Every response body is written under OUT_DIR with its sha256, status, final URL and UTC time.

    python3 -I scripts/oracle_rm93_11_capture.py search OUT_DIR
    python3 -I scripts/oracle_rm93_11_capture.py pdf OUT_DIR DOC_NUMBER...

`search` runs the plan's queries, follows paging, then fetches each candidate's document JSON and full-text XML,
and any document the plan names that the queries did not return. `pdf` fetches the govinfo PDF of kept documents.
OUT_DIR must be new (search) or the directory a previous search wrote (pdf).
"""
import hashlib
import json
import os
import re
import sys
import time
import tomllib
import urllib.error
import urllib.parse
import urllib.request
from datetime import datetime, timezone

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PLAN = os.path.join(REPO, "data", "fixtures", "bd-061", "search_plan.toml")
HOSTS = {"www.federalregister.gov", "www.govinfo.gov"}
DOC = re.compile(r"^\d{4}-\d{5}$")
SEARCHES = 6
PER_DOCUMENT = 3


class Refused(Exception):
    pass


def now():
    return datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


class Session:
    def __init__(self, out, plan, manifest):
        self.out, self.plan, self.manifest = out, plan, manifest
        self.last = 0.0

    def get(self, url, path, kind):
        parts = urllib.parse.urlsplit(url)
        if parts.scheme != "https" or parts.hostname not in HOSTS:
            raise Refused(f"host not in the plan: {url}")
        wait = 1.1 - (time.monotonic() - self.last)
        if wait > 0:
            time.sleep(wait)
        req = urllib.request.Request(url, headers={"User-Agent": self.plan["access"]["user_agent"]})
        row = {"kind": kind, "url": url, "time": now()}
        try:
            with urllib.request.urlopen(req, timeout=60) as resp:
                body, row["status"], row["final_url"] = resp.read(), resp.status, resp.geturl()
                row["content_type"] = resp.headers.get("Content-Type")
        except urllib.error.HTTPError as err:
            body, row["status"], row["final_url"] = err.read(), err.code, url
            row["content_type"] = err.headers.get("Content-Type")
        self.last = time.monotonic()
        final = urllib.parse.urlsplit(row["final_url"])
        if final.scheme != "https" or final.hostname not in HOSTS:
            raise Refused(f"redirected off the plan's hosts: {row['final_url']}")
        if row["status"] in (401, 403) or re.search(rb"(?i)api[_-]?key", body[:2000]) and row["status"] != 200:
            row["access_control_present"] = True
        full = os.path.join(self.out, path)
        os.makedirs(os.path.dirname(full), exist_ok=True)
        with open(full, "xb") as fh:
            fh.write(body)
        row.update(path=path, bytes=len(body), sha256=hashlib.sha256(body).hexdigest())
        self.manifest["requests"].append(row)
        return row, body


def doc_paths(number):
    if not DOC.match(number):
        raise Refused(f"not a document number: {number!r}")
    return f"documents/{number}.json", f"documents/{number}.xml", f"documents/{number}.pdf"


def search(out):
    plan_bytes = open(PLAN, "rb").read()
    plan = tomllib.loads(plan_bytes.decode())
    os.makedirs(out)
    manifest = {"plan": os.path.relpath(PLAN, REPO), "plan_sha256": hashlib.sha256(plan_bytes).hexdigest(),
                "requests": [], "candidates": {}, "named_not_returned": []}
    s = Session(out, plan, manifest)
    searches = 0
    for q in plan["query"]:
        url, page = q["url"], 1
        while url:
            if searches == SEARCHES:
                raise Refused("search budget spent")
            searches += 1
            row, body = s.get(url, f"queries/{q['id']}-p{page}.json", "search")
            row["query"] = q["id"]
            if row["status"] != 200:
                break
            data = json.loads(body)
            for r in data.get("results") or []:
                manifest["candidates"].setdefault(r["document_number"], {"queries": []})["queries"].append(q["id"])
            url, page = data.get("next_page_url"), page + 1
    for number in plan["completeness"]["named"]:
        if number not in manifest["candidates"]:
            manifest["named_not_returned"].append(number)
            manifest["candidates"][number] = {"queries": [], "named_not_returned": True}
    for number in sorted(manifest["candidates"]):
        jpath, xpath, _ = doc_paths(number)
        row, body = s.get(f"https://www.federalregister.gov/api/v1/documents/{number}.json", jpath, "document_json")
        if row["status"] != 200:
            continue
        doc = json.loads(body)
        if doc.get("document_number") != number:
            raise Refused(f"{number}: the API returned {doc.get('document_number')}")
        manifest["candidates"][number]["full_text_xml_url"] = doc.get("full_text_xml_url")
        manifest["candidates"][number]["pdf_url"] = doc.get("pdf_url")
        if doc.get("full_text_xml_url"):
            s.get(doc["full_text_xml_url"], xpath, "full_text_xml")
    write(out, manifest)
    print(f"{searches} searches, {len(manifest['candidates'])} candidates, {len(manifest['requests'])} requests,"
          f" named not returned: {manifest['named_not_returned']}")
    return 0


def pdf(out, numbers):
    plan = tomllib.loads(open(PLAN, "rb").read().decode())
    manifest = json.load(open(os.path.join(out, "manifest.json")))
    s = Session(out, plan, manifest)
    for number in numbers:
        _, _, ppath = doc_paths(number)
        c = manifest["candidates"].get(number)
        if c is None or not c.get("pdf_url"):
            raise Refused(f"{number} is not a candidate with a PDF")
        used = sum(1 for r in manifest["requests"] if r.get("path", "").startswith(f"documents/{number}."))
        if used >= PER_DOCUMENT:
            raise Refused(f"{number}: per-document budget spent")
        s.get(c["pdf_url"], ppath, "pdf")
    write(out, manifest)
    return 0


def write(out, manifest):
    path = os.path.join(out, "manifest.json")
    tmp = path + ".tmp"
    with open(tmp, "w") as fh:
        json.dump(manifest, fh, indent=1, sort_keys=True)
        fh.write("\n")
    os.replace(tmp, path)


if __name__ == "__main__":
    try:
        if len(sys.argv) == 3 and sys.argv[1] == "search":
            sys.exit(search(sys.argv[2]))
        if len(sys.argv) >= 4 and sys.argv[1] == "pdf":
            sys.exit(pdf(sys.argv[2], sys.argv[3:]))
        print(__doc__, file=sys.stderr)
        sys.exit(2)
    except Refused as why:
        print(f"refused: {why}", file=sys.stderr)
        sys.exit(1)
