"""Inventory generated continuation functions in a packed, local test revision."""
import argparse
import re
from collections import Counter
import json
from pathlib import Path
import sys
import tempfile

sys.path.insert(0,str(Path(__file__).resolve().parents[1] / "src"))
from map_io.archive import stage_map
from ums_scenario.frontend.recovery_ast import verify_worker
from ums_scenario.parser.lexer import tokens, pairs
from ums_scenario.presentation import binding_key
from ums_scenario.analysis.actions import ACTION_IDS
if __package__:
    from .check_player_images import verify_player_images
    from .check_choices import verify_choices
    from .check_circle_events import verify_circles
    from .check_window_presets import verify_presets
    from .check_unit_events import game_source
    from .check_panel_owners import verify_panels
    from .check_scalar_widgets import scalar_widgets, verify_widget_preflight, verify_scalar_widgets, verify_source_claims, verify_inherited_labels, verify_image_pairs
else:
    from check_player_images import verify_player_images
    from check_choices import verify_choices
    from check_circle_events import verify_circles
    from check_window_presets import verify_presets
    from check_unit_events import game_source
    from check_panel_owners import verify_panels
    from check_scalar_widgets import scalar_widgets, verify_widget_preflight, verify_scalar_widgets, verify_source_claims, verify_inherited_labels, verify_image_pairs


def dialog_callbacks(rows):
    callbacks=set()
    for line in rows:
        kind, *fields = line.split("\t")
        prefix={"DialogLifetime":"UMSX_Retire", "ChildRebind":"UMSX_Child"}.get(kind)
        if not prefix:
            continue
        if len(fields)<2 or fields[0] != ("Control" if kind=="ChildRebind" else "Dialog"):
            raise ValueError(f"Malformed {kind} report")
        name=prefix+binding_key(fields[1],fields[0])
        if name in callbacks:
            raise ValueError(f"Duplicate dialog binding {name}")
        callbacks.add(name)
    return callbacks


def verify_dialogs(stream, ends, callbacks):
    # A different callback, comment, prototype, string or duplicate body must
    # never satisfy a report row. Require a call from the generated prepare pass.
    bodies=Counter()
    calls=Counter()
    prepare_end=-1
    for i, t in enumerate(stream[:-3]):
        if i and t.text=="UMS_AutoPrepareFields" and stream[i-1].text=="void" and stream[i+1].text=="(":
            brace=ends[i+1]+1
            if stream[brace].text=="{":
                prepare_end=ends[brace]
        if t.text not in callbacks or stream[i+1].text!="(" or stream[i+2].text!=")":
            continue
        if i and stream[i-1].text=="void" and stream[i+3].text=="{":
            if ends[i+3]==i+4:
                raise ValueError(f"Empty dialog callback {t.text}")
            bodies[t.text]+=1
        elif i<prepare_end and stream[i+3].text==";" and stream[i-1].text!="void":
            calls[t.text]+=1
    for name in sorted(callbacks):
        if bodies[name]!=1 or calls[name]!=1:
            raise ValueError(f"Dialog binding {name} has {bodies[name]} definitions and {calls[name]} prepare calls")


def widget_factories(rows):
    factories={}
    for line in rows:
        kind,*fields=line.split("\t")
        if kind!="WidgetFactory":
            continue
        if len(fields)<2 or fields[0] not in ("Dialog","Control"):
            raise ValueError("Malformed WidgetFactory report")
        key='"'+binding_key(fields[1],fields[0])+'"'
        if key in factories:
            raise ValueError("Duplicate WidgetFactory "+key)
        default = "DialogCreate" if fields[0]=="Dialog" else "libNtve_gf_CreateDialogItemImage"
        constructor = fields[3] if len(fields)>3 else default
        if fields[0]=="Dialog" and constructor!="DialogCreate" or fields[0]=="Control" and constructor not in {
                "libNtve_gf_CreateDialogItem" + kind for kind in ("Button","CheckBox","Image","Label")}:
            raise ValueError(f"Unknown UI constructor {constructor}")
        factories[key]=(fields[0],fields[1],constructor)
    return factories


def verify_claims(sources, factories, rows=()):
    # The original editable include and the restore pass must use the
    # very same field, subscript and key. Ignore comments and literals.
    from ums_scenario.verification.widget_factory import check_borrowed_sources
    borrowed = {'"'+key+'"': [t.text for t in tokens(path)] for row in rows
                if row.startswith("BorrowedControl48\t") for _,path,key in [row.split("\t")]}
    seen_borrowed = set()
    anonymous = {line.split("\t")[1] for line in rows if line.startswith("AnonymousWidget48\t")}
    if not anonymous.issubset({path for _,path,_ in factories.values()}):
        raise ValueError("Anonymous control missing from UI factory manifest")
    expected={key[:-1]+'_"': info for key,info in factories.items()}
    found=Counter()
    for source in sources:
        if "UMSL47_Claim" not in source:
            continue
        stream=[t.text for t in tokens(source)]
        if borrowed:
            check_borrowed_sources(stream, borrowed, seen_borrowed)
        for i,name in enumerate(stream[:-9]):
            if name!="UMSL47_Claim" or stream[i+2] not in expected:
                continue
            key,slot=stream[i+2],stream[i+6]
            kind,path,_=expected[key]
            target=[t.text for t in tokens(path.replace("[i0]",f"[{slot}]"))]
            args=["(",key,"+","IntToString","(",slot,")",",",str(kind=="Control").lower(),",",*target,")",";"]
            if stream[i+1:i+1+len(args)]!=args:
                raise ValueError(f"Incorrect UI slot claim {key}")
            if path in anonymous:
                from ums_scenario.verification.widget_factory import verify_anonymous_call
                verify_anonymous_call(stream, i, target, expected[key][2])
            found[key]+=1
    if seen_borrowed != set(borrowed):
        raise ValueError("Missing borrowed UI ownership claim")
    if found!=Counter(expected.keys()):
        raise ValueError("Missing or repeated source UI ownership claim")


def verify_factories(stream, ends, factories):
    # Limit proof to the restore loop associated with this bank key.
    found=Counter()
    for i, token in enumerate(stream[:-2]):
        if token.text!="UMS_AutoPrepareFields" or stream[i+1].text!="(":
            continue
        start=ends[i+1]+1
        if stream[start].text!="{":
            continue
        stop=ends[start]
        for j in range(start+2,stop):
            key=stream[j].text
            if key not in factories or stream[j-1].text!="=":
                continue
            kind,path,constructor=factories[key]
            child=kind=="Control"
            target=[t.text for t in tokens(path)]
            required={"UMS_LoadBool","UMSL47_Widget","UMS_LoadInt","UMSL47_Claim","UMSL47_Owns",
                      "UMSL47_DialogControlDestroy" if child else "UMSL47_DialogDestroy",
                      constructor,
                      "UMSL47_DialogControlLastCreated" if child else "UMSL47_DialogLastCreated",
                      "UMSL47_ChildLive" if child else "UMSL47_DialogLive"}
            calls=Counter()
            for n in range(j+1,stop-1):
                if stream[n].text==stream[j-2].text and stream[n+1].text=="=":
                    break
                if stream[n+1].text=="(":
                    name=stream[n].text
                    if name=="UMSX_"+constructor:
                        name=constructor
                    if name==constructor:
                        lhs=[t.text for t in stream[n-len(target)-1:n]]
                        if lhs!=target+["="]:
                            raise ValueError(f"Wrong widget creation target for {key}")
                    calls[name]+=1
            if not required.issubset(calls) or calls[constructor]!=1:
                raise ValueError(f"Incomplete widget factory {key}: {sorted(required-set(calls))}")
            found[key]+=1
    if found!=Counter(factories.keys()):
        raise ValueError("Missing or repeated widget factory in prepare")


def verify_click_index(stream, ends, rows=()):
    """Match the emitted lookup and every refresh registration by token identity."""
    from ums_scenario.compiler.frames import CONTROL_INDEX
    names = [t.text for t in stream]
    definitions = [i for i, name in enumerate(names) if name=="UMSW_Track" and i and names[i-1]=="void"]
    if not definitions:
        if "UMSW_ResetButtons" in names or "UMSW_Track" in names:
            raise ValueError("Missing click index definition")
        return 0
    from ums_scenario.presentation import index_table_names
    def matches(source):
        expected = [t.text for t in tokens(source)]
        offset = definitions[0]-expected.index("UMSW_Track")
        return offset>=0 and names[offset:offset+len(expected)]==expected
    if len(definitions)!=1 or not (matches(CONTROL_INDEX) or matches(index_table_names(CONTROL_INDEX))):
        raise ValueError("Noncanonical click index")
    starts = [i+3 for i, name in enumerate(names) if name=="UMS_AutoRefresh"
              and i and names[i-1]=="void" and names[i+1:i+4]==["(",")","{"]]
    if len(starts)!=1:
        raise ValueError("Missing or repeated refresh for click index")
    start, = starts
    body = range(start+1,ends[start])
    resets = [i for i in body if names[i]=="UMSW_ResetButtons"]
    if len(resets)!=1 or names[resets[0]+1:resets[0]+4]!=["(",")",";"]:
        raise ValueError("Missing or repeated click index reset")
    tracked = set()
    for i in body:
        if names[i]!="UMS_RegisterControl":
            continue
        close = ends[i+1]
        args = names[i+1:close+2]
        if args==["(","k",",","0",")",";"]:
            continue
        after = close+2
        if (i<resets[0] or names[after]!="UMSW_Track"
                or names[after+1:after+1+len(args)]!=args):
            raise ValueError(f"Unpaired refresh binding at line {stream[i].line}")
        tracked.add(after)
    extras = {i for i in body if names[i]=="UMSW_Track"} - tracked
    indexed = {tuple(t.text for t in tokens(path)): binding_key(path, "Control")
               for row in rows if row.startswith("IndexedWidget48\t")
               for _, path, parent, *_ in [row.split("\t")] if parent != "-"}
    for row in rows:
        if row.startswith("BorrowedControl48\t"):
            _, path, key = row.split("\t")
            if key != binding_key(path, "Control"):
                raise ValueError(f"Incorrect worker control key {path}")
            indexed[tuple(t.text for t in tokens(path))] = key
    pending = set(indexed)
    for i in sorted(extras):
        field = tuple(names[i+4:ends[i+1]])
        if field not in indexed:
            continue
        key = indexed[field]
        guard = ["k","=",f'"{key}"']
        for axis in range(field.count("[")):
            guard.extend(["+",'"_"',"+","IntToString","(",f"i{axis}",")"])
        guard.extend([";","if","(","UMSL47_Owns","(","k",",","true",",",*field,")",")","{"])
        if (field not in pending or i < resets[0] or names[i-len(guard):i] != guard
                or names[i+1:i+4] != ["(","k",","] or names[ends[i+1]+1:ends[i+1]+3] != [";","}"]):
            raise ValueError(f"Unverified indexed control binding {key}")
        pending.remove(field)
        tracked.add(i)
    if pending:
        raise ValueError("Missing indexed control binding")
    extras -= tracked
    if extras or "UMSL_GridInput" in names:
        grid_fields = {tuple(names[i+4:ends[i+1]-2]) for i, name in enumerate(names)
                       if name=="UMSL_Grid" and names[i+1:i+4]==["(","k",","]
                       and names[ends[i+1]-2:ends[i+1]]==[",","true"]}
        for i in extras:
            field = names[i+4:ends[i+1]]
            guard = ["if","("]+field+[">","0",")","{"]
            if (i<resets[0] or names[i+1:i+4]!=["(","k",","] or tuple(field) not in grid_fields
                    or names[i-len(guard):i]!=guard):
                raise ValueError("Unexpected click binding during refresh")
            tracked.add(i)
        if Counter(tuple(names[i+4:ends[i+1]]) for i in extras)!=Counter(grid_fields):
            raise ValueError("Missing or repeated grid click binding")
    return len(tracked)


