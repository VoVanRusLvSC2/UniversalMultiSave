"""Adapt linked Recovery projects to the native consequence graph."""
import json

from ..native import core

PROPERTIES = core.ACTION_PROPERTIES


def evidence(name, effect, parsed, resolved):
    return json.loads(core.action_evidence(name, effect, parsed, resolved))


def dependency_graph(project, trees, catalog):
    sources = [
        (path, project[path], list(map(tuple, tree["functions"])), list(map(tuple, tree["nodes"])),
         # Recovery can infer a type for a synthetic token with no node index.
         # Only real node offsets can own a read, write or function reference.
         {i: kind for i, kind in tree.get("semantic", {}).get("types", ()) if i is not None},
         json.dumps(tree["triggers"]), json.dumps(tree["errors"]))
        for path, tree in trees.items()
    ]
    effects = {k: v.get("effect", "Unclassified") for k, v in catalog.items() if v}
    return json.loads(core.consequence_graph(sources, effects))
