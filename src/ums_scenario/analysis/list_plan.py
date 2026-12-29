"""List constructors and their localized row journals share one cursor proof."""
from ..native import core


def list_prefixes(tree, candidates, outside):
    """Remove only proven row writes from the replay view, never from map logic."""
    return core.list_prefixes(tree.get("widgets") or {}, candidates, outside)
