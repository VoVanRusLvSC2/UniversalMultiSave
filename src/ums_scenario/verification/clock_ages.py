"""Cross-check age-only library arrays against the packed save, preflight and load loops."""
from ..parser.lexer import tokens
from ..presentation import binding_key, observed_calls
from ..templates import galaxy
from .packed_tokens import compact_script, matching_names


def verify_clock_ages(stream, ends, rows):
    entries = [r.split("\t") for r in rows if r.startswith("ClockAge50\t")]
    names = ("UMSF50_SaveAge", "UMSF50_CheckAge", "UMSF50_LoadAge")
    if not entries and not matching_names(stream, names):
        return
    # Packing instruments reads even inside generated functions. Require
    # the complete transformed helper, including both elapsed adapters.
    expected = observed_calls(galaxy("ClockAge50"))
    if not entries or compact_script(stream).count(compact_script(tokens(expected))) != 1:
        raise ValueError("Missing or altered clock age helpers")
    phases = {}
    counts = dict.fromkeys(names, 0)
    for i, token in enumerate(stream):
        name = token.text
        if name in counts:
            counts[name] += 1
        if name not in ("UMS_AutoSave", "UMS_AutoRestore", "UMS_AutoCheckFields"):
            continue
        if i+1 >= len(stream) or stream[i+1].text != "(":
            continue
        start = ends[i+1]+1
        if start < len(stream) and stream[start].text == "{":
            if name in phases:
                raise ValueError("Duplicate clock phase "+name)
            phases[name] = compact_script(stream[start:ends[start]+1])
    if any(n != len(entries)+1 for n in counts.values()):
        raise ValueError("Clock age inventory mismatch")
    seen = set()
    for _, kind, path, clock, width in entries:
        if kind != "fixed" or path in seen or not width.isdecimal() or int(width)<1:
            raise ValueError("Invalid clock age field "+path)
        seen.add(path)
        key = binding_key(path, kind)
        begin = f'i0=0;while(i0<{width}){{k="{key}"+"_"+IntToString(i0);'
        actions = {
            "UMS_AutoSave": f"if(!UMSF50_SaveAge(k,{clock},{path})){{return;}}",
            "UMS_AutoRestore": f"{path}=UMSF50_LoadAge(k,{clock});",
            "UMS_AutoCheckFields": f"if(!UMSF50_CheckAge(k,{clock})){{returnfalse;}}",
        }
        for phase, statement in actions.items():
            if phases.get(phase, "").count(begin+statement+"i0+=1;}") != 1:
                raise ValueError("Wrong clock age binding in "+phase+" for "+path)
