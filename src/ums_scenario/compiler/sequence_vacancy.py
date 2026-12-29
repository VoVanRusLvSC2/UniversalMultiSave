"""Expose the same panel projection to callers inspecting archived workers."""
from ..frontend.recovery_ast import _analysis
from ..native import core


def project(workers):
    bodies = [(int(owner), body) for owner, body in workers.items()]
    return core.frame_vacancy(_analysis(), bodies, None)


def bind(workers, io):
    bodies = [(int(owner), row[1]) for owner, row in workers.items()]
    return core.frame_vacancy(_analysis(), bodies, io)[0]
