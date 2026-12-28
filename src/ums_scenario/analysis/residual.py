"""Project Recovery references into the native reachability check."""

from ..frontend.recovery_ast import index
from ..native import core


def helper_waits(source, patches, converted, includes=()):
    tree = index(source)
    functions = [name for _, _, name in tree["functions"]]
    if not any(name.startswith("gf_") for name in functions):
        return
    references = set(tree["helperRefs"])
    incomplete = bool(tree["errors"])
    for code in includes:
        external = index(code)
        incomplete |= bool(external["errors"])
        references.update(external["helperRefs"])
        references.update(target for _, _, _, target, _ in external["calls"])
    yield from core.residual_waits(
        functions, [(a, b, owner, name) for a, b, owner, name, _ in tree["calls"]],
        references, incomplete, [(a, b) for a, b, _ in patches], set(converted),
    )
