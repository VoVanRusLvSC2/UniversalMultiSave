"""Match saved UI array slots to their generated parent checks and replay."""
from ..parser.lexer import tokens
from ..presentation import binding_key
from ..templates import galaxy


def verify(stream, ends, rows):
    entries = [r.split("\t") for r in rows if r.startswith("ImageCell50\t")]
    functions = {}
    needed = {"UMS_AutoSave", "UMS_AutoPrepareFields", "UMS_AutoCheckFields", "UMSX_Prepare"}
    marker = "UMSF50_CellOwned"
    template = tuple(t.text for t in tokens(galaxy("ImageCell50")))
    # The observer pass routes the native constructor once during packaging.
    routed = tuple("UMSX_DialogControlCreate" if token=="DialogControlCreate" else token for token in template)
    helpers = 0
    for i, t in enumerate(stream[:-1]):
        if t.text == marker and i and stream[i-1].text == "bool":
            if tuple(x.text for x in stream[i-1:i-1+len(template)]) not in (template, routed):
                raise ValueError("Modified image cell lifecycle")
            helpers += 1
        if not entries or t.text not in needed or stream[i+1].text != "(":
            continue
        start = ends[i+1]+1
        if stream[start].text == "{":
            if t.text in functions:
                raise ValueError("Duplicate image cell phase")
            functions[t.text] = [part.text for part in stream[start+1:ends[start]]]
    if helpers != int(bool(entries)):
        raise ValueError("Image cell inventory mismatch")
    if not entries:
        return
    if functions.keys() != needed:
        raise ValueError("Incomplete image cell phases")
    seen = set()
    for _, kind, path, cell, parent, owner, step in entries:
        if (kind != "Control" or not path.endswith("[i0]") or not cell.isdecimal()
                or not owner.isdecimal() or not step.isdecimal() or (path, cell) in seen):
            raise ValueError("Invalid image cell route")
        seen.add((path, cell))
        key = binding_key(path, kind)
        window = binding_key(parent, "Dialog")
        actual = path.replace("[i0]", f"[{cell}]")
        gate = f'if(!UMSF50_CellRecord("{key}_{cell}","{window}")){{returnfalse;}}'
        post = f'if(!UMSF50_CellCheck("{key}_{cell}",{actual},{parent})){{returnfalse;}}'
        if ("".join(functions["UMS_AutoCheckFields"]).count(gate) != 1 or
                "".join(functions["UMSX_Prepare"]).partition("UMSX_EndLayout();")[2].count(post) != 1):
            raise ValueError(f"Unchecked image cell {actual}")

    actions = galaxy("ImageCellAction50").splitlines()
    for phase, action in zip(("UMS_AutoSave", "UMS_AutoPrepareFields"), actions):
        body = functions[phase]
        k = body[1]
        code = "".join(body)
        for path in sorted({r[2] for r in entries}):
            key = binding_key(path, "Control")
            prefix = f'{k}="{key}"+"_"+IntToString(i0);'
            # The emitter prepends the guards in ascending slot order.
            family = sorted(((int(r[3]),r[4]) for r in entries if r[2]==path), reverse=True)
            for cell, parent in family:
                source = action.replace("@cell",str(cell)).replace("@image",path).replace("@window",parent)
                prefix += "".join(k if t.text=="k" else t.text for t in tokens(source))
            if code.count(prefix)!=1:
                raise ValueError(f"Missing image cell dispatch for {path} in {phase}")
