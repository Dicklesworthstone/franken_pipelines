"""Replay the independent KA-SUB-12 oracle using the LP64 MPFR 4.2.2 C ABI.

Requires Python 3.11+, b3sum, and libmpfr. Pass --library for a non-default
library location. By default, validates the checked-in answers byte-for-byte.
"""

import argparse
import ctypes
import ctypes.util
import hashlib
import math
from pathlib import Path
import struct
import subprocess
import tomllib


HERE = Path(__file__).resolve().parent
RNDN, RNDU, RNDD = 0, 2, 3
OPS = (("exp", 1), ("log", 1), ("pow", 2), ("sin", 1), ("cos", 1),
       ("atan2", 2), ("cbrt", 1))


class Mpfr(ctypes.Structure):
    _fields_ = [
        ("precision", ctypes.c_long),
        ("sign", ctypes.c_int),
        ("exponent", ctypes.c_long),
        ("limbs", ctypes.c_void_p),
    ]


def replay(library, source, precision, version):
    if ctypes.sizeof(ctypes.c_long) != 8 or ctypes.sizeof(ctypes.c_void_p) != 8:
        raise ValueError("the replay requires the LP64 MPFR ABI")
    if struct.unpack_from("<8sII", source) != (b"FPLNKA12", 1, 10_000) or len(source) != 240_016:
        raise ValueError("unexpected KA-SUB-12 input layout")
    lib = ctypes.CDLL(library)
    pointer = ctypes.POINTER(Mpfr)
    ref = ctypes.byref
    lib.mpfr_get_version.restype = ctypes.c_char_p
    actual_version = lib.mpfr_get_version().decode("ascii")
    if actual_version != version:
        raise ValueError(f"MPFR version {actual_version} differs from pinned {version}")
    lib.mpfr_init2.argtypes = [pointer, ctypes.c_long]
    lib.mpfr_init2.restype = None
    lib.mpfr_clear.argtypes = [pointer]
    lib.mpfr_clear.restype = None
    lib.mpfr_set_d.argtypes = [pointer, ctypes.c_double, ctypes.c_int]
    lib.mpfr_get_d.argtypes = [pointer, ctypes.c_int]
    lib.mpfr_get_d.restype = ctypes.c_double
    operations = []
    for name, arity in OPS:
        operation = getattr(lib, f"mpfr_{name}")
        operation.argtypes = [pointer] * (arity + 1) + [ctypes.c_int]
        operations.append((operation, arity))

    a, b, lower, upper = values = tuple(Mpfr() for _ in range(4))
    for value in values:
        lib.mpfr_init2(ref(value), precision)
    answers = bytearray()
    try:
        for index, (opcode, padding, arg_a, arg_b) in enumerate(struct.iter_unpack("<B7sdd", source[16:])):
            if any(padding) or opcode >= len(operations):
                raise ValueError(f"invalid input record {index}")
            if lib.mpfr_set_d(ref(a), arg_a, RNDN) or lib.mpfr_set_d(ref(b), arg_b, RNDN):
                raise ValueError(f"inexact binary64 input conversion at {index}")
            operation, arity = operations[opcode]
            args = (ref(a), ref(b))[:arity]
            operation(ref(lower), *args, RNDD)
            operation(ref(upper), *args, RNDU)
            lo, hi = (lib.mpfr_get_d(ref(bound), RNDN) for bound in (lower, upper))
            # KA-SUB-12 encodes zero using the canonical positive-zero representation.
            lo_bits, hi_bits = (struct.pack("<d", v if v != 0.0 else 0.0) for v in (lo, hi))
            if not math.isfinite(lo) or lo_bits != hi_bits:
                raise ValueError(f"MPFR bounds failed to certify one finite binary64 result at index {index}")
            answers.extend(bytes(1) + lo_bits)
    finally:
        for value in values:
            lib.mpfr_clear(ref(value))
    return bytes(answers)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--library", default=ctypes.util.find_library("mpfr"))
    parser.add_argument("--write", type=Path, help="write to an explicitly named new file")
    args = parser.parse_args()
    if not args.library:
        parser.error("libmpfr was not found; pass --library")
    pins = tomllib.loads((HERE / "mpfr-oracle.toml").read_text())
    source = (HERE / "inputs.bin").read_bytes()
    if hashlib.sha256(source).hexdigest() != pins["inputs_sha256"]:
        raise ValueError("input SHA-256 mismatch")
    if (pins["lower_rounding"], pins["upper_rounding"], pins["binary64_rounding"]) != (
        "MPFR_RNDD", "MPFR_RNDU", "MPFR_RNDN",
    ):
        raise ValueError("unexpected oracle rounding modes")
    answers = replay(args.library, source, pins["precision_bits"], pins["mpfr_version"])
    sha256 = hashlib.sha256(answers).hexdigest()
    blake3 = "blake3:" + subprocess.check_output(["b3sum"], input=answers).split()[0].decode("ascii")
    if (blake3, sha256) != (pins["answers_blake3"], pins["answers_sha256"]):
        raise ValueError(f"independent answers disagree with their pins: {blake3}, sha256:{sha256}")
    if args.write is None:
        checked_in = (HERE / "mpfr-answers.bin").read_bytes()
        if checked_in != answers:
            raise ValueError("independent replay differs from the checked-in answers")
    else:
        with args.write.open("xb") as output:
            output.write(answers)
    print("MPFR {mpfr_version}, {precision_bits} bits, {lower_rounding}/{upper_rounding} bounds,"
          " binary64 {binary64_rounding}".format(**pins))
    print(f"10,000 certified answers, {len(answers)} bytes, {blake3}, sha256:{sha256}")


if __name__ == "__main__":
    main()
