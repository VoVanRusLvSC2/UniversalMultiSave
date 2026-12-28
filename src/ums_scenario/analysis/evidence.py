"""Expose the Rust build's script evidence to the compiler and QA tools."""
from ..native import map_core


def _snapshot(folder, report=None, role=""):
    files, external = map_core().script_snapshot(folder, report, role)
    return {"files": files, "externalIncludes": external}


def snapshot(folder):
    return _snapshot(folder)


def record(folder, role):
    return map_core().script_record(folder, role)


def verify(folder, report, role):
    return _snapshot(folder, report, role)
