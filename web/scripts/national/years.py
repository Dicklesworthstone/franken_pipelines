"""Scores the fit on other years, none of which had any part in how the model or the fit is set.

    python3 -B web/scripts/national/years.py TWIN SOURCES [FOLDER]

Run it after fit.py. It builds the network of each year from that year's own accounts, reports and filings, scores it as `fit.py` does,
and puts the scores in facts.json. About four minutes.
"""
import json
import os
import sys

import numpy as np

import check
import facts
import filings
import fit
import gasnet
import pressures

YEARS = (2024, 2023, 2022)


def score(twin, sources, year):
    facts.YEAR = year
    n = gasnet.build(twin, sources)
    limit, *_ = pressures.limits(n.links, n.a, n.b, n.miles, n.inches, n.operator, sources)
    n.limit = np.where(limit, limit, pressures.USUAL)
    truth, _, lost = check.reported(twin, n.states.names, n.account)
    return fit.scores(fit.Built(n, truth, filings.read(sources, year), lost))


def main(twin, sources, folder):
    said = {}
    for year in YEARS:
        said[str(year)] = score(twin, sources, year)
        print(year, json.dumps(said[str(year)]), flush=True)
    with open(f"{folder}/facts.json") as f:
        body = json.load(f)
    body["checks"]["years"] = said
    with open(f"{folder}/facts.json", "w") as f:
        json.dump(body, f, separators=(",", ":"), ensure_ascii=False)


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2], sys.argv[3] if len(sys.argv) > 3 else os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../data/national"))
