"""Verify the three lifecycle hooks and the sentinel-only bank codec."""
from ..parser.lexer import tokens
from ..presentation import binding_key
from ..templates import galaxy


def verify(stream, ends, rows):
    entries = [r.split("\t") for r in rows if r.startswith("EmptyControl50\t")]
    supported = {r.split("\t")[2] for r in rows
                 if r.startswith("Supported\tControl\t") and "\tEmpty handle. " in r}
    if not entries and not supported:
        if any(t.text=="UMSF50_EmptyControl" for t in stream):
            raise ValueError("Unreported empty control checks")
        return
    if len(entries) != len(supported) or {r[2] for r in entries} != supported:
        raise ValueError("Missing or repeated empty control evidence")
    words = [t.text for t in stream]
    runtime = "".join(t.text for t in tokens(galaxy("EmptyControl50")))
    if "".join(words).count(runtime) != 1:
        raise ValueError("Changed empty control runtime")
    phases = {}
    for i, word in enumerate(words):
        if word not in {"UMS_AutoSave", "UMS_AutoCheckFields", "UMS_AutoRestore"}:
            continue
        if words[i+1] != "(":
            continue
        start = ends[i+1]+1
        if words[start] == "{":
            phases[word] = "".join(words[start:ends[start]])
    for _, kind, name, readers in entries:
        if kind != "Control" or not name.isidentifier() or not readers:
            raise ValueError("Invalid empty control evidence")
        key = f'k="{binding_key(name,"int")}";'
        checks = {
            "UMS_AutoSave": f"if(!UMSF50_EmptyControl(k,{name},0)){{return;}}",
            "UMS_AutoCheckFields": f"if(!UMSF50_EmptyControl(k,{name},1)){{returnfalse;}}",
            "UMS_AutoRestore": f"{name}=UMSF50_EmptyValue(k);if(!UMSF50_EmptyControl(k,{name},2)){{return;}}",
        }
        for phase, check in checks.items():
            body = phases.get(phase, "")
            if body.count(key) != 1 or key+check not in body:
                raise ValueError(f"Missing empty control guard for {name} in {phase}")
