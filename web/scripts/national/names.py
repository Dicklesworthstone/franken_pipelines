"""Matches the names that EIA's map, PHMSA's reports, EIA's capacity table and the station file give the same operator.

Each source spells an operator its own way: "Transcontinental Gas PL" on the map is "TRANSCONTINENTAL GAS PIPE LINE COMPANY"
to PHMSA and "Transcontinental Gas P L Co" in the capacity table. `key` reduces a name to the words that identify it, and two
names match when their keys are equal. RENAMED holds the pairs the words alone can't settle: companies that changed name or
owner after one of the sources was drawn. A pair stays in only while both sides report pipe in a common state.
"""
import re

EXPAND = [
    (r"\bP\s*L\b|\bPIPE\s*LINES?\b|\bPIPELINES\b|\bPIPELINECO\b", "PIPELINE"),
    (r"\bTRANS\b|\bTRANSM\b|\bTRANSMISS\w*\b|\bTRANSPORTATION\b|\bTRANSPORT\b", "TRANSMISSION"),
    (r"\bNAT\b", "NATURAL"),
    (r"\bAM\b", "AMERICA"),
    (r"\bDISTR?\b", "DISTRIBUTION"),
    (r"\bN\.?\s?Y\.?\b", "NEW YORK"),
    (r"\bNM\b", "NEW MEXICO"),
    (r"COLONIALPIPELINE", "COLONIAL PIPELINE"),
]
# Words that say what kind of company it is, not which one.
PLAIN = set("THE A OF AND CO COMPANY CORP CORPORATION INC INCORPORATED LLC LP LTD LIMITED LIMIT PARTNERS PARTNERSHIP LLP GP HOLDINGS HOLDING OPERATING GROUP SYSTEM SYSTEMS SYS NATURAL GAS PIPELINE TRANSMISSION L P C DIVISION DIV".split())

# Key as an older source has it → key of the same business now.
RENAMED = {
    "DOMINION": "EASTERN STORAGE",  # Dominion Transmission, now Eastern Gas Transmission and Storage
    "ENOGEX": "ENABLE OKLAHOMA INTRASTATE",
    "TRANSOK": "ENABLE OKLAHOMA INTRASTATE",
    "MISSISSIPPI RIVER": "ENABLE MISSISSIPPI RIVER",
    "CALIFORNIA": "PACIFIC ELECTRIC",  # California Gas Transmission was PG&E's pipeline business
    "NORTHWESTERN ENERGY": "NORTHWESTERN",
    "MICHCON": "DTE",
    "QUESTAR": "MOUNTAINWEST",
    "SOUTH CAROLINA": "CAROLINA",
    "DOMINION CAROLINA": "CAROLINA",
    "EAST OHIO": "ENBRIDGE OHIO",
    "PUBLIC SERVICE NEW MEXICO": "NEW MEXICO",
    "PUBLIC SERVICE NC": "ENBRIDGE NORTH CAROLINA",
    "KN INTERSTATE": "TALLGRASS INTERSTATE",
    "WILLISTON BASIN INTERSTATE": "WBI ENERGY",
    "EL PASO TEXAS": "KINDER MORGAN TEJAS",
    "HOUSTON": "ENERGY TRANSFER",
    "OASIS": "ENERGY TRANSFER",
    "CROSSTEX TEXAS": "ENLINK PROCESSING SERVICES",
    "LOUISIANA INTRASTATE": "ENLINK PROCESSING SERVICES",
    "EQUITRANS": "EQT MIDSTREAM",
    "PAIUTE": "GREAT BASIN",
    "GULFSTREAM": "GULFSTREAM MANAGEMENT SERVICES",
    "MICHIGAN STORAGE": "CONSUMERS ENERGY",
    "KINETICA": "KINETICA ENERGY EXPRESS",
}

# A liquids line on the map → the companies that report its pipe to PHMSA. The map names the parent, PHMSA the operator.
FAMILY = {
    "PLAINS ALL AMERICAN": ["PLAINS", "PLAINS MARKETING", "PLAINS MIDCON"],
    "TRANSCANADA": ["SOUTH BOW INFRASTRUCTURE OPERATIONS"],
    "SPECTRA ENERGY": ["EXPRESS"],
    "MAGELLAN MIDSTREAM": ["MAGELLAN", "MAGELLAN CRUDE OIL"],
    "KOCH": ["FLINT HILLS RESOURCES LC"],
    "FLINT HILLS RESOURCES": ["FLINT HILLS RESOURCES LC"],
    "ENBRIDGE": ["ENBRIDGE", "ENBRIDGE ENERGY", "NORTH DAKOTA", "CCPS"],
    "CHS ENERGY": ["CENEX", "JAYHAWK"],
    "TALLGRASS ENERGY": ["TALLGRASS PONY EXPRESS"],
    "ALYESKA": ["ALYESKA SERVICE"],
    "TRUE OIL": ["BRIDGER"],
    "BUTTE": ["BRIDGER"],
    "BELLE FOURCHE": ["BRIDGER"],
    "NUSTAR ENERGY": ["NUSTAR", "NUSTAR LOGISTICS"],
    "WESTERN": ["WESTERN MIDSTREAM"],
    "KINDER MORGAN": ["SFPP", "CALNEV", "CENTRAL FLORIDA", "PRODUCTS", "KINDER MORGAN WINK", "KINDER MORGAN CRUDE CONDENSATE", "KINDER MORGAN UTOPIA", "PEMBINA COCHIN"],
    "BUCKEYE": ["BUCKEYE", "BUCKEYE DEVELOPMENT LOGISTICS"],
    "ONEOK": ["ONEOK NGL"],
    "SUNOCO LOGISTICS": ["SUNOCO"],
    "SHELL MIDSTREAM": ["SHELL"],
    "ENTERPRISE": ["ENTERPRISE PRODUCTS"],
    "ENTERPRISE PRODUCTS": ["ENTERPRISE PRODUCTS", "ENTERPRISE CRUDE"],
    "GENESIS ENERGY": ["GENESIS USA", "GENESIS TEXAS", "GENESIS ALABAMA"],
    "VANTAGE": ["VANTAGE US"],
    "WILLIAMS": ["WILLIAMS FIELD SERVICES"],
    "ENLINK MIDSTREAM": ["ENLINK PROCESSING SERVICES", "ENLINK MIDSTREAM SERVICES"],
    "MARKWEST LIBERTY": ["MPLX"],
}


def words(name):
    """The words that identify a company, before any change of name is applied."""
    s = re.sub(r"\(.*?\)", " ", (name or "").upper())
    s = re.sub(r"\b([A-Z])\.\s*([A-Z])\.(?:\s*([A-Z])\.)?", lambda m: "".join(g for g in m.groups() if g), s)
    s = " ".join(re.sub(r"[^A-Z0-9 ]+", " ", s).split())
    for pattern, word in EXPAND:
        s = re.sub(pattern, word, s)
    left = [w for w in s.split() if w not in PLAIN]
    # Three companies are called little but "Northwest". Only the plain words tell them apart.
    if left == ["NORTHWEST"]:
        return "GAS TRANSMISSION NORTHWEST" if "TRANSMISSION NORTHWEST" in s else "NORTHWEST PIPELINE" if "PIPELINE" in s else "NORTHWEST NATURAL"
    return " ".join(left)


def key(name):
    k = words(name)
    return RENAMED.get(k, k)
