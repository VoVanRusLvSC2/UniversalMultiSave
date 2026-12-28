"""Map-scoped revealer identities from Recovery call sites. Preserve sparse aliases."""
import re

from ..frontend.recovery_ast import call_sites, anonymous_vision, area_reveals
from .vision_release import needs_witness, reject_recipe, verified_sources, witness, release_worker, hook_release
from ..source import shape, fields
from ..templates import galaxy

HOOKS = {
    "VisRevealerCreate", "VisRevealerEnable", "VisRevealerDestroy", "VisRevealerLastCreated", "DataTableSetRevealer",
    "RegionEntireMap", "RegionCircle", "RegionRect",
}


def _observe(source, playable=(), durations=()):
    if not durations and not any(fn in source for fn in HOOKS):
        return source
    sites = call_sites(source, HOOKS)
    if sites is None:
        return None
    out = []
    end = 0
    for start, _, fn in sorted([*sites, *durations]):
        if source.startswith("VisRevealArea",start):
            if start < end:
                return None
            target = "UMSR50_RevealPlayable" if fn=="RegionPlayableMap" else "UMSR50_Reveal"
            out.extend((source[end:start], target))
            end = start + len("VisRevealArea")
            continue
        if start < end or not source.startswith(fn, start):
            return None
        out.extend((source[end:start], "UMSR47_"))
        if start in playable:
            out.append("CreatePlayableVision")
            end = start + len(fn)
        else:
            end = start
    out.append(source[end:])
    return "".join(out)


def _fields(rows, save, strict=(), recipes=None):
    # The bank contains only nonempty bindings, even for large sparse grids.
    lines = []
    for ordinal, (path, _, loops) in enumerate(rows):
        lines.append("    n=0;")
        prefix = '"SightRef'+str(ordinal)+'_"'
        if recipes and recipes.get(path)==0:
            for var, count in loops:
                lines.append(f"    {var}=0; while ({var}<{count}) {{")
            if save:
                lines.append(galaxy("VisionEmpty50").replace("@field", path))
            else:
                lines.append(f"    {path}=null;")
            for var,_ in reversed(loops):
                lines.append(f"    {var}+=1; }}")
            if save:
                lines.append(f"    UMS_SaveInt({prefix},0);")
            continue
        if save:
            for var, count in loops:
                lines.append(f"    {var}=0; while ({var}<{count}) {{")
            lines.append(f"    if ({path}!=null) {{")
            lines.append(f"        slot=UMSR47_Find({path});")
            if recipes and recipes.get(path)==1:
                lines.append(galaxy("VisionEntire50").replace("@field", path))
            elif recipes and path in recipes:
                lines.append(galaxy("VisionRetired50").replace("@field", path)
                             .replace("@reject", reject_recipe("umsr47Recipe[slot]", recipes[path]))
                             .replace("@witness", witness(ordinal, loops)))
            elif path in strict:
                lines.append(galaxy("VisionRequired50").replace("@field", path))
            lines.append("        if (slot>0) {")
            lines.append(f"            key={prefix}+IntToString(n);")
            lines.append("            UMS_SaveInt(key,slot);")
            for var,_ in loops:
                lines.append(f'            UMS_SaveInt(key+"{var}",{var});')
            lines.extend(["            n+=1;", "        }", "    }"])
            for var,_ in reversed(loops):
                lines.append(f"    {var}+=1; }}")
            lines.append(f"    UMS_SaveInt({prefix},n);")
        else:
            size=1
            for var,count in loops:
                size*=int(count)
                lines.append(f"    {var}=0; while ({var}<{count}) {{")
            lines.append(f"    {path}=null;")
            if recipes and needs_witness(recipes.get(path,0)):
                lines.append(f"    {witness(ordinal, loops)}=null;")
            for var,_ in reversed(loops):
                lines.append(f"    {var}+=1; }}")
            lines += [
                f"    count=UMS_LoadInt({prefix});",
                f'    if (count<0 || count>{size}) {{ DataTableSetString(true,"UMS.Block","Invalid vision references"); return; }}',
                "    while (n<count) {",
                f"        key={prefix}+IntToString(n);",
                "        slot=UMS_LoadInt(key);",
                '        if (slot<1 || slot>umsr47Top || umsr47Live[slot]==null) { DataTableSetString(true,"UMS.Block","Invalid vision slot "+key); return; }',
            ]
            for var,count in loops:
                lines += [
                    f'        {var}=UMS_LoadInt(key+"{var}");',
                    f'        if ({var}<0 || {var}>={count}) {{ DataTableSetString(true,"UMS.Block","Invalid vision index "+key); return; }}',
                ]
            lines.extend([f"        {path}=umsr47Live[slot];","        n+=1;", "    }"])
    return "\n".join(lines)


