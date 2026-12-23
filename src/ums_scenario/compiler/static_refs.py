"""Generate a closed list of reference targets, independent of engine tags."""


def checkpoint_ref(kind, value, keys, save, checks, key_line):
    targets = [f"RegionFromId({i})" for i in keys] if kind=="region" else keys
    if save:
        code = [f"if ({value}==null) {{ UMS_SaveInt(k,1); }}"]
        for n,target in enumerate(targets,2):
            code.append(f"else if ({value}=={target}) {{ UMS_SaveInt(k,{n}); }}")
        code.append(f'else {{ DataTableSetString(true,"UMS.Block","Unexpected {kind} target {value}"); return; }}')
        checks.extend([key_line,
            f'        if (UMS_LoadInt(k)<1 || UMS_LoadInt(k)>{len(keys)+1}) {{ DataTableSetString(true,"UMS.Block","Invalid {kind} target {value}"); return false; }}'])
    else:
        code = [f"mask=UMS_LoadInt(k); if (mask==1) {{ {value}=null; }}"]
        for n,target in enumerate(targets,2):
            code.append(f"else if (mask=={n}) {{ {value}={target}; }}")
    if kind=="region":
        code.append(f'if ({value}!=null) {{ UMS_RegionState(k+"Area",{value},{str(save).lower()}); }}')
    return " ".join(code)
