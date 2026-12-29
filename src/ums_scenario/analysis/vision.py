"""Find uniquely owned vision regions and emit one restore pass per field."""

import hashlib
import re

from ..source import clean, fields, shape


def regions(source):
    """Only track fixed region factories with a recoverable player argument."""
    code = clean(source)
    if "VisRevealerCreate" not in code or re.search(r"\bVisRevealerEnable\s*\(", code):
        return {}
    factory = re.compile(
        r"\bVisRevealerCreate\(\s*(\w+)\s*,\s*(RegionFromId\(\d+\)|RegionEntireMap\(\))\s*\);"
        r"\s*(gv_\w+(?:\.\w+)*)(?:\[(\w+)\])?\s*=\s*VisRevealerLastCreated\(\);"
    )
    recipes = {}
    for match in factory.finditer(code):
        player, area, base, index = match.groups()
        path = base + ("[i0]" if index else "")
        if (index and index != player) or (
            not index and (not player.isdecimal() or int(player) > 15)
        ):
            continue
        if path in recipes:
            recipes[path] = None
        else:
            recipes[path] = (player, area)
    result = {}
    for path, kind, loops in fields(source):
        if kind != "revealer" or not recipes.get(path):
            continue
        player, area = recipes[path]
        base = path.split("[")[0]
        if loops and (not path.endswith("[i0]") or int(loops[0][1]) > 32):
            continue
        # Reject aliases and additional writes. Deletion through LastCreated is
        # intercepted separately, since it can refer to any tracked field.
        uses = re.findall(
            r"(?m)^[ \t]*([^\n]*?\b" + re.escape(base) + r"\b[^\n]*)$", code
        )
        if sum("VisRevealerLastCreated" in s for s in uses) != 1 or any(
            "VisRevealerLastCreated" not in s and "VisRevealerDestroy" not in s
            for s in uses
        ):
            continue
        result[path] = (int(loops[0][1]) if loops else 0, player, area)
    return result


def emit(recipes, transformed, lifecycle):
    """Restore only verified observers. Never guess whether an opaque handle is live."""
    if not recipes:
        return "", {}
    code = clean(transformed)
    if re.search(r"\bVisRevealerDestroy\s*\(", code):
        # A callback couldn't be converted. Forward the observed calls and keep
        # the original unsupported classification for the entire family.
        if "UMSR_DropVision(" in code:
            return (
                "// Forward releases when other writes cannot be observed.\n"
                "void UMSR_DropVision(revealer h) { if (h!=null) { VisRevealerDestroy(h); } }\n"
            ), {}
        return "", {}
    drop = [
        "// Retire the matching owner even when the map used LastCreated.",
        "void UMSR_DropVision(revealer h) {",
        "    int i;",
        "    if (h==null) { return; }",
    ]
    save = [
        "// Persist live vision only. Engine handles never enter the bank.",
        "void UMSR_SaveVision() {",
        "    int i;",
        "    int mask;",
    ]
    load = [
        "// Remove future regions and recreate missing ones for mapped owners.",
        "void UMSR_LoadVision() {",
        "    int i;",
        "    int p;",
        "    int mask;",
        "    int target;",
    ]
    managed = {}
    for path, (size, player, area) in recipes.items():
        key = '"Vision' + hashlib.sha256((path + area).encode()).hexdigest()[:16] + '"'
        field = path.replace("[i0]", "[i]")
        if size:
            for body in (drop, save, load):
                if body is save:
                    body.append("    mask=0;")
                if body is load:
                    body.extend([f"    mask=UMS_LoadInt({key});", "    target=0;"])
                body.extend(["    i=0;", f"    while (i<{size}) {{"])
            drop.append(f"        if ({field}==h) {{ {field}=null; }}")
            save.append(f"        if ({field}!=null) {{ mask=mask | (1<<i); }}")
            load.extend(
                [
                    "        if ((mask & (1<<i))!=0) {",
                    "            p=UMS_GetMappedPlayer(i);",
                    f'            if (p<0 || p>={size} || (p==0 && i!=0)) {{ DataTableSetString(true,"UMS.Block","Invalid vision owner"); return; }}',
                    "            target=target | (1<<p);",
                    "        }",
                ]
            )
            for body in (drop, save, load):
                body.extend(["        i+=1;", "    }"])
            save.append(f"    UMS_SaveInt({key},mask);")
            load.extend(["    i=0;", f"    while (i<{size}) {{"])
            pad, wanted, owner = "        ", "(target & (1<<i))!=0", "i"
        else:
            drop.append(f"    if ({field}==h) {{ {field}=null; }}")
            save.append(f"    UMS_SaveBool({key},{field}!=null);")
            # A scalar slot does not identify its current owner after a seat swap.
            load.append(
                f"    if ({field}!=null) {{ VisRevealerDestroy({field}); {field}=null; }}"
            )
            load.append(f"    p=UMS_GetMappedPlayer({player});")
            if player != "0":
                load.append(
                    f'    if (UMS_LoadBool({key}) && p<=0) {{ DataTableSetString(true,"UMS.Block","Invalid vision owner"); return; }}'
                )
            pad, wanted, owner = "    ", f"UMS_LoadBool({key})", "p"
        load += [
            pad + f"if ({wanted}) {{",
            pad
            + f"    if ({field}==null) {{ {field}=VisRevealerCreate({owner},{area}); }}",
            pad
            + f'    if ({field}==null) {{ DataTableSetString(true,"UMS.Block","Cannot restore vision "+{key}); }}',
            pad
            + f"}} else if ({field}!=null) {{ VisRevealerDestroy({field}); {field}=null; }}",
        ]
        if size:
            load.extend(["        i+=1;", "    }"])
        managed[shape(path)] = (
            "Tracked creation and release for "
            + area
            + ". Explored fog is engine-owned."
        )
    drop.extend(["    VisRevealerDestroy(h);", "}"])
    lifecycle.capture.append("UMSR_SaveVision();")
    lifecycle.restore.append("UMSR_LoadVision();")
    return "\n".join([*drop, *save, "}", *load, "}", ""]), managed