def _preflight(rows, strict=(), recipes=None):
    """The writer traverses each grid in strict lexicographic order."""
    lines=[]
    for ordinal, (path, _, loops) in enumerate(rows):
        size=1
        for _, extent in loops:
            size*=int(extent)
        prefix=f'"SightRef{ordinal}_"'
        if recipes and recipes.get(path)==0:
            lines.append(galaxy("VisionEmptyCheck50").replace("@key", prefix))
            continue
        lines.extend([
            f"    count=UMS_LoadInt({prefix});",
            f'    if (count<0 || count>{size} || libA55E0401_gf_GuiGet("I"+{prefix})!=IntToString(count)) {{ DataTableSetString(true,"UMS.Block","Invalid vision references"); return false; }}',
            "    n=0;",
            "    previous=-1;",
            "    while (n<count) {",
            f"        key={prefix}+IntToString(n);",
            "        slot=UMS_LoadInt(key);",
            '        if (slot<1 || slot>total || libA55E0401_gf_GuiGet("I"+key)!=IntToString(slot) || UMS_LoadInt("Sight47_"+IntToString(slot))<=0) { DataTableSetString(true,"UMS.Block","Invalid vision slot "+key); return false; }',
            "        position=0;",
        ])
        if path in strict:
            check = galaxy("VisionPlacedCheck50")
            if recipes and path in recipes:
                expr = 'UMS_LoadInt("Sight47_"+IntToString(slot))'
                check = check.replace(expr+"<4", reject_recipe(expr, recipes[path]))
            lines.append(check)
        for var, extent in loops:
            lines.extend([
                f'        {var}=UMS_LoadInt(key+"{var}");',
                f'        if ({var}<0 || {var}>={extent} || libA55E0401_gf_GuiGet("I"+key+"{var}")!=IntToString({var})) {{ DataTableSetString(true,"UMS.Block","Invalid vision index "+key); return false; }}',
                f"        position=position*{extent}+{var};",
            ])
        lines.extend([
            '        if (position<=previous) { DataTableSetString(true,"UMS.Block","Repeated or unordered vision index "+key); return false; }',
            "        previous=position;",
            "        n+=1;",
            "    }",
        ])
    return "\n".join(lines)


