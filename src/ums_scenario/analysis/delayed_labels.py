"""Retain private label constructors and bind resumed reads through a typed local."""
from bisect import bisect_right
from hashlib import sha256
import json
import re

from ..frontend.recovery_ast import _parser_input, _query
from .scalar_widgets import _project

LABEL = "libNtve_gf_CreateDialogItemLabel"


def retain_labels(source, others):
    if not all(token in source for token in (LABEL, "DialogControlLastCreated", "Wait",
                                             "libNtve_gf_SetDialogItemStyle")):
        return source, {}, []
    text = _parser_input(source)
    raw = _query("umsDelayedLabels", text, True)
    if not raw or raw == "[]":
        return source, {}, []
    extra = [m.start()+i+1 for i,m in enumerate(re.finditer(r"[^\u0000-\uffff]",text))]

    def position(offset):
        return offset-bisect_right(extra,offset)

    edits, families, locals_ = [], {}, []
    for plan in json.loads(raw):
        owner = plan["field"]
        digest = sha256(owner.encode()).hexdigest()[:16]
        child = "gv_umsLabel50_"+digest
        local = "lv_umsLabel50_"+digest
        if (owner in families or any(owner in src for src in others)
                or any(digest in src for src in (source,*others))):
            continue
        decl, start, capture = (position(plan[k]) for k in ("decl","local","capture"))
        release = position(plan["release"])
        targets = [(position(a),position(b)) for a,b in plan["targets"]]
        if (not 0 < decl < start < capture < len(source) or source[start-1] != "{"
                or source[decl-1] != ";" or source[capture-1] != ";"
                or not capture < release <= len(source) or any(a<capture or not source.startswith("DialogControlLastCreated",a) for a,b in targets)):
            raise ValueError(f"Stale label plan for {owner}")
        # The original caption may depend on locals or resources. It is
        # restored from the per-seat journal, never evaluated on replay.
        label = (f'{LABEL}({owner},{",".join(plan["childArgs"])}); '
                 f'{child}=DialogControlLastCreated(); '
                 f'libNtve_gf_SetDialogItemStyle({child},{plan["style"]},PlayerGroupAll());')
        panel = (f'{plan["panel"]}; {owner}=DialogLastCreated(); '
                 f'DialogSetImageVisible({owner},{plan["image"]}); '
                 f'DialogSetVisible({owner},PlayerGroupAll(),{plan["visible"]}); ')
        together = _project(panel+label,[owner,child])
        alone = _project(label,[child])
        if not together or not alone:
            continue
        families[owner] = ("",together,(child,))
        families[child] = (owner,alone,())
        edits.extend([(decl,decl,f" int {child};"),(start,start,f"\n    int {local};"),
                      (capture,capture,f" {child}=DialogControlLastCreated(); {local}={child};")])
        # Do not keep a consumed control alive across later unrelated waits.
        edits.append((release,release,f" {local}=0;"))
        edits.extend((a,b,local) for a,b in targets)
        locals_.append((plan["callback"],local,owner,child,sorted(plan["effects"])))
    for a,b,value in sorted(edits,reverse=True):
        source=source[:a]+value+source[b:]
    return source, families, locals_
