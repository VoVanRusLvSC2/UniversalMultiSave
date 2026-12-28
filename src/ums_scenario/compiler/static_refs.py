"""Generate a closed list of reference targets, independent of engine tags."""


from ..native import core


def checkpoint_ref(kind, value, keys, save, checks, key_line):
    stmt, guards = core.checkpoint_ref(kind, value, keys, save, key_line)
    checks.extend(guards)
    return stmt


def verified_callbacks(scripts, fixed, report, checks):
    """Validate every permanent library handle before changing any world data."""
    proven = {name: callback for name, callback in fixed.items()
              if scripts.external_triggers.get(name, [None])[0] == callback}
    for key, callback in sorted(proven.items()):
        mode = scripts.session_modes.get(key)
        condition = f'{key}==null || TriggerGetFunction({key})!="{callback}"'
        if mode:
            condition = f"{mode} && ({condition})"
        checks.append(
            f'    if ({condition}) {{ '
            f'DataTableSetString(true,"UMS.Block","Incompatible library trigger {key}"); return false; }}')
    # Only an emitted and checked owner makes its alias restorable.
    for i, line in enumerate(report):
        if not line.startswith("Partial\ttrigger\t"):
            continue
        key = line.split("\t", 3)[2]
        targets = scripts.static_refs.get(key)
        if targets and proven.keys() >= set(targets):
            report[i] = (f"Supported\ttrigger\t{key}\tNullable callback reference with "
                         f"{len(targets)} startup owners checked before load and after rebinding")


def mode_guard(stmt, predicate, action, checks, key_line):
    """Record both lifetime states and never probe a handle retired at startup."""
    if action == "Save":
        checks.extend([key_line,"        mask=UMS_LoadInt(k);",
            f'    if (({predicate} && UMS_LoadInt(k)!=2) || (!({predicate}) && UMS_LoadInt(k)!=1)) {{ '
            'DataTableSetString(true,"UMS.Block","Different trigger environment "+k); return false; }'])
        return (f'if ({predicate}) {{ {stmt} UMS_SaveInt(k,2); }} '
                'else { UMS_SaveInt(k,1); }')
    return f'if ({predicate}) {{ {stmt} }}'