def verify_shared_ui(stream, ends, rows):
    """Check each shared handle against all four emitted functions in the packed script."""
    claims = {}
    special = {}
    captions = set()
    owner_checks = {}
    factories = {}
    labels = {}
    for line in rows:
        if line.startswith("SharedOwnerCheck\t"):
            _, _, field, owner = line.split("\t")
            if field in owner_checks:
                raise ValueError(f"Duplicate shared owner check {field}")
            owner_checks[field] = owner
        if line.startswith("SharedCaption\t"):
            _, _, field, _ = line.split("\t")
            if field in captions:
                raise ValueError(f"Duplicate shared caption {field}")
            captions.add(field)
        if line.startswith("SharedLabels\t"):
            _, _, field, count = line.split("\t")
            if field in labels or int(count)<1:
                raise ValueError(f"Bad shared label count {field}")
            labels[field] = int(count)
        if line.startswith("SharedFactory\t"):
            _, kind, field, parent, creator = line.split("\t")
            if field in factories:
                raise ValueError(f"Duplicate shared constructor {field}")
            factories[field] = (kind, parent, creator)
    for line in rows:
        if not line.startswith("SharedUI\t"):
            continue
        _, kind, field, _ = line.split("\t", 3)
        key = '"' + binding_key(field, kind) + '"'
        if field in factories:
            if kind=="Dialog" and field.startswith("umsHost47") and line.endswith("\tDerived parent"):
                special[field] = "host"
            if kind=="Dialog" and line.endswith("\tNamed parent") and field.startswith("gv_"):
                special[field] = "named"
            if kind=="Control" and line.endswith("\tSingle sibling") and (factories[field][1].startswith("umsHost47")
                    or special.get(factories[field][1])=="named"):
                special[field] = "child"
        if key in claims or kind not in ("Dialog", "Control") or (not field.endswith("[i0]") and special.get(field) not in ("child","named")):
            raise ValueError(f"Bad shared UI claim {field}")
        claims[key] = (kind, field)
    if any(field not in factories or special.get(field)!="child" for field in captions):
        raise ValueError("Shared caption without scalar factory")
    for field, owner in owner_checks.items():
        if (field not in factories or factories[field][:2]!=("Control",owner.removesuffix("[i0]"))
                or owner not in factories or factories[owner][0]!="Dialog"):
            raise ValueError(f"Bad shared control owner {field}")
    if labels.keys() - factories.keys():
        raise ValueError("Shared label without factory")
    if any((kind, field) not in claims.values() for field, (kind, _, _) in factories.items()):
        raise ValueError("Shared factory without checkpoint routing")
    if not claims:
        return 0
    words = [token.text for token in stream]
    definitions = {}
    prepared = set()
    for i, word in enumerate(words):
        if (word.startswith(("UMSF47_Shared","UMSF47_Labels","UMSF47_Probe","UMSF47_Caption","UMSF48_Owner")) and words[i+1:i+2]==["("]
                and words[i-1] in ("int","bool")):
            brace = ends[i+1]+1
            if word in definitions or words[brace]!="{":
                raise ValueError(f"Invalid shared factory {word}")
            definitions[word] = "".join(words[brace:ends[brace]])
    phases = {"UMS_AutoRefresh", "UMS_AutoCheckFields", "UMS_AutoSave", "UMS_AutoPrepareFields"}
    seen = Counter()
    dimensions = {}
    for i, fn in enumerate(words):
        if fn not in phases or words[i+1:i+2] != ["("]:
            continue
        brace = ends[i+1]+1
        if words[brace] != "{":
            continue
        stop = ends[brace]
        keys = [j for j in range(brace+3, stop) if words[j-2]=="=" and words[j-1].startswith('"A')]
        for pos, j in enumerate(keys):
            key = words[j-1]
            if key not in claims:
                continue
            kind, field = claims[key]
            section = words[j+1:keys[pos+1]-3 if pos+1<len(keys) else stop]
            block = "".join(word.removeprefix("umsLocal_").rstrip("_")
                            if re.fullmatch(r"umsLocal_(k|p|mask|i0)_*", word) else word
                            for word in section)
            scan = re.match(r"mask=0;p=0;i0=0;while\(i0<(\d+)\)", block)
            host = special.get(field)=="host"
            if host:
                probe = "UMSF47_Probe"+key.strip('"')
                proof = definitions.get(probe, "")
                if (probe not in words[max(brace,j-60):j] or "candidate!=owner" not in proof
                        or "DialogControlGetDialog(" not in proof):
                    raise ValueError(f"Missing shared parent probe {field}")
            if host and fn=="UMS_AutoCheckFields":
                for child, (_, owner, _) in factories.items():
                    if owner+"[i0]"==field and "DialogControlGetDialog("+child.replace("[i0]","[slot]")+")" not in proof:
                        raise ValueError(f"Missing child owner read {child}")
                dimensions[key] = 1
                expected = ['UMS_LoadInt("'+binding_key(child,"Control")+'Slots47")>1'
                            for child, (_, owner, _) in factories.items() if owner+"[i0]"==field]
            else:
                if (not scan or not (int(scan[1])==1 if field in special else 2 <= int(scan[1]) <= 30)
                        or dimensions.setdefault(key, int(scan[1])) != int(scan[1])):
                    raise ValueError(f"Inconsistent shared UI dimensions {field} in {fn}")
                expected = ["p="+field+";", "mask=mask|(1<<i0);", "p!="+field]
            if field in owner_checks and fn in ("UMS_AutoSave","UMS_AutoCheckFields"):
                helper = "UMSF48_Owner"+key.strip('"')
                proof = definitions.get(helper,"")
                target = owner_checks[field].replace("[i0]","[slot]")
                if ("owner="+target+";" not in proof or "returnowner>0&&DialogControlGetDialog(id)==owner;" not in proof):
                    raise ValueError(f"Missing shared owner read {field}")
                expected.append("if(p>0&&!"+helper+"(p))")
            if fn == "UMS_AutoRefresh":
                expected.append("UMS_Register"+kind+"(k,p);")
            elif fn == "UMS_AutoSave":
                expected.append('UMS_SaveInt(k+"Slots47",mask+1);')
                if kind == "Control":
                    expected.append("UMSX_Control(k,p,true);")
            else:
                expected.extend(['mask=UMS_LoadInt(k+"Slots47")-1;', "mask>="+str(1<<dimensions[key])])
                if field in factories:
                    _, parent, creator = factories[field]
                    factory = "UMSF47_Shared" + key.strip('"')
                    source = definitions.get(factory, "")
                    if "id="+creator+"(" not in source or "if(id<=0){return0;}" not in source:
                        raise ValueError(f"Missing guarded shared constructor {field}")
                    if field in captions and fn=="UMS_AutoCheckFields":
                        helper = "UMSF47_Caption"+key.strip('"')
                        proof = definitions.get(helper, "")
                        expected.append("mask>0&&!"+helper+"()")
                        if ('StringToText("")' not in source or 'UMSX_BankKeyExists(' not in proof
                                or '"NameT"+record+"Prop16"' not in proof or 'UMS_LoadInt(record+"Prop")&16' not in proof
                                or key[:-1]+'u"+IntToString(seat)' not in proof or "returnfound;" not in proof):
                            raise ValueError(f"Missing shared caption journal proof {field}")
                    if kind=="Control":
                        named = special.get(parent)=="named"
                        parent_field = parent if named else parent+"[i0]"
                        if (parent_field not in factories or "owner="+parent+(";" if named else "[slot]") not in source
                                or source.count("DialogControlGetDialog(id)!=owner")!=2):
                            raise ValueError(f"Missing shared parent proof {field}")
                        if fn=="UMS_AutoCheckFields":
                            expected.append('UMS_LoadInt("'+binding_key(parent_field,"Dialog")+'Slots47")<=1')
                        elif parent_field not in prepared:
                            raise ValueError(f"Shared control before parent {field}")
                    if fn=="UMS_AutoPrepareFields":
                        expected.append("p="+factory+"(p);")
                        if kind=="Dialog":
                            expected.extend(["umsSharedNew47=0;", "umsSharedNew47=p;"])
                        if field in labels:
                            helper = "UMSF47_Labels" + key.strip('"')
                            body = definitions.get(helper, "")
                            if (body.count("UMSX_libNtve_gf_CreateDialogItemLabel(owner,") != labels[field]
                                    or body.count("DialogControlGetDialog(id)!=owner") != labels[field]):
                                raise ValueError(f"Missing guarded shared labels {field}")
                            expected.append("umsSharedNew47>0&&!"+helper+"(umsSharedNew47)")
                        prepared.add(field)
                if fn=="UMS_AutoPrepareFields" or field not in factories:
                    expected.append("mask!=0&&p<=0")
                if fn == "UMS_AutoPrepareFields":
                    expected.extend(["(mask&(1<<i0))!=0", field+"=p;", field+"=c_invalidDialog"])
                    if kind == "Control":
                        expected.append("UMSX_Control(k,p,false);")
            for pattern in expected:
                if pattern not in block:
                    raise ValueError(f"Missing shared UI operation {field} in {fn}: {pattern}")
            seen[key,fn] += 1
    for key, (_, field) in claims.items():
        for fn in phases:
            if seen[key,fn] != 1:
                raise ValueError(f"Expected one shared UI route {field} in {fn}")
    return len(claims)


