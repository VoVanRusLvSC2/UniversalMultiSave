"""Publish otherwise anonymous scrolling labels for the widget and frame registries."""

from bisect import bisect_left
from collections import Counter
from hashlib import sha256
from itertools import islice
import json
import re

from ..frontend.query_cache import RecoveryQueries
from ..frontend.recovery_ast import _scroll_bundle, _parser_input, index
from ..parser.lexer import tokens


def _global_slots(source, roots):
    # Wait workers are emitted before the original callbacks. A slot
    # declared at the callback would be a forward reference in Galaxy.
    # Place it immediately after its owner, outside any structure or body.
    result = {}
    depth = 0
    statement = []
    for token in tokens(source):
        if token.text == "{":
            depth += 1
        elif token.text == "}":
            depth -= 1
            statement.clear()
        elif not depth:
            if token.text == ";":
                if len(statement) == 2 and statement[0].isidentifier() and statement[1] in roots:
                    name = statement[1]
                    result[name] = token.end if name not in result else None
                statement.clear()
            elif token.kind != "string" and token.text != "include":
                statement.append(token.text)
    return result


def publish_scroll_labels(source, libraries, bindings=None):
    if not all(name in source for name in ("DialogControlSetPosition", "DialogControlLastCreated",
                                           "libNtve_gf_CreateDialogItemLabel", "Wait")):
        return source
    tree = index(source)
    if tree["errors"]:
        return source
    helpers = {"DialogCreate", "DialogLastCreated", "DialogSetImageVisible",
               "libNtve_gf_CreateDialogItemLabel", "libNtve_gf_SetDialogItemStyle",
               "DialogControlLastCreated", "DialogSetVisible", "PlayerGroupAll",
               "DialogControlSetPosition", "Wait", "StringExternal", "StringToText", "ColorWithAlpha", "Color"}
    if any(fn in helpers for _, _, fn in tree["functions"]):
        return source
    if any(any(name in lib for name in helpers) and (
            (ast := index(lib))["errors"] or any(fn in helpers for _, _, fn in ast["functions"]))
           for lib in libraries):
        return source
    sites = []
    for start, end, name in tree["functions"]:
        body = source[start:end]
        if ("DialogControlSetPosition" not in body or "DialogControlLastCreated" not in body
                or "// Actions" not in body or source[start-5:start]!="bool "):
            continue
        chunk = _parser_input(source[start-5:end])
        query = RecoveryQueries(_scroll_bundle(), False).get("umsScrollTargets")
        rows = json.loads(query(chunk, True))
        extra = [m.start()+i+1 for i,m in enumerate(re.finditer(r"[\U00010000-\U0010ffff]",chunk))]
        for fn,parent,*positions in rows:
            offsets = [start-5+p-bisect_left(extra,p) for p in positions]
            if fn==name:
                sites.append((fn, parent, *offsets))
    counts = Counter(owner for _,owner,*_ in sites)
    if not sites:
        return source
    slots = _global_slots(source, {key.split(".")[0] for key in counts})
    edits = []
    for fn, owner, decl, local, after, loop, *refs in sites:
        if counts[owner]!=1 or not (0<=decl<local<after<loop<min(refs)):
            continue
        slot = slots.get(owner.split(".")[0])
        if not slot or slot >= decl or not source.startswith("bool ",decl) or source[after-1]!=";":
            continue
        suffix = sha256((fn+"."+owner).encode()).hexdigest()[:16]
        field, alias = "gv_umsScroll50_"+suffix, "lv_umsScroll50_"+suffix
        if any(suffix in text for text in (source,*libraries)):
            continue
        replacements = []
        for pos in refs:
            parts = list(islice(tokens(source[pos:pos+256]),3))
            if [x.text for x in parts]!=["DialogControlLastCreated","(",")"]:
                break
            replacements.extend((pos+t.start,pos+t.end,alias if i==0 else "")
                                for i,t in enumerate(parts))
        else:
            # The generated variables are private by construction. Carry
            # their actual writer and every reader through worker lowering.
            if bindings is not None and fn.endswith("_Func"):
                bindings[field] = (owner, fn, alias, len(refs))
            edits.extend(replacements)
            initial = " = c_invalidDialogControlId" if bindings is not None else ""
            edits.extend([(slot,slot,f" int {field}{initial};"),
                          (local,local,f"int {alias};\n    "),
                          (after,after,f"\n    {field} = DialogControlLastCreated();"),
                          (loop,loop,f"{alias} = {field};\n    ")])
    for start,end,value in sorted(edits,reverse=True):
        source=source[:start]+value+source[end:]
    return source


def committed_labels(scripts, children, builders):
    """Require one committed frame and both independent creation paths."""
    result = {}
    for field, proof in scripts.scroll_labels.items():
        owner, fn, alias, count = proof
        if scripts.wait_control_sites.get(field) != [fn] or count < 1:
            continue
        if field not in children or children[field][0] != owner or owner not in builders:
            continue
        if any(name in scripts.include_names for name in (owner.split(".")[0], field, fn, alias)):
            continue
        if all(body.count(field)==1 and body.count("libNtve_gf_CreateDialogItemLabel(")==1
               and body.count("libNtve_gf_SetDialogItemStyle(")==1
               for body in (children[field][1], builders[owner])):
            result[field] = proof
    return result
