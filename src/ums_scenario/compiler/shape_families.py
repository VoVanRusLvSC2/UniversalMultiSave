"""Independent verifier for the family argument order emitted by Rust."""
from ..native import core

MAX_CELLS = core.REGION_FAMILY_CAPACITY


def arguments(recipe):
    _, constructor, base, offset, _, end = recipe.split(":")
    circle = str(constructor == "RegionCircle").lower()
    return f"{base},{offset}+i0,{end},{circle}"
