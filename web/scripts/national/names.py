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
    "EL PASO TEXAS": "ENTERPRISE PRODUCTS",  # GulfTerra's Texas system, Enterprise's since 2004, whose stations stand along it
    "HOUSTON": "ENERGY TRANSFER",
    "OASIS": "ENERGY TRANSFER",
    "CROSSTEX TEXAS": "ENLINK PROCESSING SERVICES",
    "LOUISIANA INTRASTATE": "ENLINK PROCESSING SERVICES",
    "EQUITRANS": "EQT MIDSTREAM",
    "PAIUTE": "GREAT BASIN",
    "GULFSTREAM": "GULFSTREAM MANAGEMENT SERVICES",
    "MICHIGAN STORAGE": "CONSUMERS ENERGY",
    "KINETICA": "KINETICA ENERGY EXPRESS",
    # Only the station file has these. Their stations stand on the lines of the company they lead to.
    "CENTERPOINT ENERGY": "ENABLE",
    "CENTERPOINT ENERGY MISSISSIPPI RIVER": "ENABLE MISSISSIPPI RIVER",
    "DOMINION ENERGY QUESTAR": "MOUNTAINWEST",
    "DOMINION ENERGY OVERTHRUST": "OVERTHRUST",
    "QUESTAR OVERTHRUST": "OVERTHRUST",
    "IPOC AS AGENT IROQUOIS": "IROQUOIS",
    "NORTH WESTERN ENERGY": "NORTHWESTERN",
    "MARITIMES NORTHEAST US": "MARITIMES NORTHEAST",
    "COVE POINT": "DOMINION COVE POINT LNG",
    "DESTIN OFFSHORE": "DESTIN",
    "MISSISSIPPI CANYON GATHERING": "MISSISSIPPI CANYON",
    # Misspelled in one source.
    "MOHAVE": "MOJAVE",
    "OZARK TRANMISSION": "OZARK",
    "MILLENIUM": "MILLENNIUM",
}

# A gas line on the map → the company whose PHMSA report has its pipe, because one owner files for both. The filer reports
# enough pipe in every state the line runs through.
FILED_BY = {
    "ACADIAN HAYNESVILLE": "ACADIAN",
    "BISON": "TRANSCANADA NORTHERN BORDER",  # 127, 97 and 78 miles of 30-inch in ND, MT and WY, where Bison runs 122, 94 and 76
    "CHEYENNE PLAINS": "COLORADO INTERSTATE",  # 191 miles of 36-inch in Kansas, where Cheyenne Plains runs 187
    "GRASSLANDS": "WBI ENERGY",
    "GULF XPRESS": "COLUMBIA GULF",
    "LOST CREEK GATHERING HEADER": "LOST CREEK GATHERING",
    "OVERTHRUST": "MOUNTAINWEST",
    "PNGTS MARITIMES NORTHEAST": "MARITIMES NORTHEAST",  # 30-inch in MA, NH and ME, where only the line they share is that big
    "SOUTH GEORGIA": "SOUTHERN",
    "WEST TEXAS": "WEST TEXAS UTILITY",
    "WYOMING INTERSTATE": "COLORADO INTERSTATE",  # 106 miles in Utah, where Colorado Interstate has no line of its own
}

# Words that aren't written as a capital and small letters.
WRITTEN = {
    w.upper(): w
    for w in (
        "ANR BCE BP CEP CHS CITGO DCP DTE DTM EPIC EQT ETC HPH II III IPOC KO KY LA LCRA LLC LNG LOOP LP MARS MBR ME MIGC MPLX NEXUS NFCDA NGL NGO O&G ONEOK PNGTS SCOOP SDO SEMCO SG TC TPL TX UGI UNEV URSA US USA UTOS VM WBI WFS WSP WV WWM XTO "
        "AlaTenn CenterPoint EnLink ExxonMobil LaSalle MarkWest MidAmerican MountainWest NorthWestern NuStar SemGas SoCalGas TransCanada TransColorado TransMontaigne TransOk "
        "of and as"
    ).split()
}
# Phrases the source runs together, cuts short or adds a note to.
MENDED = [
    (r"\bCOLONIALPIPELINE\b", "Colonial Pipeline"),
    (r"\bTrans Pecos\b", "Trans-Pecos"),
    (r"\s*\(Sold to[^)]*\)", ""),
    (r"\s*\((KMI|CVGS)\)", ""),
    (r"^.*,? DBA ", ""),
    (r"\bTrans\b(?!-| Québec)", "Transmission"),
    (r"\bPL\b|\bP L\b", "Pipeline"),
]
FORM = re.compile(r"(,?\s+(L\.?L\.?C\.?|L\.?P\.?|G\.P\.|L\.?T\.?D\.?|INC\.?|CORPORATION|COMPANY))+$", re.I)


