"""Explain remaining UI lifetime evidence from original Galaxy and a binding report.

This is a diagnostic inventory. It must never upgrade a field's support status.
"""
from bisect import bisect_right
from collections import defaultdict
import json
from pathlib import Path
import re
import sys

sys.path.insert(0,str(Path(__file__).resolve().parents[1]/"src"))
from ums_scenario.frontend.recovery_ast import index, _parser_input, _query, _tree_vm
from ums_scenario.parser.lexer import tokens


def dialog_trace(sources):
    """Resolve implicit uses to source-local allocation sites, including unnamed children.

    An array path identifies a family. Multiple publications at the same
    allocation are left as alternatives, never selected by source order.
    """
    result=[]
    for name,source in sorted(sources.items()):
        if "DialogLastCreated" not in source:
            continue
        text=_parser_input(source)
        raw=_tree_vm().get("umsDialogTrace")(text)
        if raw is None:
            raise ValueError(f"Cannot trace invalid Galaxy in {name}")
        facts=json.loads(raw)
        names=defaultdict(set)
        for path,kind,owner in facts["owners"]:
            if kind=="Dialog" and owner and owner.startswith("#"):
                names[owner].add(path)
        # A wrapper may produce a known cursor without being safe to replay.
        # Keep observed assignments distinct from registered constructors.
        origins={offset:owner for offset,owner,op,_ in facts["reads"]
                 if op=="=" and owner.startswith("#")}
        assigned=defaultdict(set)
        for path,offset in facts["publications"]:
            if offset in origins:
                assigned[origins[offset]].add(path)
        # Both getter and constructor positions come from the same JS AST.
        extra=[m.start()+i+1 for i,m in enumerate(re.finditer(r"[^\u0000-\uffff]",text))]
        lines=[i for i,c in enumerate(text) if c=="\n"]
        def line(pos):
            return bisect_right(lines,pos-bisect_right(extra,pos))+1
        for offset,owner,op,fn in sorted(facts["reads"]):
            site=int(owner[1:]) if owner.startswith("#") else None
            result.append(dict(file=name,function=fn,line=line(offset),operation=op,
                               constructorLine=None if site is None else line(site),
                               constructorOffsetUTF16=site,fields=sorted(names[owner]),
                               assignments=sorted(assigned[owner])))
    return result


def dialog_families(rows, reads):
    """Group unresolved windows by explicit report edges, never by name prefix."""
    controls={}
    links=defaultdict(set)
    dialogs={}
    for row in rows:
        parts=row.split("\t")
        if len(parts)<4:
            continue
        tag,kind,field,value=parts[:4]
        if kind=="Dialog" and tag=="Partial":
            dialogs[field]=value
        if kind!="Control":
            continue
        if tag in {"Supported","Partial","Blocked","Unsupported"}:
            if field in controls:
                raise ValueError(f"Duplicate control status for {field}")
            controls[field]=tag
        if tag in {"LiveOwnerCheck","LiveControl48","BuilderControl49","WindowEdge49",
                   "ChildPresence48","ProjectedChild48","CursorOwner49","BranchOwner49",
                   "SplitChild48","ExistingOwner52","SharedOwnerCheck","GraphControl49"}:
            links[value].add(field)
    uses=defaultdict(list)
    for read in reads:
        candidates=set(read["fields"]) | set(read["assignments"])
        if len(candidates)==1 and read["constructorOffsetUTF16"] is not None:
            uses[next(iter(candidates))].append(read)
    result=[]
    for field,reason in sorted(dialogs.items()):
        sites=uses[re.sub(r"\[i[0-9]+\]","[]",field)]
        origins={(s["file"],s["constructorOffsetUTF16"]) for s in sites}
        good=sorted(k for k in links[field] if controls.get(k)=="Supported")
        pending=sorted(links[field].difference(good))
        result.append(dict(field=field,reason=reason,sites=len(origins),reads=len(sites),
                           operations=sorted({s["operation"] for s in sites if s["operation"]!="="}),
                           supportedChildren=good,unverifiedChildren=pending))
    return result


