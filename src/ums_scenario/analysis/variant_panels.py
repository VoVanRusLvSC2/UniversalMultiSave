"""Reconstruct selected image branches even after the visual wait has ended."""
from bisect import bisect_right
from hashlib import sha256
import json
import re

from ..frontend.recovery_ast import SDK, _parser_input, _sdk_chunks
from ..frontend.query_cache import RecoveryQueries
from ..parser.lexer import tokens
from ..presentation import binding_key
from .registered_effects import isolated_windows
from .scalar_widgets import _project

IMAGE = "libNtve_gf_CreateDialogItemImage"


def retain_variants(source, facts, others):
    if (IMAGE not in source or "DialogControlSetSize" not in source or
            "DialogSetPosition" not in source or "Wait(" not in source or
            facts.get("unknownRetirement") or facts.get("opaqueRetirement")):
        return source, {}, []
    available = isolated_windows(facts, others)
    if not available:
        return source, {}, []
    bundle = "\n".join((*_sdk_chunks(), (SDK/"variant_panels.js").read_text(encoding="utf-8")))
    query = RecoveryQueries(bundle, False).get("umsVariantPanels")
    text = _parser_input(source)
    raw = query(text, json.dumps(sorted(available)))
    offsets = [m.start()+i+1 for i,m in enumerate(re.finditer(r"[^\u0000-\uffff]",text))]

    def pos(i):
        return i-bisect_right(offsets,i)

    edits, families, records = [], {}, []
    for plan in json.loads(raw):
        owner = plan["owner"]
        digest = sha256(owner.encode()).hexdigest()[:16]
        if not any(fn=="DialogControlSetSize" for _,_,fn,_ in plan["ops"]):
            continue
        if owner in families or any(digest in script for script in [source,*others]):
            continue
        decl, local = pos(plan["decl"]), pos(plan["local"])
        if source[decl-1]!=";" or source[local]!="{":
            raise ValueError("Invalid variant panel declaration")
        children, changes = {}, []
        panel = _project(" ".join(plan["init"]), [owner])
        if not panel:
            continue
        for ordinal, (end, args, start, stop) in enumerate(plan["images"]):
            child = f"gv_umsVariant50_{digest}_{ordinal}"
            bind = f" {child}=DialogControlLastCreated();"
            fragment = _project(f'{IMAGE}({owner},{",".join(args)});'+bind, [child])
            if not fragment or source[pos(end)-1]!=";":
                break
            children[child] = (owner, fragment, ())
            # Setup and branch tests cannot allocate or wait after publication.
            # Bind both constructors to that exact parent, including on replay.
            if [t.text for t in tokens(source[pos(start):pos(stop)])] != ["DialogLastCreated", "(", ")"]:
                raise ValueError("Invalid variant parent span")
            changes.append((pos(start),pos(stop),owner))
            changes.append((pos(end),pos(end),bind))
        if len(children)!=len(plan["images"]):
            continue
        # The original branch and cursor reads still run on the native path.
        # Resumed workers use the newly bound IDs, never the loader's cursor.
        flag = "lv_umsVariant50_"+digest
        changes.append((local+1,local+1,f"\n    bool {flag};"))
        changes.append((decl,decl,"".join(f" int {c};" for c in children)))
        for start,end,fn,args in plan["ops"]:
            a,b = pos(start),pos(end)
            if not source.startswith(fn,a) or source[b-1]!=";":
                raise ValueError("Invalid variant panel operation")
            arguments = ",".join(args)
            if fn=="DialogSetPosition":
                key = binding_key(owner,"Dialog")
                restored = (f'if (UMSL47_Owns("{key}",false,{owner}) && DataTableGetBool(true,"UMS47.D."+IntToString({owner}))) '
                            f'{{ {fn}({owner},{arguments}); }}')
            else:
                restored = " else ".join(
                    f'if (UMSL48_OwnsChild("{binding_key(c,"Control")}",{c},{owner})) '
                    f'{{ {fn}({c},{arguments}); }}' for c in children)
            changes.append((a,b,f"if ({flag}) {{ {restored} }} else {{ {source[a:b]} }}"))
        edits.extend(changes)
        families[owner] = ("",panel,tuple(children))
        families.update(children)
        records.append((owner,plan["fn"],flag,tuple(children),available[owner]))
    for a,b,fragment in sorted(edits,reverse=True):
        source=source[:a]+fragment+source[b:]
    return source, families, records


def resume_flags(declarations, actions):
    """Use normalized worker declarations, excluding comments and strings."""
    names = {node.text for node in tokens(actions)}
    for decl in declarations:
        match = re.fullmatch(r"bool (lv_umsVariant50_([0-9a-f]{16}));", decl.strip())
        if match and match[1] in names and "gv_umsVariant50_"+match[2]+"_0" in names:
            yield match[1]
