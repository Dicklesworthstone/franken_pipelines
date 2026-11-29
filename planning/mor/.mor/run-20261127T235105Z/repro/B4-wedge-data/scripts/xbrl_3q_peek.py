"""Print gas-account facts and their context periods from a Form 3-Q XBRL instance (auditor-A4).
Usage: python3 -I xbrl_3q_peek.py <file.xbrl>
"""
import re, sys
t = open(sys.argv[1], encoding='utf-8', errors='replace').read()
ctx = {}
for m in re.finditer(r'<xbrli:context id="([^"]+)">(.*?)</xbrli:context>', t, flags=re.S):
    body = m.group(2)
    s = re.search(r'<xbrli:startDate>([^<]+)', body); e = re.search(r'<xbrli:endDate>([^<]+)', body)
    i = re.search(r'<xbrli:instant>([^<]+)', body)
    dims = re.findall(r'dimension="([^"]+)">([^<]+)<', body)
    ctx[m.group(1)] = ((s.group(1) if s else None), (e.group(1) if e else (i.group(1) if i else None)), dims)
for tag in ['QuantityOfNaturalGasReceivedByUtility', 'QuantityOfNaturalGasDeliveredByUtility',
            'GasAccountGasLossesAndGasUnaccountedForGasAccount', 'QuantityOfNaturalGasDeliveredByUtilityGasUsedForCompressorStationFuel']:
    for m in re.finditer(r'<ferc:%s\b[^>]*contextRef="([^"]+)"[^>]*>([^<]*)<' % tag, t):
        c = ctx.get(m.group(1))
        print(tag, c[0], c[1], c[2], m.group(2))
