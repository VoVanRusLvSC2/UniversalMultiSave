"""Store click-only arrays as references to verified scalar button owners."""
from .ui_candidates import Origin, slots as candidate_slots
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
    reconstructed = candidate_slots(report, Origin.REBUILD_CHILD)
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
                or set(targets)-reconstructed.keys()):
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


def bind_windows(candidates, graph, builders, private, children, rows, scripts, report, lines, closed=None):
    """Retire an entire dialog only after all borrowed references can rebind."""
    from .dialogs import retirement

    selectors = {shape(path): set(targets) for path, (_, targets) in graph.selectors.items()}
    staged = {r[2]:r[3:7] for r in (line.split("\t") for line in report) if r[0]=="StagedChild49"}
    order = {path:i for i,(path,_,_) in enumerate(rows)}
    # Independent destruction can leave holes in an otherwise ordered run.
    # Such windows cannot use the prefix-presence invariant at preflight.
    released = {r[2] for r in (line.split("\t") for line in report)
                if r[0]=="BuilderControl49" and "DialogControlDestroy" in r[-1].split(",")}
    # A single staged stock image has the same lifetime as the last
    # member of an ordered family. Require its explicit default record.
    defaults = {(r[2],r[3]) for r in (line.split("\t") for line in report) if r[0]=="StagedDefault49"}
    supported = {r.split("\t")[2] for r in report if r.startswith("Supported\tControl\t")}
    families = dict(candidates)
    for parent, members in (closed or {}).items():
        if len(members)==1 and ((members[0],parent) not in defaults or members[0] not in supported
                or graph.built.get(members[0])!=("c_triggerControlTypeImage",parent,"Child")):
            continue
        if parent in private and parent not in families and members:
            families[parent] = (members, ())
    pending_windows = candidate_slots(report, Origin.BUILDER)
    for parent,(members,borrows) in families.items():
        slot = pending_windows.get(parent)
        local = parent not in candidates
        if local and f"DialogLifetime\tDialog\t{parent}\tPrivate constructor, {len(members)} children, explicit absence" not in report:
            continue
        if (released.intersection(members) or slot is None or parent not in builders or (not local and (parent in private or not borrows))
                or not members or len(set(members))!=len(members)
                or any(child not in members or child not in selectors.get(source,()) for child,source in borrows)
                or any(child not in staged or child not in order or staged[child][0]!=parent
                       or graph.built.get(child,())[1:]!=(parent,"Child") for child in members)):
            continue
        # The worker must allocate the same sequence that the restore pass
        # will use. A later live child cannot precede a missing earlier one.
        stages=[int(staged[child][3]) for child in members]
        if (len({tuple(staged[c][1:3]) for c in members})!=1 or stages!=sorted(set(stages))
                or sorted(members,key=order.get)!=list(members)):
            continue
        if not local and not retirement(lines,report,{parent:members},children,scripts.include_names):
            continue
        private.add(parent)
        graph.private_windows[parent]=tuple(members)
        detail = "Ordered private children" if local else "Ordered click selectors"
        report[slot]=f"Supported\tDialog\t{parent}\tPrivate window with staged child. {detail} and lifetime checked."
        report.append(f"PrivateWindow49\tDialog\t{parent}\t{','.join(members)}")
        for child,source in sorted(set(map(tuple,borrows))):
            report.append(f"SelectorWindow49\tDialog\t{parent}\t{child}\t{source}")
