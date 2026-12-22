"""Locate the running Cargo test independently of the probe environment."""
import os
from pathlib import Path
import re
import sys


def executable():
    # The shell wrapper execs Python. Never use argv or an environment
    # variable as a fallback if the kernel cannot identify its parent.
    pid = os.getppid()
    if sys.platform == "darwin":
        import ctypes

        libproc = ctypes.CDLL("/usr/lib/libproc.dylib", use_errno=True)
        lookup = libproc.proc_pidpath
        lookup.argtypes = (ctypes.c_int, ctypes.c_void_p, ctypes.c_uint32)
        lookup.restype = ctypes.c_int
        buf = ctypes.create_string_buffer(4096)  # PROC_PIDPATHINFO_MAXSIZE
        size = lookup(pid, buf, len(buf))
        if size <= 0:
            err = ctypes.get_errno()
            raise OSError(err, os.strerror(err), f"proc_pidpath({pid})")
        if size != len(buf.value) or size >= len(buf) - 1:
            raise ValueError("incomplete parent executable path")
        path = Path(os.fsdecode(buf.value))
    elif sys.platform.startswith("linux"):
        path = Path(f"/proc/{pid}/exe")
    else:
        raise ValueError(f"unsupported Cargo parent lookup on {sys.platform}")
    resolved = path.resolve(strict=True)
    if pid != os.getppid() or not resolved.is_file():
        raise ValueError("lost Cargo parent")
    return resolved


def profile_dir(path):
    """The profile folder of a compiled Cargo test, or None if Cargo did not put the file there.

    Cargo writes <profile>/deps/<test>-<hash>, or with a build folder per unit
    <profile>/build/<package>/<hash>/out/<test>-<hash>, where both hashes are the same.
    """
    folder = Path(path).parent
    if folder.name == "deps":
        return folder.parent
    unit = folder.parent
    build = unit.parent.parent
    if (folder.name == "out" and build.name == "build" and re.fullmatch(r"[0-9a-f]{16}", unit.name)
            and Path(path).stem.endswith("-" + unit.name)):
        return build.parent
    return None
