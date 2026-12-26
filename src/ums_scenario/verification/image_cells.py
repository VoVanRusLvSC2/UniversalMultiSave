"""Match saved UI array slots to their generated parent checks and replay."""
from ..parser.lexer import tokens
from ..presentation import binding_key
from ..templates import galaxy


def verify(stream, ends, rows, *, packed=True):
    entries = [r.split("\t") for r in rows if r.startswith("ImageCell50\t")]
    functions = {}
    needed = {"UMS_AutoSave", "UMS_AutoPrepareFields", "UMS_AutoCheckFields", "UMSX_Prepare"}
    if packed and entries:
        needed.add("UMSW_Validate")
        needed.update(prefix+r[5] for r in entries for prefix in ("UMSW_StageUI","UMSW_Run"))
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
        if packed:
            verify_resume(functions, path, cell, parent, owner, step)
        key = binding_key(path, kind)
        window = binding_key(parent, "Dialog")
        actual = path.replace("[i0]", f"[{cell}]")
        gate = f'if(!UMSF50_CellRecord("{key}_{cell}","{window}")){{returnfalse;}}'
        post = f'if(!UMSF50_CellCheck("{key}_{cell}",{actual},{parent})){{returnfalse;}}'
        if ("".join(functions["UMS_AutoCheckFields"]).count(gate) != 1 or
                "".join(functions["UMSX_Prepare"]).partition("UMSX_EndLayout();")[2].count(post) != 1):
            raise ValueError(f"Unchecked image cell {actual}")

    from ..compiler.image_cells import idle_guard
    arrays = {}
    supported = {r.split("\t")[2] for r in rows if r.startswith("Supported\tControl\t")}
    orders = {r.split("\t")[2]:r.split("\t")[4].split(",") for r in rows if r.startswith("ImageOrder50\t")}
    for row in rows:
        if not row.startswith("ImageArray50\t"):
            continue
        _,role,path,size,empty = row.split("\t")
        hosts = [r[4] for r in entries if r[2]==path]
        if (role!="Control" or path not in supported or path in arrays or not hosts
                or len(set(hosts))!=len(hosts) or not size.isdecimal() or int(size)<1
                or empty not in {"0","c_invalidDialogControlId"}
                or any(int(r[3])>=int(size) for r in entries if r[2]==path)
                or any(path not in orders.get(host,()) or not set(orders[host])<=supported for host in hosts)):
            raise ValueError("Incomplete staged image family "+path)
        arrays[path] = size, empty
    if arrays.keys()!={r[2] for r in entries if r[2] in supported}:
        raise ValueError("Missing staged image family")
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
            if path in arrays:
                size,empty = arrays[path]
                loop = f"i0=0;while(i0<{size}){{"
                prefix = loop+prefix
                if phase=="UMS_AutoSave":
                    cells = list(reversed(family))
                    prefix += "".join(t.text for t in tokens(idle_guard(cells,path,path,empty,True)))
                    after = "".join(functions["UMSX_Prepare"]).partition("UMSX_EndLayout();")[2]
                    probe = "".join(t.text for t in tokens(idle_guard(cells,path,path,empty,False)))
                    if after.count(loop+probe+"i0+=1;}")!=1:
                        raise ValueError("Unchecked idle image slots "+path)
            for cell, parent in family:
                source = action.replace("@cell",str(cell)).replace("@image",path).replace("@window",parent)
                prefix += "".join(k if t.text=="k" else t.text for t in tokens(source))
            # The lifecycle helpers handle presence only. Without the following
            # journal call the control would exist but retain future artwork.
            saving = "true" if phase=="UMS_AutoSave" else "false"
            prefix += f"if({path}>0){{UMSX_Control({k},{path},{saving});}}"
            if path in arrays:
                prefix += "i0+=1;}"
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


def verify_resume(functions, path, cell, parent, owner, step):
    """Tie the validation key, parked local and resumed assignment to one slot."""
    stage = functions["UMSW_StageUI"+owner]
    guard = ["if","(","step","==",step,")","{","if","("]
    starts = [i+len(guard) for i,t in enumerate(stage) if t=="if" and stage[i:i+len(guard)]==guard]
    if len(starts)!=1:
        raise ValueError("Missing staged image constructor "+path)
    start = starts[0]
    slot = stage[start]
    bound = [slot,"[","i","]","<","0","||",slot,"[","i","]",">="]
    if stage[start:start+len(bound)]!=bound or start+len(bound)>=len(stage):
        raise ValueError("Missing image bounds "+path)
    limit = stage[start+len(bound)]
    key = slot.removeprefix("uwData")
    if not slot.startswith("uwDataint") or not key[3:].isdecimal() or not limit.isdecimal() or int(cell)>=int(limit):
        raise ValueError("Invalid image index guard "+path)
    idx = slot+"[i]"
    condition = f"{idx}<0||{idx}>={limit}||{idx}!={cell}||{parent}<=0"
    ctor = f"DialogControlCreate({parent},c_triggerControlTypeImage)"
    expected = condition+"){returnfalse;}uwHandoffChild[i]=true;uwHandoff[i]="
    code = "".join(stage[start:])
    if not any(code.startswith(expected+prefix+ctor+";returnuwHandoff[i]>0;}")
               for prefix in ("","UMSX_")):
        raise ValueError("Wrong staged image constructor "+path)
    gate = (galaxy("CheckHandoffIndex").replace("@owner",owner).replace("@step",step)
            .replace("@slot",key).replace("@limit",limit).replace("@expected",cell))
    if "".join(functions["UMSW_Validate"]).count("".join(t.text for t in tokens(gate)))!=1:
        raise ValueError("Missing saved image index validation "+path)
    worker = "".join('""' if t.startswith('"') else t for t in functions["UMSW_Run"+owner])
    park = f"uwSlot=UMSW_Park({owner},{step},"
    before, _, after = worker.partition(park)
    phase = before.rpartition(f"if(uwPc=={step}){{")[2]
    if worker.count(park)!=1 or not phase.startswith("uwHandoffNew=uwHandoff[uwSlot];"):
        raise ValueError("Missing image handoff "+path)
    capture, _, resume = after.partition("UMSW_Sleep(")
    local = capture.partition(slot+"[uwSlot]=")[2].partition(";")[0]
    target = path.replace("[i0]", "["+local+"]")
    resume = resume.partition("uwSlot=UMSW_Park(")[0]
    if (not local.isidentifier() or "uwHandoff[uwSlot]=uwHandoffNew;" not in capture
            or target+"=uwHandoffNew;uwHandoffResume=false;" not in resume
            or target+"=DialogControlLastCreated();" not in resume):
        raise ValueError("Broken resumed image destination "+path)
