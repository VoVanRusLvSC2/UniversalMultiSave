"""Expose the compiler's surviving helper diagnostics for standalone audits."""
from ..frontend.recovery_ast import tree_analysis
from ..native import core


def helper_waits(source, patches, converted, includes=()):
    yield from core.residual_waits(
        tree_analysis(), source, list(includes),
        [(a, b) for a, b, _ in patches], set(converted),
    )