def observe_vision(files,runtime,code,scripts,ids,lifecycle, *, declarations=None, proofs=None, placed=None):
    """Use one registration point for a local script and its lifted callbacks."""
    rows=[row for row in scripts.rows if row[1]=="revealer"]
    if declarations is not None:
        rows=[row for row in fields(declarations) if row[1]=="revealer"]
    external = getattr(scripts,"external_vision",{})
    bindings = []
    for path,kind,loops in scripts.rows:
        root=path.split("[",1)[0]
        if kind!="revealer" or root not in external:
            continue
        if len(loops)!=1 or not str(loops[0][1]).isdecimal() or int(loops[0][1])>16 or external[root] not in ids:
            return runtime,{}
        if not any(row[0]==path for row in rows):
            rows.append((path,kind,loops))
        bindings.append(f"    p=0; while (p<{loops[0][1]}) {{ UMSR47_Adopt({root}[p],p,RegionFromId({external[root]})); p+=1; }}")
    paths=[path for path,s in files.items() if "VisRevealer" in s or declarations is not None]
    if not paths:
        paths=[path for path,s in files.items() if "VisRevealArea" in s]
    if len(paths)!=1 or "VisRevealer" in code:
        return runtime,{}
    path=paths[0]
    source=files[path]
    table=bool(call_sites(source+"\n"+runtime,{"DataTableSetRevealer"},exclude_local=True)) if "DataTableSetRevealer" in source+runtime else False
    durations = [area_reveals(part, ids) for part in (source, runtime)]
    if None in durations:
        durations = [[], []]
    timed = any(durations)
    playable = [set(), set()]
    if not rows and not table:
        found = False
        for index, script in enumerate((source, runtime)):
            sites = anonymous_vision(script, ids)
            if sites is None:
                return runtime, {}
            found |= bool(sites)
            playable[index] = {pos for pos, _, name in sites if name=="RegionPlayableMap"}
        if not found and not timed:
            return runtime, {}
    if not table and "DataTableSetRevealer" in source+runtime:
        return runtime,{}
    include=re.search(r'(?m)^include\s+"TriggerLibs/[^"]+"[ \t]*$',source)
    # Other adapters share the prefix (e.g. generated marker teardown).
    # Reserve only identifiers actually declared by this adapter.
    modules=["VisionOwners","VisionState"]
    if timed:
        modules.append("VisionDuration50")
    if any(playable):
        modules.append("VisionPlayable")
    if table:
        modules.append("VisionTable")
    if bindings:
        modules.append("VisionAdopt")
    reserved=set(re.findall(r"\b(?:UMSR47_|umsr47|UMSR50_|umsr50)\w+", "\n".join(map(galaxy,modules))))
    used=set(re.findall(r"\b(?:UMSR47_|umsr47|UMSR50_|umsr50)\w+", (declarations or "")+source+"\n"+runtime))
    if (not include and declarations is None) or reserved.intersection(used):
        return runtime,{}
    original=_observe(source, playable[0], durations[0])
    workers=_observe(runtime, playable[1], durations[1])
    if original is None or workers is None or (not timed and not any(playable) and "UMSR47_VisRevealerCreate" not in original+workers):
        return runtime,{}
    if any(not str(size).isdecimal() for _,_,loops in rows for _,size in loops):
        return runtime,{}
    # Match placed identities before the dynamic fallback, even when both
    # refer to the current field. The short constructor cache may have expired.
    keys=[f"    if (area==RegionFromId({i})) {{ return {j}; }}" for j,i in enumerate(ids,4)]
    fallbacks=[]
    for field, (allowed, surfaces) in sorted(getattr(scripts,"mixed_regions",{}).items()):
        if "VisRevealerCreate/2/1" in surfaces and set(allowed)<=set(ids):
            fallbacks.append(f"    if (area=={field}) {{ return 2; }}")
    if fallbacks:
        keys.append("    if (UMSR49_MixedRecipe(area)==2) { return 2; }")
    hooks=galaxy("VisionOwners").replace("@placedKeys","\n".join(keys)).replace("@placedValues","\n".join(
        f"    if (recipe=={j}) {{ return RegionFromId({i}); }}" for j,i in enumerate(ids,4)
    ))
    if bindings:
        adopt=galaxy("VisionAdopt").replace("@bindings","\n".join(bindings))
        hooks=hooks.replace("void UMSR47_VisRevealerEnable(",adopt+"\nvoid UMSR47_VisRevealerEnable(")
        hooks=hooks.replace("    VisRevealerEnable(h,enabled);",
            "    if (h!=null && slot==0) { UMSR47_ExternalVision(); slot=UMSR47_Find(h); }\n    VisRevealerEnable(h,enabled);")
    from .vision_grids import inventory, readback
    entries = inventory(rows, proofs or {}, placed)
    recipes = {name: placed[name][1] for name,_,_ in entries if placed and name in placed}
    if any(map(needs_witness, recipes.values())):
        if any(n.startswith(("UMSR50_RememberRelease","umsr50Retired")) for n in used):
            return runtime,{}
        hooks = "void UMSR50_RememberRelease(revealer h);\n"+hook_release(hooks)
    if any(playable):
        hooks+="\n"+galaxy("VisionPlayable")
    if timed:
        hooks+="\n"+galaxy("VisionDuration50")
    if table:
        hooks+="\n"+galaxy("VisionTable")
    if fallbacks:
        # Hooks can precede map declarations. Keep field reads with the other
        # generated field code and only declare the callback in the early include.
        if "UMSR49_MixedRecipe" in (declarations or "")+source+runtime+code:
            return runtime,{}
        hooks="int UMSR49_MixedRecipe(region area);\n"+hooks
    header = ""
    if declarations is not None:
        # GUI maps place the generated worker include directly before the
        # first trigger. Never instrument earlier libraries or map helpers.
        files[path]=original
        header=hooks+"\n"
    else:
        offset=include.end()
        files[path]=original[:offset]+"\n"+hooks+"\n"+original[offset:]
    declarations="".join("    int "+v+";\n" for v in sorted(
        {"n","slot","count"} | {v for _,_,loops in rows for v,_ in loops}
    ))
    state=galaxy("VisionState").replace("    string key;",declarations+"    string key;")
    scripts.vision_recipes = recipes
    state = release_worker(entries, recipes)+state
    scripts.vision_grids = entries
    strict = {field for field,_,sites in entries if sites}
    state=state.replace("@saveFields",_fields(rows,True,strict,recipes))
    state=state.replace("@loadFields",_fields(rows,False,recipes=recipes)+"\n"+readback(entries,recipes))
    state=state.replace("@preflight",_preflight(rows,strict,recipes))
    if timed:
        state=state.replace("@checkTable", '@checkTable\n    if (!UMSR50_CheckDurations(total)) { DataTableSetString(true,"UMS.Block","Invalid vision deadlines"); return false; }')
        state=state.replace("@tableReady","    UMSR50_LoadDurations();\n@tableReady")
    state=state.replace("@tableStart","    umsr47SightReady=false;" if table else "")
    state=state.replace("@tableReady","    umsr47SightReady=true;" if table else "")
    state=state.replace("@checkTable","    if (!UMSR47_CheckSightTable(total)) { return false; }" if table else "")
    state=state.replace("@clearTable","    UMSR47_ClearTableSight();" if table else "")
    if bindings:
        lifecycle.capture.append("UMSR47_ExternalVision();")
        lifecycle.restore.append("UMSR47_ExternalVision();")
    lifecycle.capture.append("UMSR47_SaveVision();")
    if timed:
        lifecycle.capture.append("UMSR50_SaveDurations();")
    if table:
        lifecycle.capture.append("UMSR47_SaveTableSight();")
    lifecycle.restore.append("UMSR47_LoadVision();")
    if table:
        lifecycle.restore.append("UMSR47_LoadTableSight();")
    owners={shape(path):"Tracked revealer owner, region and enabled flag. Explored fog remains engine-owned." for path,_,_ in rows}
    if fallbacks:
        state="int UMSR49_MixedRecipe(region area) {\n"+"\n".join(fallbacks)+"\n    return 0;\n}\n"+state
    return header+state+workers,owners