def verify_stock_panels(stream, ends, rows):
    """Match live sampling and deferred readback to the same checkpoint key."""
    owned={line.split("\t")[2] for line in rows if line.startswith("OwnedPosition\tControl\t")}
    claimed=[line.split("\t")[2] for line in rows if line.startswith(("StockPosition\tControl\t","StagedPosition\tControl\t","OwnedPosition\tControl\t"))]
    native={line.split("\t")[2] for line in rows if line.startswith("LiveControl48\tControl\t")}
    missing=native.difference(claimed)
    if missing:
        raise ValueError(f"Native controls without placement checks: {sorted(missing)}")
    if not claimed:
        return 0
    keys={f'"{binding_key(field,"Control")}"':field for field in claimed}
    if len(keys)!=len(claimed):
        raise ValueError("Duplicate stock panel claim")
    words=[t.text for t in stream]
    seen=Counter()
    links={}
    for key,field in keys.items():
        if field in owned:
            suffix="".join(f'+"_"+IntToString({idx})' for idx in re.findall(r"\[(i\d+)\]",field))
            links[key+suffix+",0,"+field]=(field,"link")
            links[key+suffix+",0,0"]=(field,"clear")
    for i,fn in enumerate(words):
        if fn not in ("UMS_AutoSave","UMSX_Prepare","UMS_AutoPrepareFields") or words[i+1:i+2]!=["("]:
            continue
        brace=ends[i+1]+1
        if words[brace]!="{":
            continue
        drained=False
        field=None
        started=False
        for j in range(brace+1,ends[brace]):
            if words[j]=="UMSX_StockPosition47":
                started=True
            if words[j]=="UMSX_Key" and fn!="UMSX_Prepare" and words[j+1]=="(":
                binding=links.get("".join(words[j+2:ends[j+1]]))
                if binding:
                    if fn=="UMS_AutoSave" and started:
                        raise ValueError(f"Late placement binding for {binding[0]}")
                    seen[binding,fn]+=1
            if fn=="UMS_AutoPrepareFields":
                continue
            if words[j]=="UMSX_EndLayout":
                drained=True
            if words[j]=="k" and words[j+1]=="=":
                field=keys.get(words[j+2])
                if field:
                    indices=re.findall(r"\[(i\d+)\]",field)
                    suffix=[]
                    for idx in indices:
                        suffix.extend(["+",'"_"',"+","IntToString","(",idx,")"])
                    suffix.append(";")
                    if words[j+3:j+3+len(suffix)]!=suffix:
                        raise ValueError(f"Incorrect stock panel index for {field}")
            if not field or words[j] not in ("UMSX_StockPosition47","UMSX_Control","UMSL47_Widget","UMSX_CheckStock47"):
                continue
            args="".join(words[j+2:ends[j+1]])
            if words[j]=="UMSX_StockPosition47" and fn=="UMS_AutoSave" and args==field:
                seen[field,"sample"]+=1
            writer=("UMSL47_Widget",f"k,{field},true,true") if field in owned else ("UMSX_Control",f"k,{field},true")
            if fn=="UMS_AutoSave" and (words[j],args)==writer and seen[field,"sample"]==1:
                seen[field,"write"]+=1
            if words[j]=="UMSX_CheckStock47" and fn=="UMSX_Prepare" and drained and args==f"k,{field}":
                seen[field,"check"]+=1
    for binding in links.values():
        for phase in ("UMS_AutoSave","UMS_AutoPrepareFields"):
            if seen[binding,phase]!=1:
                raise ValueError(f"Invalid placement {binding} in {phase}")
    for field in claimed:
        for phase in ("sample","write","check"):
            if seen[field,phase]!=1:
                raise ValueError(f"Expected one stock panel {phase} for {field}")
    return len(keys)


def verify_library_dispatches(stream, ends, rows):
    """Match map start/stop sites and the resume host of each adopted callback."""
    requested = {}
    for row in rows:
        if not row.startswith("LibraryDispatch\t"):
            continue
        _, steps, handle, detail = row.split("\t", 3)
        info = re.fullmatch(r"owner (\d+), (\d+) starts, (\d+) stops, .*", detail)
        if not info or handle in requested or not int(steps):
            raise ValueError(f"Bad library dispatch claim {handle}")
        owner, starts, stops = info.groups()
        requested[handle] = (owner, int(steps), int(starts), int(stops))
    if not requested:
        return 0
    hosts = {"UMSW_Library"+v[0]: k for k,v in requested.items()}
    if len(hosts) != len(requested):
        raise ValueError("Shared library dispatch slot")
    words = [token.text for token in stream]
    bodies = {}
    actual = Counter()
    for i, name in enumerate(words):
        if name in requested and words[i-2:i] in (["TriggerExecute","("],["TriggerStop","("],
                                                 ["UMSX_TriggerStop","("]):
            raise ValueError(f"Unconverted library call {name}")
        if name in hosts:
            if words[i-2:i] == ["TriggerExecute","("]:
                actual[hosts[name],"start"] += 1
            if words[i-2:i] in (["TriggerStop","("],["UMSX_TriggerStop","("]):
                actual[hosts[name],"stop"] += 1
        if not name.startswith("UMSW_") or words[i+1:i+2]!=["("]:
            continue
        head = ends[i+1]+1
        if words[head:head+1]==["{"]:
            if name in bodies:
                raise ValueError(f"Duplicate library runtime function {name}")
            bodies[name] = "".join(words[head+1:ends[head]])
    for handle, (owner, steps, starts, stops) in requested.items():
        host = "UMSW_Library"+owner
        entry = "UMSW_LibraryEntry"+owner
        slot = f"uwMap[{owner}]"
        install = bodies.get("UMSW_Install","")
        factory = bodies.get(host,"")
        worker = bodies.get("UMSW_Run"+owner,"")
        if (actual[handle,"start"]!=starts or actual[handle,"stop"]!=stops or not starts
                or install.count(host+"();")!=1 or f"uwLimit[{owner}]={steps};" not in install
                or factory.count(f'if({slot}==null){{{slot}=TriggerCreate("{entry}");')!=1
                or f"TriggerEnable({slot},TriggerIsEnabled({handle}))" not in factory
                or f"return{slot};" not in factory
                or f"returnUMSW_Run{owner}();" not in bodies.get(entry,"")
                or f"UMSW_Claim({owner})" not in worker
                or any(f"UMSW_Park({owner},{pc},uwDelay,{slot})" not in worker
                       for pc in range(1,steps+1))):
            raise ValueError(f"Incomplete library dispatch {handle}")
    for row in rows:
        if row.startswith("LibraryClockRead\t"):
            _, _, field, owner = row.split("\t")
            if (owner not in {"UMSW_Run"+v[0] for v in requested.values()}
                    or f"UMSX_TimerGetElapsed({field})" not in bodies.get(owner, "")
                    or any(words[j:j+4] == ["TimerGetElapsed", "(", field, ")"]
                           for j,word in enumerate(words) if word=="TimerGetElapsed")):
                raise ValueError(f"Incomplete clock handover {field}")
    return len(requested)


def verify_private_workers(stream, ends, claims):
    """Require the precreated handle, exact owner slot and both callback guards."""
    if not claims:
        return
    by_handle = {h:(cb,slot) for h,cb,slot in claims}
    slots = [slot for _,_,slot in claims if slot is not None]
    if len(by_handle)!=len(claims) or len(set(slots))!=len(slots):
        raise ValueError("Duplicate worker trigger claim")
    words = [token.text for token in stream]
    found = Counter()
    function = ""
    end = -1
    for i, word in enumerate(words):
        if i >= end:
            function = ""
        if not function and words[i+1:i+2]==["("] and words[ends[i+1]+1:ends[i+1]+2]==["{"]:
            function = word
            end = ends[ends[i+1]+1]
        if word not in by_handle:
            continue
        cb,slot = by_handle[word]
        if slot is None and function=="UMS_AutoRefresh":
            if words[i-7:i]==["if","(",word,"==","null",")","{"] and words[i+1:i+7]==["=","TriggerCreate","(",f'"{cb}"',")",";"]:
                found[word,"create"]+=1
                found[word,"bind"]+=1
        elif slot is not None and function=="UMSW_Install":
            if words[i+1:i+7]==["=","TriggerCreate","(",f'"{cb}"',")",";"]:
                found[word,"create"]+=1
            if words[i-5:i]==["uwMap","[",slot,"]","="] and found[word,"create"]==1:
                found[word,"bind"]+=1
        if words[i-2:i]==["TriggerGetFunction","("] and words[i+1:i+4]==[")","!=",f'"{cb}"']:
            found[word,function]+=1
        if words[i-4:i-2]==["UMS_RegisterTrigger","("] and words[i-1]==",":
            if slot is not None or (function=="UMS_AutoRefresh" and found[word,"create"]==1):
                found[word,"register"]+=1
    for h in by_handle:
        for phase in ("create","bind","register","UMS_AutoSave","UMS_AutoRestore"):
            if found[h,phase]!=1:
                raise ValueError(f"Expected one {phase} for private worker {h}")


