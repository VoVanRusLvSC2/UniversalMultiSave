"""Generate a closed local-window factory from validated Recovery nodes."""
import re

from ..templates import galaxy


def emit(recipe, owner, cell, pair):
    parts = {k: [] for k in ("sample", "check", "clear", "build")}
    required = 0
    bit = 1
    for child in recipe["children"]:
        args = ",".join(child["args"])
        create = f'child=UMSX_libNtve_gf_CreateDialogItem{child["kind"]}(panel,{args});'
        failed = (f'if (child<=0) {{ DataTableSetString(true,"UMS.VerifyError",'
                  f'"Local window child {owner}"); return false; }}')
        if "opacity" in child:
            parts["build"] += [f"    {create}", f"    {failed}",
                               f'    UMSX_Fade(child,PlayerGroupAll(),0.0,{child["opacity"]});']
            continue
        key, field = child["key"], child["field"]
        if key in {f'"{name}"' for name in pair}:
            required |= bit
        owns = f"UMSL48_OwnsChild({key},{field},panel)"
        parts["sample"].append(f"    if ({owns}) {{ mask+= {bit}; }}")
        parts["check"].append(f'    if ((mask & {bit})!=0 && !UMS_LoadBool({key}+"UILive")) {{ return false; }}')
        parts["clear"].append(f"        if ({owns}) {{ {field}=c_invalidDialogControlId; }}")
        parts["build"] += [
            f"    if ((mask & {bit})!=0) {{", f"        {create}", f"        {failed}",
            f"        {field}=UMSL47_Claim({key},true,UMSL47_RegisterControl(child));", "    }"]
        bit <<= 1
    if required.bit_count() != 2:
        raise ValueError("Missing mandatory local window children")
    values = {key: "\n".join(lines) for key, lines in parts.items()}
    values.update(site=str(owner), cell=cell.removeprefix("uwData"), limit=str(bit-1),
                  required=str(required), args=",".join(recipe["args"]),
                  back=recipe["back"], visible=recipe["visible"])
    # Do not expand strings inside an inserted asset path a second time.
    return re.sub(r"@(cell|site|limit|required|args|back|visible|sample|check|clear|build)",
                  lambda m: values[m[1]], galaxy("WindowRecipe49"))