def observe_map(files,runtime,code,scripts,ids,lifecycle, *, original=None):
    if (any("VisRevealer" in source for source in files.values()) or
            ("VisRevealerCreate" not in runtime+code and any("VisRevealArea" in s for s in files.values()))):
        # A script-only map lives in an editable include. Use the complete
        # original namespace, then compare it to all lifted code before hooks.
        placed = {}
        if original and "RegionEntireMap" in original and "VisRevealer" not in code:
            verified = verified_sources(original, scripts.rows, ids, (*files.values(),runtime))
            placed = {k:v for k,v in verified.items() if v[1]==1}
        runtime,owners=observe_vision(files,runtime,code,scripts,ids,lifecycle,placed=placed)
        return code,runtime,owners
    if "VisRevealerCreate" not in runtime+code and "VisRevealArea" not in runtime+code:
        return code,runtime,{}
    boundary=re.search(r"(?m)^bool gt_\w+_Func\s*\([^;\n]*\)\s*\{",code)
    if not boundary:
        return code,runtime,{}
    prefix=code[:boundary.start()]
    # Functions may create vision before the first trigger. Insert native-only
    # prototypes before those functions and leave the actual registry in the
    # generated workers. Do not edit imported library bodies.
    split=boundary.start()
    if "VisRevealer" in prefix or "VisRevealArea" in prefix:
        start=max(0,prefix.find("void libA55E0401_InitLib ("))
        offsets=[prefix.find(mark,start) for mark in ("// Global Structures","// Global Variables")]
        split=min([pos for pos in offsets if pos>=0],default=split)
        if "VisRevealer" in prefix[:split]:
            return code,runtime,{}
    scripts_view={"main":code[split:]}
    from .vision_grids import named_grids
    proofs = named_grids(code, scripts) if not files else {}
    # Continuation lowering moves trigger actions into workers and replaces
    # EventUnit() with a captured argument. Prove the complete author program
    # before lowering, then require matching lifecycle calls in the output.
    program = original if original is not None else "\n".join((code, *files.values()))
    placed = {}
    if "VisRevealerLastCreated" in program:
        placed = verified_sources(program, fields(prefix), ids, (scripts_view["main"], runtime),
                                  getattr(scripts, "motion_ids", ()))
    runtime,owners=observe_vision(scripts_view,runtime,"",scripts,ids,lifecycle,declarations=prefix,proofs=proofs,placed=placed)
    if not owners and "UMSR47_SaveVision();" not in lifecycle.capture:
        return code,runtime,{}
    headers=galaxy("VisionHeader") if split<boundary.start() else ""
    if headers and "void UMSR50_SaveDurations()" in runtime:
        headers+="\nvoid UMSR50_Reveal(int player,region area,fixed duration,bool cliffs);\n"
        headers+="void UMSR50_RevealPlayable(int player,region area,fixed duration,bool cliffs);\n"
    if headers and "revealer UMSR47_CreatePlayableVision(" in runtime:
        headers+="\nrevealer UMSR47_CreatePlayableVision(int player,region area);\n"
    if headers and "void UMSR47_SaveTableSight()" in runtime:
        headers+="\nvoid UMSR47_DataTableSetRevealer(bool shared,string name,revealer h);\n"
    return code[:split]+headers+scripts_view["main"],runtime,owners