def verify_startup_bindings(stream, ends, rows):
    """Match the callback and indexed timer operands in each generated phase."""
    required = Counter()
    for row in rows:
        if not row.startswith("Supported\t"):
            continue
        _,kind,path,reason = row.split("\t",3)
        if kind=="trigger" and reason.startswith("Single startup binding "):
            cb=reason.split("binding ",1)[1].split(",",1)[0]
            for phase in ("Save","Restore"):
                required[phase,"TriggerGetFunction",(path,),('"'+cb+'"',)]+=1
        if kind=="int" and reason.startswith("Private board slot."):
            for phase,flag in (("Save","true"),("Restore","false")):
                required[phase,"UMSX_PrivateBoard47",("k",",",path,",",flag),()]+=1
                required[phase,"UMSX_BoardIO",(flag,),()]=1
        if kind=="TimerWindow" and reason.startswith("Private countdown window."):
            owner=reason.split()[-1]
            for phase,flag in (("Save","true"),("Restore","false")):
                required[phase,"UMSX_PrivateWindow47",("k",",",path,",",owner,",",flag),()]+=1
                required[phase,"UMS_WindowState",("k",",",path,",",flag),()]+=1
        if kind=="timer" and reason.startswith(("Startup timer array.", "Single startup timer.", "Private countdown timer.")):
            operand=tuple(t.text for t in tokens(path))
            if reason.startswith("Private countdown timer."):
                required["PrepareFields","UMSX_RetirePrivateTimer",operand,()]+=1
            for phase,flag in (("Save","true"),("PrepareFields","false")):
                required[phase,"UMSX_Timer",("k",",",*operand,",",flag),()]+=1
            for phase in ("Save","Restore"):
                required[phase,"UMSX_TimerGetDuration",operand,()]+=1
    if not required:
        return
    for i,token in enumerate(stream[:-3]):
        if token.text not in ("UMS_AutoSave","UMS_AutoRestore","UMS_AutoPrepareFields"):
            continue
        if stream[i+1].text!="(":
            continue
        body=ends[i+1]+1
        if body>=len(stream) or stream[body].text!="{":
            continue
        phase=token.text.removeprefix("UMS_Auto")
        for j in range(body+1,ends[body]):
            fn=stream[j].text
            if fn not in ("UMSX_PrivateBoard47","UMSX_BoardIO","UMSX_PrivateWindow47","UMS_WindowState","TriggerGetFunction","UMSX_Timer","UMSX_TimerGetDuration","UMSX_RetirePrivateTimer") or stream[j+1].text!="(":
                continue
            end=ends[j+1]
            args=tuple(t.text for t in stream[j+2:end])
            result=()
            if fn=="TriggerGetFunction":
                if stream[end+1].text!="!=":
                    continue
                result=(stream[end+2].text,)
            required[phase,fn,args,result]-=1
    missing=+required
    if missing:
        raise ValueError(f"Missing startup binding verification {next(iter(missing))}")


def verify_marker_state(stream, ends, rows):
    """Match both generated lifecycle functions to the same stable marker IDs."""
    import hashlib
    fields=[r.split("\t")[2] for r in rows if r.startswith("PersistentMarker\tPing\t")]
    if not fields:
        return
    if len(set(fields))!=len(fields):
        raise ValueError("Duplicate persistent marker")
    phases={"UMSR_SavePings":"true","UMSR_LoadPings":"false"}
    seen=Counter()
    for i,t in enumerate(stream[:-4]):
        if t.text not in phases or not i or stream[i-1].text!="void" or stream[i+3].text!="{":
            continue
        mode=phases[t.text]
        seen[mode]+=1
        body=stream[i+4:ends[i+3]]
        if any(tok.text=="PingLastCreated" for tok in body):
            raise ValueError("Unverified last-created marker in "+t.text)
        # Compare lexical tokens to avoid matching comments or quoted code.
        actual=tuple(tok.text for tok in body)
        pos=0
        for field in fields:
            key="Marker"+hashlib.sha256(field.encode()).hexdigest()[:16]
            if mode=="true":
                steps=[f'UMS_SaveBool("{key}Live",{field}>0)',
                       f'UMS_SaveBool("{key}Attached",PingGetUnit({field})!=null)']
            else:
                steps=[f'UMS_LoadBool("{key}Live")',f'UMS_LoadUnit("{key}")',
                       f'UMS_LoadBool("{key}Attached")',f'umsrPrevious={field};',
                       f'{field}=PingCreate(',f'{field}=umsrPrevious;']
            steps.append(f'UMS_PingState("{key}",{field},{mode})')
            if mode=="false":
                steps.extend([f'PingGetUnit({field})!=umsrTarget',f'PingIsVisible({field})!=UMS_LoadBool("{key}")',
                              f'PingDestroy({field});{field}=0;'])
            for step in steps:
                prefix=tuple(tok.text for tok in tokens(step))
                while pos<len(actual) and actual[pos:pos+len(prefix)]!=prefix:
                    pos+=1
                if pos==len(actual):
                    raise ValueError(f"Incomplete {t.text} for {field} at {step}")
                pos+=len(prefix)
        if actual.count("UMS_PingState")!=len(fields):
            raise ValueError("Unexpected marker state count in "+t.text)
    if seen!=Counter({"true":1,"false":1}):
        raise ValueError("Incomplete persistent marker functions")


def verify_control_copies(stream, ends, rows):
    """Check all three phases and require the source to exist before rebinding."""
    from ums_scenario.compiler.control_copies import render
    prefix="Private control copy of "
    copies={}
    sources=set()
    for row in rows:
        if not row.startswith("Supported\tControl\t"):
            continue
        _,_,field,reason=row.split("\t",3)
        if reason.startswith(prefix):
            copies[field]=reason[len(prefix):].split(".",1)[0]
        if reason.startswith("Staged private startup "):
            sources.add(field)
    if not copies:
        return 0
    routines={"UMS_AutoSave":"Save","UMS_AutoPrepareFields":"Prepare","UMS_AutoCheckFields":"Check"}
    found={}
    for i,token in enumerate(stream[:-2]):
        if token.text not in routines or stream[i+1].text!="(":
            continue
        brace=ends[i+1]+1
        if stream[brace].text!="{":
            continue
        phase=routines[token.text]
        if phase in found:
            raise ValueError("Repeated control copy phase "+phase)
        found[phase]="".join(t.text for t in stream[brace+1:ends[brace]])
    for target,source in copies.items():
        if source not in sources:
            raise ValueError("Unknown control copy source "+source)
        for phase in routines.values():
            part="".join(t.text for t in tokens(render(phase,target,source)))
            body=found.get(phase,"")
            if body.count(part)!=1:
                raise ValueError("Broken control copy "+phase+" "+target)
            if phase=="Prepare":
                create="UMSX_Child"+binding_key(source,"Control")+"();"
                if create not in body[:body.index(part)]:
                    raise ValueError("Premature control copy "+target)
    return len(copies)


