"""Generate a closed list of reference targets, independent of engine tags."""


from ..native import core


def checkpoint_ref(kind, value, keys, save, checks, key_line):
    stmt, guards = core.checkpoint_ref(kind, value, keys, save, key_line)
    checks.extend(guards)
    return stmt


def verified_callbacks(scripts, fixed, report, checks):
    """Validate every permanent library handle before changing any world data."""
    guards, verified = core.callback_guards(
        fixed, {key: value[0] for key, value in scripts.external_triggers.items()},
        scripts.session_modes, {key: list(ids) for key, ids in scripts.static_refs.items()
                                if ids and all(isinstance(item, str) for item in ids)},
    )
    checks.extend(guards)
    for i, line in enumerate(report):
        if line.startswith("Partial\ttrigger\t"):
            report[i] = verified.get(line.split("\t", 3)[2], line)
