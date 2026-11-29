import sys, re, html
for p in sys.argv[1:]:
    s = open(p, encoding="utf-8").read()
    s = re.sub(r"<(P|HEAD|FP)[^>]*>", "\n", s)
    s = re.sub(r"<[^>]+>", "", s)
    s = html.unescape(s)
    s = re.sub(r"[ \t]+", " ", s)
    s = re.sub(r"\n\s*\n+", "\n", s)
    out = p[:-4] + ".txt"
    with open(out, "w", encoding="utf-8") as f:
        f.write(s.strip() + "\n")
    print(out)
