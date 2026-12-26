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

    verify_order(rows, entries, functions)


def verify_order(rows, cells, functions):
    """Check the final Galaxy order against worker steps, independent of row order."""
    staged = {(parent,owner,name):int(step) for tag,_,name,parent,_,owner,step,*_ in
              (line.split("\t") for line in rows if line.startswith("StagedChild49\t"))}
    prepare = functions["UMS_AutoPrepareFields"]
    k = prepare[1]
    code = "".join(prepare)
    checks = "".join(functions["UMS_AutoCheckFields"])
    seen = set()
    gates = 0
    for line in rows:
        if not line.startswith("ImageOrder50\t"):
            continue
        _,kind,parent,owner,group = line.split("\t")
        matches = [r for r in cells if r[4:6]==[parent,owner]]
        if kind!="Dialog" or parent in seen or len(matches)!=1:
            raise ValueError("Invalid image order owner "+parent)
        seen.add(parent)
        _,_,path,cell,_,_,step = matches[0]
        members = group.split(",")
        expected = {name for window, worker, name in staged if (window, worker)==(parent, owner)}
        if not expected or set(members)!=expected|{path} or len(members)!=len(expected)+1:
            raise ValueError("Incomplete image order "+parent)
        previous, last_pc, last_pos = "", 0, -1
        for member in members:
            pc = int(step) if member==path else staged.get((parent,owner,member),0)
            key = binding_key(member,"Control")
            start = f'{k}="{key}"'
            pos = code.find(start)
            if code.count(start)!=1 or pos<=last_pos or pc<=last_pc:
                raise ValueError("Incorrect image restoration order "+member)
            if member==path:
                key += "_"+cell
            if previous:
                gate = f'if(!UMSF50_CellOrder("{previous}","{key}")){{returnfalse;}}'
                gates += 1
                if checks.count(gate)!=1:
                    raise ValueError("Missing image order check "+member)
            previous, last_pc, last_pos = key, pc, pos
    if checks.count("UMSF50_CellOrder(")!=gates:
        raise ValueError("Unreported image order check")