def ui_evidence(sources, rows):
    fields = {}
    for row in rows:
        parts = row.split("\t")
        if len(parts)<4 or parts[0]!="Partial" or parts[1] not in {"Control","Dialog"}:
            continue
        _,kind,field,reason=parts[:4]
        path=re.sub(r"\[i[0-9]+\]", "[]", field)
        if (kind,field) in fields:
            raise ValueError(f"Duplicate field {field}")
        fields[kind,field]=(path,reason)
    if not fields:
        return []
    created=defaultdict(list)
    unproven=defaultdict(list)
    retired=defaultdict(list)
    parents=defaultdict(set)
    dialog_sites=defaultdict(dict)
    delayed=defaultdict(list)
    invalid=set()
    escaped=set()
    global_risk=False
    errors=[]
    for name,source in sorted(sources.items()):
        tree=index(source)
        if tree["errors"]:
            errors.append(name)
            continue
        widgets=tree.get("widgets",{})
        if not widgets:
            continue
        lines=[i for i,c in enumerate(source) if c=="\n"]
        functions=sorted(tree["functions"])
        starts=[f[0] for f in functions]

        def site(pos):
            idx=bisect_right(starts,pos)-1
            fn=functions[idx][2] if idx>=0 and functions[idx][1]>pos else ""
            return dict(file=name,line=bisect_right(lines,pos)+1,function=fn)

        if "libNtve_gf_CreateDialogItemLabel" in source and "Wait" in source:
            text = _parser_input(source)
            raw = _query("umsDelayedLabels", text)
            if raw is None:
                errors.append(name)
            else:
                extra = [match.start()+i+1 for i,match in enumerate(re.finditer(r"[^\u0000-\uffff]",text))]

                def location(pos):
                    return site(pos-bisect_right(extra,pos))

                for parent, creator, uses in json.loads(raw):
                    for pos, action, loop in uses:
                        delayed[parent].append(dict(**location(pos), action=action, loop=loop,
                                                    constructorLine=location(creator)["line"]))

        helpers={pos:dict(helper=helper,dialogArgument=slot,callLine=site(start)["line"])
                 for _,helper,slot,_,start,pos,_ in widgets.get("helperControls",())}
        for path,kind,pos in widgets["registrations"]:
            created[kind,path].append(dict(**site(pos),**helpers.get(pos,{})))
        for path,kind,pos,prev,before in widgets["unprovenGetters"]:
            unproven[kind,path].append(dict(**site(pos),precedingCall=prev,beforeWait=before))
        for path,fn,pos,_ in widgets["widgetRetirements"]:
            retired[path].append(dict(**site(pos),call=fn))
        # A #position is a constructor identity scoped to this source file.
        # DialogLastCreated may refer to a registered parent or to a genuinely
        # anonymous window. Distinct slots of an array still need runtime proof.
        named=defaultdict(set)
        # Compare syntax only. A matching site can still reference mutable
        # arguments or construct a different set of children at runtime.
        constructors = {f"#{start}":(start,end) for start,end,_,fn,_ in tree["calls"]
                        if fn=="DialogCreate"}
        for path,kind,owner in widgets["widgetOwners"]:
            if kind=="Dialog" and owner and owner.startswith("#"):
                named[owner].add(path)
                if owner in constructors:
                    start,end = constructors[owner]
                    signature = tuple(t.text for t in tokens(source[start:end]))
                    dialog_sites[path][name,start] = (site(start),signature)
        for path,kind,owner in widgets["widgetOwners"]:
            if kind=="Control":
                if owner and owner.startswith("#"):
                    parents[path].update(named.get(owner,{"<anonymous>"}))
                else:
                    parents[path].add(owner or "?")
        global_risk |= bool(widgets["all"])
        invalid.update(widgets["invalidWrites"])
        escaped.update(widgets["unsafeScalar"])
    result=[]
    for (kind,field),(path,reason) in fields.items():
        owners=sorted(parents[path])
        roots=[path,*owners]
        prefixes={root[:match.start()] for root in roots for match in re.finditer(r"\.|\[",root)}
        chain=set(roots)|prefixes
        sites=created[kind,path]
        flags=[]
        origins = []
        for parent in ([path] if kind=="Dialog" else owners):
            variants = {}
            sites_by_location = dialog_sites.get(parent,{})
            for location in sorted(sites_by_location):
                where,signature = sites_by_location[location]
                variant = variants.setdefault(signature,len(variants)+1)
                origins.append(dict(**where,field=parent,variant=variant))
            if "[]" not in parent and len(variants)>1 and "distinct-dialog-constructors" not in flags:
                flags.append("distinct-dialog-constructors")
        delayed_reads = [event for root in sorted(set(roots)) for event in delayed[root]]
        if delayed_reads:
            flags.append("implicit-label-across-wait")
        if errors:
            flags.append("parse-error")
        if not sites:
            flags.append("unresolved-registration")
        uncertain=unproven[kind,path]
        if any(s["precedingCall"]=="Wait" for s in uncertain):
            flags.append("getter-after-wait")
        if invalid & chain:
            flags.append("other-write")
        if escaped & chain:
            flags.append("reference-escape")
        if global_risk:
            flags.append("indirect-or-global-destroy")
        if retired[path]:
            flags.append("direct-destroy")
        if any(retired[p] for p in owners):
            flags.append("parent-destroy")
        if len(sites)>1:
            flags.append("multiple-registrations")
        if kind=="Control" and (len(owners)!=1 or owners[0] in ("?","<anonymous>")):
            flags.append("unresolved-parent")
        if "[]" in path:
            flags.append("indexed")
        result.append(dict(kind=kind,field=field,reason=reason,owners=owners,
                           registrations=sites,dialogConstructors=origins,unprovenGetters=uncertain,
                           retirements=[r for p in sorted(set(roots)) for r in retired[p]],
                           delayedLabels=delayed_reads,flags=flags,parseErrors=errors))
    return result


