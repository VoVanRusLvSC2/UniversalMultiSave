"""Connect the host tree cache and committed worker slots to native UI analysis."""
from ..frontend.recovery_ast import tree_analysis
from ..native import core


class FrameControls:
    @staticmethod
    def from_sources(sources):
        return core.FrameControls.collect(list(sources), tree_analysis())


class FrameBindings(dict):
    """Retain the per-owner control evidence until the final worker set is known."""

    def __init__(self):
        super().__init__()
        self.steps = {}

    def record_steps(self, owner, steps):
        self.steps[owner] = {field: tuple(live) for field, live in steps.items()}
