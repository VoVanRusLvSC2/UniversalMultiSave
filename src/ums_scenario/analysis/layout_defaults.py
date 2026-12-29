"""Pass descriptor proofs to Recovery for a separate script isolation check."""
import json

from ..frontend.recovery_ast import _query, _parser_input
from ..native import core


def documents(roots, read_member):
    result = []
    remaining = 16_777_216
    for root in roots:
        index = read_member(root, r"Base.SC2Data\UI\Layout\DescIndex.SC2Layout")
        if not index:
            continue
        members = core.library_descriptors(index)
        if len(result) + len(members) > 256:
            raise ValueError("Too many UI descriptors")
        for stem, path in members:
            content = read_member(root, path)
            remaining -= len(content.encode("utf-8"))
            if not content or remaining < 0:
                raise ValueError(f"Missing descriptor or UI analysis limit reached at {path}")
            result.append((stem, content))
    return result


def routes(layouts, docs):
    hooks = [(field, [(bool(axes), kind, path) for axes, kind, path in items])
             for field, items in layouts.items()]
    return core.library_layouts(hooks, docs)


def isolated(candidates, sources):
    if not candidates:
        return {}
    source = _parser_input("\n".join(sources))
    found = json.loads(_query("umsPassiveLayouts", source, json.dumps(candidates)))
    requests = dict(candidates)
    return {key: requests[key] for key in found}