def staged_destinations(script):
    """Count assignments on generated resume branches, separately from route validation."""
    from ums_scenario.parser.lexer import tokens, pairs
    if __package__:
        from .check_compiled import verify_staged_ui
    else:
        from check_compiled import verify_staged_ui
    stream=list(tokens(script))
    ends=pairs(stream)
    routes=verify_staged_ui(stream,ends)
    names=[t.text for t in stream]
    targets=defaultdict(int)
    for start,name in enumerate(names[:-4]):
        if not name.startswith("UMSW_Run") or names[start-1]!="bool" or names[start+1]!="(":
            continue
        brace=ends[start+1]+1
        if names[brace]!="{":
            continue
        for i in range(brace+1,ends[brace]):
            if names[i]!="uwHandoffResume" or names[i-2:i+3]!=["if","(","uwHandoffResume",")","{"]:
                continue
            end=ends[i+2]
            # Assignment and resume flag are the last two statements in the branch.
            if names[end-7:end]!=["=","uwHandoffNew",";","uwHandoffResume","=","false",";"]:
                continue
            j=end-8
            dimensions=0
            while j>i+2 and names[j]=="]":
                dimensions+=1
                j=ends[j]-1
            if j<=i+2 or names[j-1] not in ("{",";"):
                continue
            field=names[j]+"".join(f"[i{dim}]" for dim in range(dimensions))
            targets[field]+=1
    return routes,dict(targets)


if __name__=="__main__":
    import argparse
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("report",type=Path)
    parser.add_argument("sources",nargs="+",type=Path,help="Original script and optional resolved includes")
    parser.add_argument("--packed-script",type=Path,help="Generated MapScript.galaxy from the same build")
    parser.add_argument("--dialog-trace",type=Path,help="Write implicit dialog reads and their constructor sites as JSON")
    parser.add_argument("--dialog-families",type=Path,help="Write unresolved windows, implicit uses and linked control status as JSON")
    args=parser.parse_args()
    sources={str(path):path.read_text("utf-8-sig") for path in args.sources}
    rows=args.report.read_text("utf-8-sig").splitlines()
    if args.dialog_trace or args.dialog_families:
        reads=dialog_trace(sources)
        if args.dialog_trace:
            args.dialog_trace.write_text(json.dumps(reads,indent=2,ensure_ascii=False),encoding="utf-8")
        if args.dialog_families:
            args.dialog_families.write_text(json.dumps(dialog_families(rows,reads),indent=2,ensure_ascii=False),encoding="utf-8")
    evidence=ui_evidence(sources,rows)
    if args.packed_script:
        total,targets=staged_destinations(args.packed_script.read_text("utf-8-sig"))
        for item in evidence:
            item["stagedAssignments"]=targets.get(item["field"],0)
        print(f"{total} routes, {sum(targets.values())} simple assignments",file=sys.stderr)
    print(json.dumps(evidence,indent=2,ensure_ascii=False))
