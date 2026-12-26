"""Generate a closed list of reference targets, independent of engine tags."""


def checkpoint_ref(kind, value, keys, save, checks, key_line):
    targets = [f"RegionFromId({i})" for i in keys] if kind=="region" else keys
    if save:
        code = [f"if ({value}==null) {{ UMS_SaveInt(k,1); }}"]
        for n,target in enumerate(targets,2):
            code.append(f"else if ({value}=={target}) {{ UMS_SaveInt(k,{n}); }}")
        code.append(f'else {{ DataTableSetString(true,"UMS.Block","Unexpected {kind} target {value}"); return; }}')
        checks.extend([key_line,"        mask=UMS_LoadInt(k);",
            f'        if (mask<1 || mask>{len(keys)+1}) {{ DataTableSetString(true,"UMS.Block","Invalid {kind} target {value}"); return false; }}'])
        if kind=="region":
            # Validate just the saved target. A null reference has no point
            # record, while an attached or offset region always has one.
            checks.append(
                '        if (mask>1 && libA55E0401_gf_GuiGet("P"+k+"Area")=="") '
                '{ DataTableSetString(true,"UMS.Block","Missing region coordinates "+k); return false; }')
            for n,target in enumerate(targets,2):
                checks.append(
                    f'        if (mask=={n} && {target}==null) {{ '
                    f'DataTableSetString(true,"UMS.Block","Missing placed region {keys[n-2]} for {value}"); return false; }}')
    else:
        code = [f"mask=UMS_LoadInt(k); if (mask==1) {{ {value}=null; }}"]
        for n,target in enumerate(targets,2):
            code.append(f"else if (mask=={n}) {{ {value}={target}; }}")
        if kind=="region":
            for n,target in enumerate(targets,2):
                code.append(f'if (mask=={n} && ({value}==null || {value}!={target})) {{ DataTableSetString(true,"UMS.VerifyError","Invalid region alias {value}"); return; }}')
        if kind=="trigger":
            for n, target in enumerate(targets, 2):
                code.append(f'if (mask=={n} && ({value}==null || {value}!={target})) {{ DataTableSetString(true,"UMS.VerifyError","Invalid trigger alias {value}"); return; }}')
    if kind=="region":
        code.append(f'if ({value}!=null) {{ UMS_RegionState(k+"Area",{value},{str(save).lower()}); }}')
    return " ".join(code)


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