def verify_startup_ui(stream, ends, rows):
    """Match the actual registered IDs and restore factories to the claimed fields."""
    claims = {}
    labels = {}
    images = {}
    observers = {}
    for row in rows:
        parts = row.split("\t",3)
        if len(parts)!=4 or parts[0]!="Supported":
            continue
        _,kind,field,reason=parts
        if kind=="Control" and reason.startswith("Private startup label under "):
            labels[field]=int(reason.split("active seats, ")[1].split()[0])
        if kind=="Control" and reason.startswith(("Staged private startup image under ","Staged private startup button under ","Staged private startup label under ")):
            observers[field]="UMSX_CheckStartup"+reason.split()[3].capitalize()+"47"
            images[field]=reason.split(" under ",1)[1].split(".",1)[0]
        if field in images or field in labels or (kind=="Control" and reason.startswith("Private startup button under ")) or (
                kind=="Dialog" and reason.startswith("Private startup window with ")):
            claims[field]=(kind,binding_key(field,kind))
    if not claims:
        return
    need=set(dialog_callbacks(rows))
    factories=set()
    for field,(kind,key) in claims.items():
        if ("UMSX_Child" if kind=="Control" else "UMSX_Retire")+key not in need:
            raise ValueError("Missing ownership proof for "+field)
        if kind=="Dialog":
            factories.add("UMSX_UI"+key)
    verify_dialogs(stream,ends,factories)
    if images:
        placed={row.split("\t")[2] for row in rows if row.startswith("StagedPosition\tControl\t")}
        checks=Counter()
        holders={}
        raw={"DialogControlSetSize","libNtve_gf_SetDialogItemImage","DialogControlFadeTransparency",
             "DialogControlSetEnabled","DialogControlSetVisible"}
        raw.update({"libNtve_gf_SetDialogItemStyle","libNtve_gf_SetDialogItemText"})
        for i,t in enumerate(stream[:-6]):
            if t.text in {"DialogControlSetPosition","UMSX_DialogControlSetPosition"} and stream[i+1].text=="(" and stream[i+2].text in images and stream[i+3].text==",":
                if t.text=="DialogControlSetPosition" or stream[i+2].text not in placed:
                    raise ValueError("Untracked staged placement "+stream[i+2].text)
            if t.text in raw and stream[i+1].text=="(" and stream[i+2].text in images and stream[i+3].text==",":
                raise ValueError(f"Untracked startup image write {t.text} for {stream[i+2].text}")
            if t.text==observers.get(stream[i+4].text) and stream[i+5].text==")":
                checks[stream[i+4].text]+=1
            if t.text=="bool" and stream[i+1].text.startswith("UMSW_Run") and stream[i+2].text=="(":
                brace=ends[i+2]+1
                if stream[brace].text!="{":
                    continue
                labels_in_worker=[]
                for j in range(brace+1,ends[brace]-2):
                    if stream[j+1].text=="=" and stream[j+2].text=="uwHandoffNew":
                        holders.setdefault(stream[j].text,[]).append(stream[i+1].text)
                        if observers.get(stream[j].text)=="UMSX_CheckStartupLabel47":
                            labels_in_worker.append(stream[j].text)
                if labels_in_worker:
                    body="".join(tok.text for tok in stream[brace+1:ends[brace]])
                    setter="UMSX_libNtve_gf_SetDialogItemText("
                    if "uwProfileResume" in body or ("BankLastCreated()" in body and
                            "SetDialogItemText(DialogControlLastCreated()" in body):
                        targets=[key for key in labels_in_worker if
                                 "if(uwProfileResume){"+setter+key+"," in body]
                        if (len(targets)!=1 or body.count("uwProfileResume")!=3 or
                                "booluwProfileResume=false;" not in body or
                                "if(uwSlot>0){uwProfileResume=true;" not in body or
                                "else{"+setter+"DialogControlLastCreated()," not in body or
                                "){BankLoad(" not in body):
                            raise ValueError("Invalid profile label handoff "+stream[i+1].text)
        for field,parent in images.items():
            if checks[field]!=1 or len(holders.get(field,()))!=1 or holders.get(parent)!=holders[field]:
                raise ValueError("Missing or split startup image handoff "+field)
    staged_labels={key:images[key] for key,fn in observers.items() if fn=="UMSX_CheckStartupLabel47"}
    if staged_labels:
        resets={parent:"UMSX_ResetSuffix"+binding_key(parent,"Dialog") for parent in set(staged_labels.values())}
        calls=Counter()
        guards=Counter()
        words=[t.text for t in stream]
        names={"UMS_AutoPrepareFields", *resets.values()}
        for i,word in enumerate(words):
            if word not in names or words[i-1]!="void":
                continue
            start=ends[i+1]+1
            if words[start]!="{":
                continue
            for j in range(start+1,ends[start]):
                if word=="UMS_AutoPrepareFields":
                    if words[j] in resets.values():
                        calls[words[j]]+=1
                elif words[j]=="UMSX_ResetLabel47":
                    field=words[j+4]
                    if (field not in staged_labels or word!=resets[staged_labels[field]] or
                            words[j+2]!=f'"{claims[field][1]}"'):
                        raise ValueError("Invalid label style reset binding")
                    guards[field]+=1
        for field,parent in staged_labels.items():
            if calls[resets[parent]]!=1 or guards[field]!=1:
                raise ValueError("Missing or repeated label style reset "+field)
    if labels:
        writes=Counter()
        constructors={"UMSX_Child"+claims[field][1]:field for field in labels}
        for j,t in enumerate(stream[:-4]):
            if t.text in constructors and j and stream[j-1].text=="void" and stream[j+3].text=="{":
                body=stream[j+4:ends[j+3]]
                if sum(x.text=="UMSX_libNtve_gf_CreateDialogItemLabel" for x in body)!=1:
                    raise ValueError("Missing wrapped label constructor "+constructors[t.text])
            if t.text not in ("libNtve_gf_SetDialogItemText","UMSX_libNtve_gf_SetDialogItemText") or stream[j+1].text!="(":
                continue
            field=stream[j+2].text
            if field not in labels or stream[j+3].text!=",":
                continue
            if not t.text.startswith("UMSX_"):
                raise ValueError("Untracked startup caption "+field)
            writes[field]+=1
        for field,count in labels.items():
            if writes[field]<count:
                raise ValueError("Incomplete caption writes "+field)
    seen=Counter()
    for i,t in enumerate(stream[:-6]):
        if t.text!="UMS_AutoRefresh" or not i or stream[i-1].text!="void" or stream[i+3].text!="{":
            continue
        variable=stream[i+5].text
        key=None
        for j in range(i+4,ends[i+3]):
            if stream[j].text==variable and stream[j+1].text=="=":
                key=stream[j+2].text
            if stream[j].text not in {"UMS_RegisterControl","UMS_RegisterDialog"} or stream[j+1].text!="(":
                continue
            args=tuple(x.text for x in stream[j+2:ends[j+1]])
            if len(args)!=3 or args[2] not in claims:
                continue
            field=args[2]
            kind,identity=claims[field]
            if key!='"'+identity+'"' or args[:2]!=(variable,",") or stream[j].text!="UMS_Register"+kind:
                raise ValueError("Incorrect startup UI registration "+field)
            seen[field]+=1
    for field in claims:
        if seen[field]!=1:
            raise ValueError("Missing or repeated startup UI registration "+field)


def verify_child_state(stream, ends, rows):
    """Match scalar control capture and both prepare paths to the same bank key."""
    expected = {line.split("\t")[2] for line in rows if line.startswith("ChildRebind\tControl\t")}
    if not expected:
        return
    phases = {"UMS_AutoSave":"true", "UMS_AutoPrepareFields":"false"}
    seen = Counter()
    for i, t in enumerate(stream[:-4]):
        if t.text not in phases or not i or stream[i-1].text != "void" or stream[i+3].text != "{":
            continue
        key = None
        key_name = stream[i+5].text if stream[i+4].text == "string" else "k"
        mode = phases[t.text]
        for j in range(i+4, ends[i+3]):
            name = stream[j].text
            if name == key_name and stream[j+1].text == "=":
                key = stream[j+2].text if stream[j+3].text == ";" else None
            if name != "UMSX_Control" or stream[j+1].text != "(":
                continue
            args = tuple(v.text for v in stream[j+2:ends[j+1]])
            # A record leaf occupies multiple tokens. Require the exact
            # field chain, including dots, and both argument delimiters.
            if len(args)<5:
                continue
            field = "".join(args[2:-2])
            if field not in expected:
                continue
            path = tuple(item.text for item in tokens(field))
            if key != '"'+binding_key(field, "Control")+'"' or args != (key_name,",",*path,",",mode):
                raise ValueError(f"Incorrect control state binding for {field} in {t.text}")
            seen[field,mode] += 1
    for field in sorted(expected):
        if seen[field,"true"] != 1 or seen[field,"false"] != 2:
            raise ValueError(f"Incomplete control state capture or prepare for {field}")


def verify_doodad_actions(stream, ends, rows):
    claims = [line.split("\t") for line in rows if line.startswith("EstimatedDoodad\t")]
    if not claims:
        return
    if len(claims) != 1 or len(claims[0]) < 3:
        raise ValueError("Malformed doodad projection report")
    actions = int(claims[0][1])
    placements = int(claims[0][2].split()[0])
    sites = 0
    replay_end = -1
    visited = set()
    callbacks = Counter()
    for i, t in enumerate(stream[:-2]):
        if not t.text.startswith("UMSD47_") or stream[i+1].text != "(":
            continue
        end = ends[i+1]
        if t.text=="UMSD47_One" and stream[end+1].text=="{":
            replay_end=ends[end+1]
        if stream[end+1].text != ";" or i<replay_end:
            continue
        if t.text in ("UMSD47_Animation", "UMSD47_Height", "UMSD47_Tint"):
            sites += 1
        elif t.text == "UMSD47_IO":
            callbacks[tuple(v.text for v in stream[i+2:end])] += 1
        elif t.text == "UMSD47_One":
            args = tuple(v.text for v in stream[i+2:end])
            if len(args) != 3 or args[1:] != (",","save") or args[0] in visited:
                raise ValueError("Invalid or duplicate doodad placement")
            visited.add(args[0])
    if (sites != actions or len(visited) != placements or
            callbacks != Counter({("true",):1, ("false",):1})):
        raise ValueError("Missing doodad action, placement or lifecycle callback")


def verify_player_bindings(stream, ends, rows):
    return _verify_registrations(stream, ends, rows, False)


def verify_region_bindings(stream, ends, rows):
    return _verify_registrations(stream, ends, rows, True)


def _verified_shape_wrappers(stream, ends):
    """Accept only the shipped vision constructors, including their identity tagger."""
    from ums_scenario.templates import galaxy
    names = {"UMSR47_Tag", "UMSR47_RegionCircle", "UMSR47_RegionRect"}

    def definitions(items, close):
        bodies = {name: [] for name in names}
        for i, t in enumerate(items[:-2]):
            if t.text not in bodies or not i or items[i-1].text != "region" or items[i+1].text != "(":
                continue
            start = close[i+1]+1
            if start < len(items) and items[start].text == "{":
                bodies[t.text].append([v.text for v in items[i-1:close[start]+1]])
        return bodies

    template = list(tokens(galaxy("VisionOwners")))
    expected = definitions(template, pairs(template))
    actual = definitions(stream, ends)
    valid = {name for name in names if len(expected[name]) == 1 and actual[name] == expected[name]}
    return valid - {"UMSR47_Tag"} if "UMSR47_Tag" in valid else set()


