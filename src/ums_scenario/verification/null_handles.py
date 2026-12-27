"""Check every empty slot marker against the delivered bank key and field."""
from ..parser.lexer import tokens
from ..presentation import binding_key
from ..compiler.empty_handles import statement


def verify_null_handles(stream, ends, rows):
    fields = {}
    idle = {}
    for row in rows:
        if not row.startswith("IdleWindow50\t"):
            continue
        _, kind, name, owner, size = row.split("\t")
        valid_size = (name.isidentifier() and size=="-") or (
            name.endswith("[i0]") and name[:-4].isidentifier() and size.isdecimal() and int(size)>0)
        if (kind!="TimerWindow" or not owner.isidentifier() or not valid_size or name in idle):
            raise ValueError(f"Bad idle window evidence for {name}")
        idle[name] = size
    for row in rows:
        parts = row.split("\t", 3)
        if len(parts) != 4 or parts[0] != "Supported" or not parts[3].startswith(("AST invariant null.", "AST invariant zero.")):
            continue
        _, kind, path, _ = parts
        key = binding_key(path, kind)
        zero = parts[3].startswith("AST invariant zero.")
        if (key in fields or (zero and (kind!="TimerWindow" or path not in idle))
                or (not zero and kind not in {"sound", "region"})):
            raise ValueError("Invalid empty field " + path)
        fields[key] = kind, path
    if set(idle)!={path for kind,path in fields.values() if kind=="TimerWindow"}:
        raise ValueError("Missing idle window verdict")
    if not fields:
        return
    phases = {"UMS_AutoSave":"Save", "UMS_AutoCheckFields":"Check", "UMS_AutoRestore":"Load"}
    bodies = {}
    for i, t in enumerate(stream[:-1]):
        if t.text not in phases or stream[i+1].text != "(":
            continue
        start = ends[i+1] + 1
        if stream[start].text == "{":
            phase = phases[t.text]
            if phase in bodies:
                raise ValueError("Duplicate empty handle phase " + phase)
            bodies[phase] = "".join(v.text for v in stream[start+1:ends[start]])
    for key, (kind, path) in fields.items():
        axes = "".join(f'+"_"+IntToString(i{i})' for i in range(path.count("[")))
        for phase in phases.values():
            code = statement(phase, kind, path)
            expected = f'k="{key}"{axes};' + "".join(t.text for t in tokens(code))
            if path in idle and idle[path]!="-":
                expected = f"i0=0;while(i0<{idle[path]}){{" + expected + "i0+=1;}"
            if bodies.get(phase, "").count(expected) != 1:
                raise ValueError(f"Missing empty handle {phase} guard for {path}")
