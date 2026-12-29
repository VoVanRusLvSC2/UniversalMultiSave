"""Check the exact phase tokens in the delivered Galaxy script."""
from ..native import core


def verify(stream, ends, rows, *, packed=True):
    # The native verifier rebuilds delimiter pairs from the actual token stream.
    core.verify_image_cells(stream, list(rows), packed)
