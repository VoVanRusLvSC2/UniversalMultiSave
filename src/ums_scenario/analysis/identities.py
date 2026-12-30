"""Feed resolved Recovery literal sites to the native project identity registry."""
from ..frontend.recovery_ast import _analysis
from ..native import core
from ..templates import galaxy


def declared_banks(folder):
    names, _ = core.project_references([], folder)
    return set(names)


def identities(sources, folder, *, state=None):
    banks, doodads, *placed = core.identity_manifest(_analysis(), sources, folder)
    if state is not None:
        (state.region_ids, state.region_names, state.point_ids,
         state.unit_ids, state.motion_ids) = map(tuple, placed)
    return {kind: keys for kind, keys in (("bank", banks), ("doodad", doodads)) if keys}


def definition(kind, keys):
    template = {"bank": "BankReference", "doodad": "DoodadReference"}[kind]
    return core.reference_definition(galaxy(template), kind, list(map(str, keys)))
