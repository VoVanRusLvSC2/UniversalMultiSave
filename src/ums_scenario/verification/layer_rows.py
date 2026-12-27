"""Cross-check packed image rows against their source-order and rank manifest."""
from collections import defaultdict

from ..presentation import binding_key


def verify_layers(stream, ends, rows, links, direct, known):
    fields = {}
    kinds = {r.split("\t")[2]: r.split("\t")[4].removeprefix("c_triggerControlType")
             for r in rows if r.startswith("RegisteredControl49\t")}
    groups = defaultdict(dict)
    bounds = {}
    for entry in rows:
        if not entry.startswith("LayerRow50\t"):
            continue
        _, kind, path, owner, low, high, order = entry.split("\t")
        key = binding_key(path, kind)
        if (kind != "Control" or path not in direct or "[" in owner or key in known
                or key in fields or links.get(key) != (path, owner)
                or not 0 <= int(low) < int(high) <= 512
                or bounds.setdefault(owner, (low, high)) != (low, high)):
            raise ValueError(f"Invalid image row {path}")
        columns = []
        for pair in order.split(","):
            seq, col = pair.split(":")
            ordinal = int(seq)
            suffix = "[i0]" if col == "-" else "[i0][i1]"
            if (not path.endswith(suffix) or path.count("[") != suffix.count("[")
                    or col in columns or ordinal in groups[owner]
                    or (col != "-" and not 0 <= int(col) < 512)):
                raise ValueError(f"Invalid image layer {pair} of {path}")
            groups[owner][ordinal] = key, path, col
            columns.append(col)
        domain = f"i0>={low}&&i0<{high}"
        if columns != ["-"]:
            domain += "&&(" + "||".join(f"i1=={j}" for j in columns) + ")"
        parent = binding_key(owner, "Dialog")
        fields[key] = (f'if((UMS_LoadInt(k+"Slot47")==2)!=(({domain})&&UMS_LoadInt("{parent}Slot47")==2)){{'
                       'DataTableSetString(true,"UMS.Block","Inconsistent image row "+k);returnfalse;}')
    if not groups:
        return fields
    bodies = {}
    for i, t in enumerate(stream[:-2]):
        if (t.text in ("UMS_AutoSave", "UMS_AutoPrepareFields", "UMSX_Prepare")
                or t.text.startswith(("UMSF50_Layers", "UMSX_Scalar"))) and stream[i+1].text == "(":
            start = ends[i+1]+1
            if stream[start].text == "{":
                if t.text in bodies:
                    raise ValueError(f"Duplicate row function {t.text}")
                bodies[t.text] = "".join(v.text for v in stream[start+1:ends[start]])
    for owner, slots in groups.items():
        low, high = bounds[owner]
        parent = binding_key(owner, "Dialog")
        guard = "UMSF50_Layers"+parent
        factory = "UMSX_Scalar"+parent
        init = bodies.get(factory, "")
        probe = bodies.get(guard, "")
        read = bodies.get("UMS_AutoSave", "")
        prepare = bodies.get("UMS_AutoPrepareFields", "")
        check = f'UMSL47_Owns(k,false,{owner})&&UMSL47_DialogLive({owner})&&!{guard}()'
        retire = f'{check}){{UMSL47_DialogDestroy({owner});{owner}=0;}}'
        if (set(slots) != set(range(len(slots))) or init.count(f"for(i0={low};i0<{high};i0+=1)") != 1
                or init.count("libNtve_gf_CreateDialogItem") != len(slots)
                or probe.count(f"inti0={low};while(i0<{high})") != 1
                or probe.count("i0+=1;") != 1 or read.count(check) != 1
                or prepare.count(retire) != 1 or prepare.find(factory+"();") < prepare.index(retire)):
            raise ValueError(f"Unverified layered factory {owner}")
        for key, path in {(key, path) for key, path, col in slots.values()}:
            # The direct claim supersedes a live-child guard only while both
            # generation stamps and the actual parent are checked at each stage.
            linked = (f'(UMSL47_Owns("{parent}",false,{owner})&&UMSL47_DialogLive({owner})'
                      f'&&UMSL47_ChildLive({path},{owner}))')
            owned = f"UMSL47_Owns(k,true,{path})"
            capture = f"if({owned}&&{linked}){{"
            reject = f"if(!{owned}||!{linked}){{"
            verify = f"UMSL48_OwnedReadback(k,{path},{owned}&&{linked})"
            if (read.count(capture) != 1 or prepare.count(reject) != 1
                    or prepare.count(capture) != 1 or bodies.get("UMSX_Prepare", "").count(verify) != 1):
                raise ValueError(f"Lost layer generation guard for {path}")
        for i in range(len(slots)):
            key, path, col = slots[i]
            target = path.replace("[i1]", f"[{col}]")
            slot = f'"{key}"+"_"+IntToString(i0)'
            if col != "-":
                slot += f'+"_"+IntToString({col})'
            claim = f"{target}=UMSL47_Claim({slot},true,UMSL47_DialogControlLastCreated());"
            check = f"if(!UMSL47_Owns({slot},true,{target})||!UMSL47_ChildLive({target},{owner})){{returnfalse;}}"
            ctor, sep, init = init.partition(claim)
            kind = kinds.get(path, "")
            if (not sep or kind not in {"Label", "Image", "Button"}
                    or ctor.count(f"libNtve_gf_CreateDialogItem{kind}({owner},") != 1
                    or ")<=0){" not in ctor or probe.count(check) != 1):
                raise ValueError(f"Wrong image order or link at {target}")
    return fields