def _verify_registrations(stream, ends, rows, regions):
    """Match registration order, selectors, bank keys and preflight to the same trigger."""
    report = "EventRegionBinding" if regions else "PlayerBinding"
    snapshot = "UMSX_EventRegionSnapshot" if regions else "UMSX_PlayerEventSnapshot"
    label = "region event" if regions else "player event"
    claims = {}
    seen = Counter()
    for line in rows:
        if not line.startswith(report+"\t"):
            continue
        _, field, callback, *sites = line.split("\t")
        if field in claims:
            raise ValueError(f"Duplicate {label} binding {field}")
        claims[field] = (callback, [sites] if regions else [entry.split(",") for entry in sites[0].split(";")])
    if not claims:
        return 0
    wrappers = _verified_shape_wrappers(stream, ends) if regions else set()
    for i, t in enumerate(stream[:-4]):
        if stream[i+1].text!="(":
            continue
        if t.text.removeprefix("UMSX_").startswith("TriggerAddEvent"):
            field = stream[i+2].text
            if field not in claims:
                continue
            order = seen[field, "event"]
            if order>=len(claims[field][1]):
                raise ValueError(f"Unexpected {label} {field}")
            actual = [v.text for v in stream[i+2:ends[i+1]]]
            if regions:
                shape, entering = claims[field][1][order]
                kind = "TriggerAddEventUnitRegion"
                expected = [v.text for v in tokens(field+",null,"+shape+","+entering)]
                if len(actual)>4 and actual[4] in wrappers and actual[4]=="UMSR47_"+expected[4]:
                    expected[4] = actual[4]
            else:
                kind, group, slot = claims[field][1][order]
                expected = [v.text for v in tokens(field+",PlayerGroupPlayer("+group+","+slot+"),")]
                if kind=="TriggerAddEventDialogControl":
                    expected.extend(["c_invalidDialogControlId",","])
                # Only a single literal or immutable event/property constant may follow.
                if len(actual)!=len(expected)+1:
                    raise ValueError(f"Unexpected {label} arguments {field}")
                actual = actual[:-1]
            if t.text!="UMSX_"+kind or actual!=expected:
                raise ValueError(f"Wrong {label} selector {field}")
            seen[field, "event"]+=1
        if t.text not in ("UMS_AutoSave","UMS_AutoCheckFields"):
            continue
        body = ends[i+1]+1
        if stream[body].text!="{":
            continue
        local = stream[body+2].text if stream[body+1].text=="string" else "k"
        key = None
        mode = "true" if t.text=="UMS_AutoSave" else "false"
        for j in range(body+1,ends[body]):
            if stream[j].text==local and stream[j+1].text=="=":
                key = stream[j+2].text if stream[j+3].text==";" else None
            if stream[j].text!=snapshot or stream[j+1].text!="(":
                continue
            args = [v.text for v in stream[j+2:ends[j+1]]]
            field = args[2] if len(args)>2 else ""
            if field not in claims:
                raise ValueError(f"Unknown {label} snapshot {field}")
            callback, sites = claims[field]
            count = [] if regions else [str(len(sites)),","]
            if (key!='"'+binding_key(field,"trigger")+'"' or
                args!=[local,",",field,",",'"'+callback+'"',",",*count,mode]):
                raise ValueError(f"Incorrect {label} binding {field}")
            seen[field,mode]+=1
    for field, (_, sites) in claims.items():
        if seen[field,"event"]!=len(sites) or seen[field,"true"]!=1 or seen[field,"false"]!=1:
            raise ValueError(f"Missing or repeated {label} capture or verification {field}")
    return sum(len(sites) for _,sites in claims.values())


def verify_range_bindings(stream, ends, rows):
    """Match each observed startup center to the actual packed call and checkpoint keys."""
    import hashlib
    claimed = {}
    for row in rows:
        if row.startswith("RangePointBinding\t"):
            _,field,callback,uid=row.split("\t")
            if field in claimed:
                raise ValueError("Duplicate range owner "+field)
            claimed[field]=(callback,uid.split(","))
    if not claimed:
        return
    seen=Counter()
    keys={}
    for field,(callback,uid) in claimed.items():
        key='"A'+hashlib.sha256((field+"trigger").encode()).hexdigest()[:16]+'"'
        keys[key]=(field,'"'+callback+'"')
    for i,t in enumerate(stream[:-4]):
        if t.text in ("TriggerAddEventUnitRangePoint","UMSX_TriggerAddEventUnitRangePoint") and stream[i+1].text=="(":
            field=stream[i+2].text
            if field not in claimed:
                continue
            args=[v.text for v in stream[i+2:ends[i+1]]]
            slot=seen[field,"event"]
            if slot>=len(claimed[field][1]):
                raise ValueError("Repeated range subscription "+field)
            uid=claimed[field][1][slot]
            if (t.text!="UMSX_TriggerAddEventUnitRangePoint" or args[:4]!=[field,",","null",","] or
                not any(args[j:j+6]==["UnitGetPosition","(",f,"(",uid,")"]
                        for f in ("UMS_Placed","UnitFromId") for j in range(len(args)))):
                raise ValueError("Wrong range subscription "+field)
            seen[field,"event"]+=1
        if t.text not in ("UMS_AutoSave","UMS_AutoCheckFields") or stream[i+1].text!="(":
            continue
        body=ends[i+1]+1
        if stream[body].text!="{":
            continue
        key=None
        for j in range(body+1,ends[body]):
            if stream[j].text=="k" and stream[j+1].text=="=":
                key=stream[j+2].text
            if key not in keys:
                continue
            field,token=keys[key]
            if stream[j].text=="UMSX_RangeSnapshot" and stream[j+1].text=="(":
                save=t.text=="UMS_AutoSave"
                expected=["k",",",token,",",str(len(claimed[field][1])),",","true" if save else "false"]
                if [v.text for v in stream[j+2:ends[j+1]]]==expected:
                    seen[field,"save" if save else "check"]+=1
    for field in claimed:
        for phase in ("event","save","check"):
            if seen[field,phase]!=(len(claimed[field][1]) if phase=="event" else 1):
                raise ValueError("Missing or repeated range "+phase+" "+field)


def journal_sites(stream, ends):
    """Report unobserved map actions independently of calls in UMS internals."""
    # Follow the same UI adapter inventory as both script and XML lowering.
    # This is call coverage only. It never certifies a property round trip.
    names={name:"UMSX_"+name for name in ACTION_IDS if "Dialog" in name}
    names.update({"DialogControlFadeTransparency":"UMSX_Fade",
           "DialogControlAddItem":"UMSX_AddItem",
           "DialogControlRemoveItem":"UMSX_RemoveItem",
           "DialogControlRemoveAllItems":"UMSX_RemoveAllItems"})
    adapters={**{"UMSX_"+k:k for k in names}, **{v:k for k,v in names.items()}}
    film_calls={
        ("UMS_FilmOverlay","DialogControlCreate"):("uwFilmDialog",",","c_triggerControlTypeCutscene"),
        ("UMS_FilmOverlay","DialogControlSetFullDialog"):("control",",","viewers",",","true"),
        ("UMS_FilmOverlay","libNtve_gf_SetDialogItemRenderType"):("control",",","c_triggerRenderTypeHDR",",","viewers"),
        ("UMS_FilmOverlay","DialogDestroy"):("uwFilmDialog",),
        ("UMS_FilmRelease","DialogDestroy"):("uwFilmDialog",),
    }
    captured, raw, overlay=Counter(),Counter(),Counter()
    end=-1
    owner=""
    for i,t in enumerate(stream[:-2]):
        if t.kind!="name" or stream[i+1].text!="(":
            continue
        if i>end:
            after=ends[i+1]+1
            if after<len(stream) and stream[after].text=="{":
                end=ends[after]
                owner=t.text
            continue
        if owner.startswith(("UMSX_","libA55E0401_")):
            continue
        expected=film_calls.get((owner,t.text))
        if expected and tuple(token.text for token in stream[i+2:ends[i+1]])==expected:
            overlay[t.text]+=1
        elif t.text in names:
            raw[t.text]+=1
        elif t.text in adapters:
            captured[adapters[t.text]]+=1
    result=dict(observed=dict(captured),raw=dict(raw))
    if overlay:
        result["filmOverlay"]=dict(overlay)
    return result


def verify_startup_regions(stream, ends, rows, manifest=None):
    """Check both directions of the generated dispatch against the packed map."""
    claims=[line.split("\t")[2] for line in rows if line.startswith(("Supported\tregion\t","Partial\tregion\t"))
            and "\tStartup identity," in line]
    if not claims:
        return 0
    tables={}
    for i,t in enumerate(stream[:-2]):
        if t.text not in {"UMSF47_RegionValue","UMSW_RegionValue","UMSF47_FindPlaced","UMSW_FindPlaced"}:
            continue
        if stream[i+1].text!="(":
            continue
        start=ends[i+1]+1
        if start>=len(stream) or stream[start].text!="{":
            continue
        if t.text in tables:
            raise ValueError(f"Duplicate startup region dispatcher {t.text}")
        table=tables[t.text]={}
        for j in range(start+1,ends[start]):
            if stream[j].text!="if" or stream[j+1].text!="(":
                continue
            close=ends[j+1]
            if [x.text for x in stream[close+1:close+3]]!=["{","return"]:
                continue
            finish=ends[close+1]
            if stream[j+3].text!="==" or stream[finish-1].text!=";":
                continue
            left="".join(x.text for x in stream[j+4:close])
            right="".join(x.text for x in stream[close+3:finish-1])
            if left in table:
                raise ValueError(f"Duplicate region case {left}")
            table[left]=right
    used={str(i+2) for i in manifest or ()}
    for path in claims:
        key=tables.get("UMSF47_FindPlaced",{}).get(path,"")
        if not key.isdecimal() or not 1<int(key)<=2147483647 or key in used:
            raise ValueError(f"Invalid startup region key for {path}")
        used.add(key)
        for prefix in ("UMSF47_", "UMSW_"):
            if prefix=="UMSW_" and not any(k.startswith(prefix) for k in tables):
                continue
            if (tables.get(prefix+"RegionValue",{}).get(key)!=path or
                    tables.get(prefix+"FindPlaced",{}).get(path)!=key):
                raise ValueError(f"Inconsistent startup region key for {path} in {prefix}")
    return len(claims)


