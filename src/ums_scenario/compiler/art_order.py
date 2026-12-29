"""Pass the host's address resolver to the native draw-order emitter."""
from .ui_candidates import Origin, slots as candidate_slots
from ..native import core
from ..presentation import binding_key


def history(paths, *, families=False):
    return core.art_history(len(paths), families)


def members(paths, key_for, constructors):
    return [(path, key_for(path, "Dialog"), constructors[path] if constructors else None)
            for path in paths]


def order(paths, *, families=False, key_for=binding_key, constructors=None):
    return core.art_dispatch(members(paths, key_for, constructors), families)


def certify(report, paths):
    pending = candidate_slots(report, Origin.BUILDER)
    for i, change in core.art_certify(pending, set(paths)):
        report[i] = change