def presentation_owners(original, transformed, repaint, markers, marker_source="", excluded=(), *, clocks=None, workers="", verified=None):
    """Credit a handle family only if all actual slots have matching lifetime hooks."""
    # Collect evidence for this exact worker build. A later pass may omit
    # a factory or a readback, invalidating a former success.
    if verified is not None:
        verified.clear()
    source = clean(original)
    final = clean(transformed)
    actors = set(
        re.findall(
            r"(gv_\w+(?:\.\w+|\[\d+\])*)\s*=\s*(?:libNtve_gf_)?ActorLastCreated\(\)",
            clean(repaint),
        )
    )
    result = {}
    for kind, slots in (("actor", actors), ("Ping", set(markers))):
        for family in {shape(s) for s in slots}:
            path = re.escape(family).replace(r"\[\]", r"\[[^\]\n]+\]")
            uses = re.findall(r"\b" + path + r"(?!\w)", source)
            # Ignore the editor's invalid-id array initializer, never a dynamic use.
            if kind == "Ping":
                source_mask = re.sub(
                    r"\b" + path + r"\s*=\s*c_invalidPingId\s*;", "", source
                )
                uses = re.findall(r"\b" + path + r"(?!\w)", source_mask)
            covered=set(uses).issubset(slots)
            if not covered and kind=="Ping" and re.fullmatch(r"gv_\w+\[\]",family):
                base=family[:-2]
                size=re.findall(r"\bint\[(\d+)\]\s+"+base+r"\s*;",source)
                # A dynamic read is covered only when the recipe table is
                # exhaustive for the actual declared dimension.
                covered=len(size)==1 and 1<=int(size[0])<=64 and all(
                    f"{base}[{i}]" in slots for i in range(int(size[0]))
                )
            if not uses or not covered:
                continue
            if kind == "Ping":
                drops = re.findall(r"PingDestroy\(\s*(" + path + r")\s*\)", source)
                # Worker event getters are lowered to captured frame variables.
                def releases(value):
                    n=final.count(f"PingDestroy({value}); {value}=0;")
                    match=re.fullmatch(r"(gv_\w+)\[(.+)\]",value)
                    if match:
                        base,cursor=match.groups()
                        captured=re.sub(r"\b(EventPlayer|EventUnit(?:TargetUnit)?)\(\)",r"uw\1",cursor)
                        for expr in {cursor,captured}:
                            n+=final.count(f"UMSR47_Drop_{base}({expr});")
                    return n
                if any(releases(v)<drops.count(v) for v in set(drops)):
                    continue
                import hashlib
                key="Marker"+hashlib.sha256(family.encode()).hexdigest()[:16]
                members={field for field in slots if shape(field)==family}
                strict=family.split("[")[0].split(".")[0] not in excluded
                for field in members:
                    token="Marker"+hashlib.sha256(field.encode()).hexdigest()[:16]
                    if (f'"Persistent marker mismatch {token}"' not in marker_source
                            or f'UMS_PingState("{token}",{field},false);' not in marker_source
                            or f'UMS_PingState("{token}",{field},true);' not in marker_source):
                        strict=False
                        break
                if family in slots and f'"Timed marker mismatch {key}"' in marker_source:
                    spec=(clocks or {}).get(family,())
                    if len(spec)==3 and family not in excluded:
                        from ..compiler.marker_clocks import render
                        if (all(render(t,family,spec) in workers for t in ("MarkerSeries50","MarkerClock50"))
                                and all(render(t,family,spec) in marker_source for t in
                                        ("MarkerClockSave50","MarkerClockRestore50","MarkerSeriesIO50","MarkerSeriesCheck50"))
                                and f"UMSM50_Resolve{key}(uwMarkerSerial,{family})" in workers
                                and f"UMSM50_Valid{key}()" in marker_source
                                and f"UMSM50_History{key}(true)" in marker_source
                                and f"UMSM50_History{key}(false)" in marker_source):
                            if verified is not None:
                                verified.add(family)
                            result[family] = ("Checked marker generations. Active and displaced slots, "
                                              "remaining game time, worker identities and position readback.")
                            continue
                    result[family] = ("Timed marker properties checked. Earlier generations unverified" if spec else
                                      "Timed marker properties checked. Remaining expiry clock unverified")
                    continue
                if strict and verified is not None:
                    verified.add(family)
                result[family] = ("Checked permanent marker with static model and scoped destruction"
                                  if strict else "Persistent objective marker factories and tracked destruction")
            elif all(f"{v}=null;" in final for v in uses):
                result[family] = (
                    "Observed actor templates and destruction. Animation phase is estimated."
                )
    return result