def spoken(name, short=False):
    """A company's name as a person would write it, from a source that may have it in capitals. `short` leaves off the legal form."""
    name = " ".join((name or "").split())
    shout = name.isupper()
    for pattern, said in MENDED:
        name = re.sub(pattern, said, name, flags=re.I if said == "Colonial Pipeline" else 0)
    if short:
        name = FORM.sub("", name)

    def word(m):
        w = m.group()
        if w[0].isdigit():
            return w
        if w.upper() in WRITTEN and (w.isupper() or w.capitalize() == w):
            return WRITTEN[w.upper()]
        return w.capitalize() if shout or (w.isupper() and len(w) > 4) else w

    name = re.sub(r"[A-Za-z0-9][A-Za-z0-9&]*(?:'[A-Za-z]+)?", word, name)
    return name[:1].upper() + name[1:]


# A company that sold lines the map still has under its name → the last year it reported them, and who has reported them since.
# Pipe keeps its size when it changes hands. The buyer's miles rose by what was sold the year after, in each state. Only MPLX
# is less sure: its first report is for 2022, with 546 miles in NM, where Western Refining had 621.
SOLD = {
    ("crude", "BUTTE"): (2021, "BRIDGER"),
    ("crude", "CENTURION"): (2024, "ENERGY TRANSFER"),
    ("crude", "EPIC CONSOLIDATED OPERATIONS"): (2024, "PLAINS"),
    ("crude", "PHILLIPS 66"): (2022, "ENBRIDGE"),  # Gray Oak: 495 miles of 30-inch in TX. It kept the rest
    ("crude", "WESTERN REFINING"): (2017, "MPLX"),
    ("products", "BELLE FOURCHE"): (2021, "BRIDGER"),
    ("products", "WEST SHORE"): (2023, "BUCKEYE DEVELOPMENT LOGISTICS"),
    ("hgl", "EPIC CONSOLIDATED OPERATIONS"): (2024, "PHILLIPS 66"),
}

# A liquids line on the map → the companies that report its pipe to PHMSA. The map names the parent, PHMSA the operator. A key
# with a layer holds for that product only. Each match agrees with the miles drawn, state by state.
FAMILY = {
    ("crude", "ENERGY TRANSFER"): ["DAPL ETCO OPERATIONS MANAGEMENT", "BAYOU BRIDGE"],  # Dakota Access: 360 miles in ND, both ways
    ("crude", "SUNOCO"): ["ENERGY TRANSFER", "MID VALLEY", "WEST TEXAS GULF"],
    ("crude", "ENBRIDGE"): ["ENBRIDGE", "ENBRIDGE ENERGY", "NORTH DAKOTA", "CCPS", "KIANTONE", "ILLINOIS EXTENSION", "MUSTANG"],
    ("crude", "PLAINS ALL AMERICAN"): ["PLAINS", "PLAINS MARKETING", "PLAINS MIDCON", "PACIFIC", "PLAINS MARKETING CA"],
    ("crude", "SHELL"): ["SHELL", "MARATHON"],  # Capline: 289 miles of 40-inch in MS, where the map has 283
    ("crude", "KINDER MORGAN"): ["HILAND EXPRESS"],  # 267 miles in MT and 245 in WY, where the map has 242 and 233
    ("crude", "CHS ENERGY"): ["JAYHAWK", "FRONT RANGE"],
    ("crude", "WESTERN"): ["WHITE CLIFFS"],  # 527 miles, both ways
    ("crude", "EXXONMOBIL WEST COAST"): ["TORRANCE VALLEY"],  # 181 miles in CA, where the map has 179
    ("products", "ENBRIDGE"): ["ENBRIDGE", "OLYMPIC"],
    ("products", "PLAINS ALL AMERICAN"): ["MAGELLAN"],
    ("products", "CHEVRON"): ["MARATHON"],  # its northwest lines, in ID, OR, WA and UT
    ("hgl", "KINDER MORGAN"): ["PEMBINA COCHIN", "KINDER MORGAN UTOPIA"],
    ("hgl", "TARGA RESOURCES"): ["TARGA DOWNSTREAM"],
    ("hgl", "ENTERPRISE PRODUCTS"): ["ENTERPRISE PRODUCTS", "DIXIE"],
    ("hgl", "ONEOK"): ["ONEOK NGL", "WILLIAMS FIELD SERVICES"],
    ("hgl", "WILLIAMS"): ["WILLIAMS FIELD SERVICES", "BOARDWALK ETHANE"],
    "BP": ["BP", "AMOCO OIL"],
    "EPIC": ["EPIC CONSOLIDATED OPERATIONS"],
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


# First words that many companies share. Two names that begin with one of these are alike only if the next word is the same too.
COMMON = set("TEXAS GULF NORTHERN SOUTHERN EASTERN WESTERN WEST EAST SOUTH NORTH SOUTHWEST CENTRAL EL LONE BIG RED NATURAL AMERICA AMERICAN UNITED".split())


def parts(name):
    """The words that tell a company from others, in order."""
    return [w for w in re.sub(r"[^A-Z0-9 ]", " ", key(name)).split() if w]


def alike(a, b):
    """Whether two companies' names begin alike: "NuStar Energy" and "NuStar Logistics", but not "Texas Eastern" and "Texas"."""
    a, b = parts(a), parts(b)
    n = 2 if a and a[0] in COMMON else 1
    return bool(a) and (a == b or len(b) >= n and a[:n] == b[:n])
