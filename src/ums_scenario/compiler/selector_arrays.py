"""Store click-only arrays as references to verified scalar button owners."""
from collections import Counter
from math import prod

from ..frontend.recovery_ast import index
from ..presentation import binding_key
from ..source import shape
from ..templates import galaxy
from ..verification.graph_controls import covered_operations
from ..verification.staged_children import staged_children


def bind(source, rows, scripts, triggers, children, graph, report, unavailable):
    tree = index(source)
    facts = tree.get("widgets") or {}
    if tree["errors"] or not facts.get("selectorArrays"):
        return
    fields = {shape(p):(p,loops) for p,t,loops in rows if t=="Control" and p not in unavailable}
    events = {(r[2],r[4]):r[3] for r in (line.split("\t") for line in report) if r[0]=="ChildClick49"}
    positions = {r.split("\t")[2] for r in report if r.startswith("StockPosition\tControl\t")}
    partial = {r.split("\t")[2]:i for i,r in enumerate(report) if r.startswith("Partial\tControl\t")}
    for name, targets, tests in facts["selectorArrays"]:
        if name not in fields or not targets or not tests:
            continue
        path, dims = fields[name]
        if (path not in partial or not report[partial[path]].endswith("\tExisting control")
                or not dims or prod(int(size) for _,size in dims)>4096 or len(targets)>64):
            continue
        keys = set(targets) | {name.split("[")[0]} | {children[t][0] for t in targets if t in children}
        if (keys & (scripts.include_names | {"phase","ref","slot","key","value","issue","p"})
                or set(targets)-positions or set(targets)-partial.keys()
                or any(not report[partial[t]].split("\t")[3].startswith("Recreate under ") for t in targets)):
            continue
        # Resolve the cycle as a unit. Never discard an escape when a peer's
        # factory, position or wildcard listener is still unproven.
        staged = []
        for fn,parent,(field,makers,writes,listeners,escapes,baseline) in facts["stagedControls"]:
            if (field in targets and escapes==["selector:"+name]
                    and makers==["libNtve_gf_CreateDialogItemButton"]
                    and set(writes)<=covered_operations("Button",makers,baseline)
                    and all((field,cb) in events for cb in listeners)):
                staged.append((fn,parent,(field,makers,writes,listeners,[],baseline)))
        handlers = {fn for fn,_ in tests}
        if any((target,fn) not in events for target in targets for fn in handlers):
            continue
        plans = staged_children({"stagedControls":staged},children,scripts.staged_bindings,triggers,{}, {})
        if set(plans)!=set(targets):
            continue
        graph.selectors[path] = tuple(dims),tuple(targets)
        report[partial[path]] = f"Supported\tControl\t{path}\tClick selector. Rebind checked scalar owners after layout."
        sizes = ",".join(str(size) for _,size in dims)
        report.append(f"SelectorArray49\tControl\t{path}\t{','.join(targets)}\t{sizes}")
        for (fn,target),count in sorted(Counter(map(tuple,tests)).items()):
            report.append(f"SelectorClick49\tControl\t{path}\t{events[targets[0],fn]}\t{fn}\t{target}\t{count}")
        for _,parent,(field,_,writes,listeners,_,_) in staged:
            native = "c_triggerControlTypeButton"
            graph.built[field] = native,parent,"Child"
            report[partial[field]] = (f"Supported\tControl\t{field}\tBuilder stock control. "
                                      "Selector rebound. Fade interpolation approximate. Staged worker verified.")
            report.append("\t".join(("StagedChild49","Control",field,*plans[field])))
            report.append("\t".join(("BuilderControl49","Control",field,parent,native,"Child",
                                     ",".join(writes) or "constructor")))
            report.extend(f"BuilderEvent49\tControl\t{field}\t{fn}" for fn in listeners)


def render(path, dims, targets):
    key = binding_key(path,"Control")
    template = galaxy("SelectorArray49")
    encode, decode = [], []
    for slot,target in enumerate(targets,3):
        identity = binding_key(target,"Control")
        encode.append(f"if (value>0 && value=={target}) {{ if (slot!=0) {{ return false; }} slot={slot}; }}")
        decode.append(f'else if (slot=={slot}) {{ if (UMS_LoadInt("{identity}Child")!=2) {{ return false; }} '
                      f'if (phase==2) {{ value={target}; if (value<=0) {{ return false; }} }} }}')
    values = dict(key=key, field=path, parameters=",".join("int "+i for i,_ in dims),
                  indices=",".join(i for i,_ in dims), declarations="\n    ".join(f"int {i};" for i,_ in dims),
                  start=" ".join(f"{i}=0; while ({i}<{n}) {{" for i,n in dims),
                  end=" ".join(f"{i}+=1; }}" for i,_ in reversed(dims)),
                  address='"'+key+'"'+"".join(f'+"_"+IntToString({i})' for i,_ in dims),
                  encode="\n        ".join(encode), decode="\n        ".join(decode))
    for tag,value in values.items():
        template = template.replace("@"+tag,value)
    return template


def emit(plans, lines, checks, readback):
    for path,(dims,targets) in sorted(plans.items()):
        key = binding_key(path,"Control")
        lines.append(render(path,dims,targets))
        checks.append(f"    if (!UMSF49_Selector{key}(1)) {{ return false; }}")
        readback.append(f"    if (!UMSF49_Selector{key}(2)) {{ return false; }}")
