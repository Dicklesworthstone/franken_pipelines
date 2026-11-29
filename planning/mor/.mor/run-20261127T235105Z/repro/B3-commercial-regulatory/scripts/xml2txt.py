# Convert eCFR versioner XML to plain text, one paragraph per line, with section headers.
# Usage: python3 -I xml2txt.py <src.xml> <dst.txt>
import sys, re, xml.etree.ElementTree as ET
src, dst = sys.argv[1], sys.argv[2]
tree = ET.parse(src)
out = []


def text_of(el):
    return re.sub(r'\s+', ' ', ''.join(el.itertext())).strip()


for el in tree.iter():
    if el.tag == 'DIV8':
        out.append('')
        out.append('=== ' + el.get('N', '') + ' ===')
    elif el.tag == 'HEAD':
        out.append('## ' + text_of(el))
    elif el.tag in ('P', 'FP', 'NOTE', 'EXTRACT', 'GPOTABLE'):
        out.append(text_of(el))
with open(dst, 'w') as f:
    f.write('\n'.join(out))
