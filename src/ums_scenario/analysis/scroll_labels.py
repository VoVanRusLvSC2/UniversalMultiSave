"""Map-owned scrolling text is committed only after worker and UI planning."""
from ..frontend.recovery_ast import _analysis, index
from ..native import core


def publish_scroll_labels(source, libraries, bindings=None):
    text, claims = _analysis().publish_labels(source, list(libraries), bindings is not None, index)
    if bindings is not None:
        bindings.update(claims)
    return text


committed_labels = core.committed_labels