def verify_staged_ui(stream,ends):
    """Match the actual resume PCs to their constructors and pre-commit route."""
    take="uwHandoffNew=uwHandoff[uwSlot];"
    if not any(t.text=="UMSW_StageUI" or t.text=="uwHandoffNew" for t in stream):
        return 0
    import re
    bodies={}
    for i,t in enumerate(stream[:-4]):
        if t.text!="bool" or stream[i+2].text!="(":
            continue
        name=stream[i+1].text
        if not (name.startswith(("UMSW_Run","UMSW_StageUI")) or name=="UMSW_Load"):
            continue
        start=ends[i+2]+1
        if stream[start].text!="{":
            continue
        if name in bodies:
            raise ValueError(f"Duplicate UI dispatch function {name}")
        # Ignore literal contents, including UI captions that resemble code.
        bodies[name]="".join(x.text if x.kind!="string" else '""' for x in stream[start+1:ends[start]])
    expected=Counter()
    for name,body in bodies.items():
        if not name.startswith("UMSW_Run") or take not in body:
            continue
        owner=name[len("UMSW_Run"):]
        steps=re.findall(r"if\(uwPc==(\d+)\)\{uwHandoffNew=uwHandoff\[uwSlot\];uwHandoff\[uwSlot\]=0;",body)
        if len(steps)!=body.count(take):
            raise ValueError(f"Invalid staged UI consumption in {name}")
        expected.update((owner,step) for step in steps)
    if not expected and "UMSW_StageUI" not in bodies:
        return 0
    load=bodies.get("UMSW_Load","")
    if "UMSW_Fields(i,k,false);if(uwOwner[i]>0&&!UMSW_StageUI(i,owner,step)){UMSW_DiscardUnbound();" not in load:
        raise ValueError("Missing pre-commit UI reconstruction or cleanup")
    actual=Counter()
    for name,body in bodies.items():
        owner=name.removeprefix("UMSW_StageUI")
        if not owner.isdecimal():
            continue
        route=f"if(owner=={owner}){{return{name}(i,step);}}"
        if bodies.get("UMSW_StageUI","").count(route)!=1:
            raise ValueError(f"Missing UI factory route for {name}")
        steps=re.findall(r"if\(step==(\d+)\)\{",body)
        if (len(steps)!=body.count("uwHandoff[i]=") or
                len(steps)!=body.count("returnuwHandoff[i]>0;")):
            raise ValueError(f"Missing UI creation check in {name}")
        actual.update((owner,step) for step in steps)
    if not expected or actual!=expected or any(v!=1 for v in expected.values()):
        raise ValueError("Mismatch between staged UI and worker resume sites")
    return len(actual)


def verify_region_motion(stream, ends, rows, manifest=None):
    """Match encoded slots to actual editor IDs and all three lifecycle hooks."""
    claims = [line.split("\t") for line in rows if line.startswith("PlacedMotion\t")]
    if not claims:
        return 0
    if len(claims)!=1 or len(claims[0])<3 or claims[0][1]!="region":
        raise ValueError("Malformed placed region inventory")
    count=int(claims[0][2])
    if count<=0 or (manifest is not None and count>len(manifest)):
        raise ValueError("Invalid placed region count")
    ids=[]
    calls=[]
    owner=""
    end=-1
    definitions=0
    for i, t in enumerate(stream[:-2]):
        if t.kind!="name" or stream[i+1].text!="(":
            continue
        after=ends[i+1]+1
        if after>=len(stream):
            continue
        if i>end and stream[after].text=="{":
            owner=t.text
            end=ends[after]
            if owner=="UMSF47_MotionId":
                definitions+=1
                cursor=after+1
                while cursor<end and stream[cursor].text=="if":
                    block=[x.text for x in stream[cursor:cursor+13]]
                    if len(block)!=13 or block[:4]!=["if","(","slot","<="] or block[5:10]!=[")","{","return","slot","+"] or block[11:]!=[";","}"]:
                        raise ValueError("Malformed placed region ID range")
                    last,delta=int(block[4]),int(block[10])
                    if not len(ids)<=last<count:
                        raise ValueError("Invalid placed region interval")
                    ids.extend(slot+delta for slot in range(len(ids),last+1))
                    cursor+=13
        elif i<end and t.text=="UMSF47_RegionMotion":
            calls.append((owner,"".join(x.text for x in stream[i+2:after-1])))
    required=[("UMS_AutoSave","0"),("UMS_AutoCheckFields","1"),("UMS_AutoRestore","2")]
    if definitions!=1 or len(ids)!=count or ids!=sorted(set(ids)) or sorted(calls)!=sorted(required):
        raise ValueError("Placed region projection or lifecycle mismatch")
    if manifest is not None and not set(ids).issubset(manifest):
        raise ValueError("Placed region missing from packaged Regions")
    return count


def verify_capture_routes(stream, ends, rows):
    """Match published wait and capture claims to the final packed functions."""
    expected = {"LastUnitContinuation":set(), "SkipContinuation":set()}
    probes = []
    user_fields = []
    phases = {"UMS_AutoSave":"0","UMS_AutoCheckFields":"1","UMS_AutoRestore":"2"}
    routes = {name:Counter() for name in phases}
    for line in rows:
        kind, _, rest = line.partition("\t")
        if kind in expected:
            expected[kind].add("UMSW_Run"+rest.partition("\t")[0])
        if kind == "CatalogProbe":
            probes.append(int(rest.partition("\t")[0]))
        if kind == "UserDataField":
            codec, target, _ = rest.split("\t",2)
            user_fields.append(("UMSD47_"+codec, f'"UD47.{len(user_fields)}."', target))
    if not any(expected.values()) and not probes and not user_fields:
        return {}
    prime = set()
    stores = {}
    seen = {key:set() for key in expected}
    for i, t in enumerate(stream[:-4]):
        if t.text not in ("void","bool") or stream[i+2].text!="(":
            continue
        name=stream[i+1].text
        brace=ends[i+2]+1
        if stream[brace].text!="{":
            continue
        if name.startswith("UMSW_Store"):
            stores[name]="".join(v.text for v in stream[brace:ends[brace]])
        if name in phases and user_fields:
            for j in range(brace+1,ends[brace]):
                if not stream[j].text.startswith("UMSD47_") or stream[j+1].text!="(":
                    continue
                args=[v.text for v in stream[j+2:ends[j+1]]]
                if len(args)!=7 or args[1::2]!=[","]*3 or args[-1]!=phases[name]:
                    raise ValueError(f"Invalid UserData phase in {name}")
                routes[name][(stream[j].text,args[0],args[2]+"."+args[4])]+=1
        if name=="UMS_AutoSave" and probes:
            for j in range(brace+1,ends[brace]):
                if stream[j].text=="UMSX_PrimeCatalog" and stream[j+1].text=="(":
                    prime.add(tuple(v.text for v in stream[j+2:ends[j+1]]))
        if not any(name in names for names in expected.values()):
            continue
        body="".join(v.text for v in stream[brace:ends[brace]])
        if name in expected["LastUnitContinuation"]:
            reloads=set(re.findall(r"uwLastUnit47=(uwDataunit\d+)\[uwSlot\];",body))
            saved=set(re.findall(r"(uwDataunit\d+)\[uwSlot\]=uwLastUnit47;",body))
            for helper,args in re.findall(r"(UMSW_Store\d+_\d+)\(uwSlot,([\w,.-]+)\);",body):
                for index,arg in enumerate(args.split(",")):
                    if arg=="uwLastUnit47":
                        saved.update(re.findall(r"(uwDataunit\d+)\[i\]=a"+str(index)+";",stores.get(helper,"")))
            if "uwLastUnit47=UnitLastCreated();" not in body or not reloads or saved!=reloads:
                raise ValueError(f"{name} missing live unit register capture or reload")
            seen["LastUnitContinuation"].add(name)
        if name in expected["SkipContinuation"]:
            if "if(uwSkip47Active){TriggerSkippableBegin(" not in body:
                raise ValueError(f"{name} missing skip continuation")
            for suffix in ("Active","Group","Count","Callback","Test","Wait"):
                field="uwSkip47"+suffix
                if field+"=uwData" not in body or "[uwSlot]="+field+";" not in body:
                    raise ValueError(f"{name} missing skip frame {field}")
            seen["SkipContinuation"].add(name)
    if seen!=expected or (probes and probes!=[len(prime)]):
        raise ValueError("Missing or duplicate checkpoint capture route")
    for phase, entries in routes.items():
        if entries!=Counter(user_fields):
            raise ValueError(f"Missing, mismatched or duplicate UserData capture in {phase}")
    return dict(catalogProbes=len(prime),userDataFields=len(user_fields), **{k:len(v) for k,v in seen.items()})


