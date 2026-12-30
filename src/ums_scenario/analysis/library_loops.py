"""Adapt proven native loop plans to the editor's mutable owner index."""

from collections import Counter
from dataclasses import dataclass

from ..frontend.recovery_ast import _analysis, tree_analysis
from ..native import core
from .call_graph import current_effects


@dataclass
class LibraryLoop:
    candidate: tuple
    clocks: tuple
    owner: int = 0

    @property
    def uses(self):
        return Counter(TriggerExecute=self.candidate[3], TriggerStop=self.candidate[4])


def candidates(files, source, proven, callbacks, risks):
    plans = core.library_candidates(
        tree_analysis(), _analysis(), current_effects(), "\n".join(files.values()), source,
        [(handle, callback, events) for handle, (callback, events) in proven.items()],
        callbacks, risks,
    )
    return unpack(plans)


def unpack(plans):
    return {h: LibraryLoop(candidate, tuple(clocks)) for h, (candidate, clocks) in plans.items()}
