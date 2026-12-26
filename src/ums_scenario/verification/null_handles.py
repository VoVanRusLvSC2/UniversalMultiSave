"""Check every empty slot marker against the delivered bank key and field."""
from ..parser.lexer import tokens
from ..presentation import binding_key
from ..templates import galaxy


def verify_null_handles(stream, ends, rows):
    fields = {}
    for row in rows:
        parts = row.split("\t", 3)
        if len(parts) != 4 or parts[0] != "Supported" or not parts[3].startswith("AST invariant null."):
            continue
        _, kind, path, _ = parts
        key = binding_key(path, kind)
        if kind not in {"sound", "region"} or key in fields:
            raise ValueError("Invalid empty field " + path)
        fields[key] = path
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
    for key, path in fields.items():
        axes = "".join(f'+"_"+IntToString(i{i})' for i in range(path.count("[")))
        for phase in phases.values():
            code = galaxy(f"NullHandle{phase}49").replace("@field", path)
            expected = f'k="{key}"{axes};' + "".join(t.text for t in tokens(code))
            if bodies.get(phase, "").count(expected) != 1:
                raise ValueError(f"Missing empty handle {phase} guard for {path}")