def verify(script, callbacks=(), factories=None, inventory=None, scalars=None, private=(), startup=(), region_manifest=None):
    stream = list(tokens(script))
    ends = pairs(stream)
    from ums_scenario.verification.layout import verify_layout_transaction
    verify_layout_transaction(stream, ends)
    from ums_scenario.verification.live_owners import verify_live_owners
    from ums_scenario.verification.widget_factory import verify_indexed_families
    from ums_scenario.verification.widget_factory import verify_frame_controls
    from ums_scenario.verification.widget_factory import verify_overlays
    from ums_scenario.verification.widget_factory import verify_motion_panels
    motion = verify_motion_panels(stream, ends, startup)
    if inventory is not None and motion:
        inventory["motionPanels"] = motion
    overlays = verify_overlays(stream, ends, startup)
    if inventory is not None and overlays:
        inventory["waitOverlays"] = overlays
    transfers = verify_frame_controls(stream, ends, startup)
    if inventory is not None and transfers:
        inventory["waitControls"] = transfers
    indexed = verify_indexed_families(stream, ends, startup)
    if inventory is not None and indexed:
        inventory["indexedFamilies"] = indexed
    from ums_scenario.verification.selections import verify_selections
    selections = verify_selections(stream, ends, startup)
    if inventory is not None and selections:
        inventory["selectionBindings"] = selections
    from ums_scenario.verification.widget_fades import verify_widget_fades
    from ums_scenario.verification.vacant_slots import verify_vacant_slots
    from ums_scenario.verification.widget_claims import verify_guarded_transfers
    guarded = verify_guarded_transfers(stream, startup)
    if inventory is not None and guarded:
        inventory["guardedTransfers"] = guarded
    vacant = verify_vacant_slots(stream, startup)
    if inventory is not None and vacant:
        inventory["vacantSlots"] = vacant
    fades = verify_widget_fades(stream, ends, startup)
    if inventory is not None and fades:
        inventory["claimedFades"] = fades
    live = verify_live_owners(stream, ends, startup)
    if inventory is not None and live:
        inventory["liveOwners"] = live
    shared = verify_shared_ui(stream, ends, startup)
    if inventory is not None and shared:
        inventory["sharedUI"] = shared
    stock=verify_stock_panels(stream,ends,startup)
    if inventory is not None and stock:
        moved=sum(row.startswith("StagedPosition\tControl\t") for row in startup)
        owned=sum(row.startswith("OwnedPosition\tControl\t") for row in startup)
        inventory["ownedPlacements"]=owned
        native=sum(row.startswith("LiveControl48\tControl\t") for row in startup)
        if native:
            inventory["nativePlacements"]=native
        inventory["stockPanels"]=stock-moved-owned-native
        inventory["stagedPlacements"]=moved
    verify_private_workers(stream, ends, private)
    adopted = verify_library_dispatches(stream, ends, startup)
    if inventory is not None and adopted:
        inventory["libraryDispatches"] = adopted
    verify_startup_bindings(stream,ends,startup)
    verify_range_bindings(stream,ends,startup)
    wrappers = _verified_shape_wrappers(stream,ends) if any(s.startswith("CircleEvents\t") for s in startup) else ()
    replayed=verify_circles(stream,ends,startup,wrappers)
    if inventory is not None and replayed:
        inventory["dynamicCircleEvents"]=replayed
    area_sites=verify_region_bindings(stream,ends,startup)
    if inventory is not None and area_sites:
        inventory["anonymousRegionEvents"]=area_sites
    player_sites=verify_player_bindings(stream,ends,startup)
    if inventory is not None and player_sites:
        inventory["playerEventSelectors"]=player_sites
    bindings=verify_startup_regions(stream,ends,startup,region_manifest)
    if inventory is not None and bindings:
        inventory["startupRegions"]=bindings
    routes=verify_capture_routes(stream,ends,startup)
    if inventory is not None and routes:
        inventory["captureRoutes"]=routes
    staged=verify_staged_ui(stream,ends)
    if inventory is not None and staged:
        inventory["stagedUI"]=staged
    motion=verify_region_motion(stream,ends,startup,region_manifest)
    if inventory is not None and motion:
        inventory["placedMotion"]=motion
    verify_doodad_actions(stream,ends,startup)
    verify_child_state(stream,ends,startup)
    from ums_scenario.verification.child_presence import verify_child_presence
    verify_child_presence(stream, ends, startup)
    paired=verify_image_pairs(stream,ends,startup)
    if inventory is not None and paired:
        inventory["imagePairs"]=paired
    labels=verify_inherited_labels(stream,ends,startup)
    if inventory is not None and labels:
        inventory['inheritedLabels']=labels
    presets=verify_presets(stream,ends,startup)
    if inventory is not None and presets:
        inventory["windowPresets"]=presets
    menus=verify_choices(stream,ends,startup)
    if inventory is not None and menus:
        inventory["choiceArrays"]=menus
    verify_startup_ui(stream,ends,startup)
    player_images=verify_player_images(stream,ends,startup)
    if inventory is not None and player_images:
        inventory["playerImages"]=player_images
    copies=verify_control_copies(stream,ends,startup)
    if inventory is not None and copies:
        inventory["controlCopies"]=copies
    verify_marker_state(stream,ends,startup)
    if scalars:
        verify_scalar_widgets(stream, ends, scalars, startup)
    if scalars or factories:
        keys=set(scalars or {}) | {k.strip('"') for k in (factories or {})}
        checked=verify_widget_preflight(stream, ends, startup, keys)
        if inventory is not None and checked:
            inventory["widgetPreflight"]=checked
    click_count = verify_click_index(stream, ends, startup)
    if inventory is not None:
        inventory["clickBindings"] = click_count
        inventory["uiJournal"] = journal_sites(stream,ends)
    if callbacks:
        verify_dialogs(stream, ends, callbacks)
    if factories:
        verify_factories(stream,ends,factories)
    workers = set()
    panels, launches = {}, []
    for i, t in enumerate(stream[:-4]):
        if t.text == "bool" and stream[i+1].text == "UMSW_Launch" and stream[i+2].text == "(":
            brace = ends[i+2]+1
            if stream[brace].text == "{":
                launches.append(script[t.start:stream[ends[brace]].end])
        if not (t.text == "bool" and stream[i+1].text.startswith("UMSW_Run")
                and stream[i+2].text == "("):
            continue
        brace = ends[i+2]+1
        if stream[brace].text != "{":
            continue
        name = stream[i+1].text
        if name in workers:
            raise ValueError(f"Duplicate worker {name}")
        try:
            body = script[t.start:stream[ends[brace]].end]
            verify_worker(body)
            if '"UMS47.Sequence."' in body:
                panels[name.removeprefix("UMSW_Run")] = body
        except ValueError as exc:
            raise ValueError(f"{name}, line {t.line}: {exc}") from exc
        workers.add(name)
    verify_panels(panels, launches)
    return workers


def verify_vision_table(sources, declared):
    """Check packed calls, including adapters hosted in local includes."""
    names={"DataTableSetRevealer","UMSR47_DataTableSetRevealer","UMSR47_SaveVision",
           "UMSR47_SaveTableSight","UMSR47_ClearTableSight","UMSR47_LoadVision","UMSR47_LoadTableSight"}
    count=Counter()
    for source in sources:
        if "DataTableSetRevealer" not in source and "UMSR47_" not in source:
            continue
        stream=list(tokens(source))
        for i in range(1,len(stream)-1):
            fn=stream[i].text
            if fn in names and stream[i+1].text=="(" and stream[i-1].text!="void":
                count[fn]+=1
    if not declared:
        if count["DataTableSetRevealer"]:
            raise ValueError("Revealer table writes without a declared checkpoint route")
        return 0
    if count["DataTableSetRevealer"]!=1 or count["UMSR47_DataTableSetRevealer"]<2:
        raise ValueError("Missing wrapped revealer table writes or raw aliases")
    for fn in names-{"DataTableSetRevealer","UMSR47_DataTableSetRevealer"}:
        if count[fn]!=1:
            raise ValueError(f"{fn} expected once, got {count[fn]}")
    return count["UMSR47_DataTableSetRevealer"]-1


def inspect(archive, tsv):
    rows=tsv.read_text(encoding="utf-8-sig").splitlines()
    callbacks=dialog_callbacks(rows)
    factories=widget_factories(rows)
    counts = Counter(line.partition("\t")[0] for line in rows)
    with tempfile.TemporaryDirectory() as work:
        root = Path(work) / "components"
        stage_map(archive,root)
        if factories or counts["BorrowedControl48"]:
            verify_claims((p.read_text(encoding="utf-8-sig",errors="replace") for p in root.rglob("*")
                           if p.is_file() and p.suffix.lower()==".galaxy"),factories,rows)
        scalars = scalar_widgets(rows)
        if scalars:
            verify_source_claims((p.read_text(encoding="utf-8-sig",errors="replace") for p in root.rglob("*")
                                  if p.is_file() and p.suffix.lower()==".galaxy"), scalars, rows)
        private = [line.split("\t")[1:] for line in rows if line.startswith("WorkerTrigger\t")]
        private.extend([*line.split("\t")[1:],None] for line in rows if line.startswith("ImmediateTrigger\t"))
        inventory = {"scalarFactories":len(scalars)}
        if counts["DirectClaim48"] or counts["GuardedClaim48"] or counts["BranchClaim48"]:
            from ums_scenario.verification.widget_claims import verify_observed_claims
            sources = (p.read_text(encoding="utf-8-sig", errors="replace")
                       for p in root.rglob("*") if p.is_file() and p.suffix.lower() == ".galaxy")
            inventory["observedClaims"] = verify_observed_claims(sources, rows)
        if counts["VisionTable"] or any("DataTableSetRevealer" in r for r in rows):
            inventory["visionTableWrites"]=verify_vision_table(
                (p.read_text("utf-8-sig",errors="replace") for p in root.rglob("*")
                 if p.is_file() and p.suffix.lower()==".galaxy"),counts["VisionTable"])
        from ums_scenario.compiler.regions import placed_regions
        # On script-only maps the creator and event calls live in a real
        # include, while the bank bindings remain in the main script.
        source = (game_source(root) if counts["WindowPreset"] or counts["PlayerBinding"] or counts["RangePointBinding"] or counts["EventRegionBinding"] or counts["CircleEvents"]
                  else (root / "MapScript.galaxy").read_text(encoding="utf-8-sig"))
        workers = verify(source, callbacks, factories, inventory, scalars, private, rows, placed_regions(root))
    if len(workers) < counts["ResumableWait"] + counts["CustomWait"]:
        raise ValueError("Missing compiled callbacks")
    return dict(**inventory, workers=len(workers), dialogCallbacks=len(callbacks), widgetFactories=len(factories), **{key:counts[key] for key in
        ("GalaxyCall","ResumableWait","CustomWait","PrivateCallback","Blocked","Unsupported","Partial")})


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("archive", type=Path)
    cli.add_argument("report", type=Path)
    args = cli.parse_args()
    print(json.dumps(inspect(args.archive,args.report)))
