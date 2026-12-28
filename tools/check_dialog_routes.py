"""Verify dialog constructors, source claims, click handlers and shared panels."""
import re
from collections import Counter

from ums_scenario.verification.packed_tokens import compact_script
from ums_scenario.parser.lexer import tokens
from ums_scenario.presentation import binding_key
from ums_scenario.templates import galaxy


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


def verify_dialogs(stream, ends, callbacks, rows=()):
    indexed = {"UMSX_Retire"+binding_key(r[2],"Dialog")
               for line in rows if line.startswith("AtomicWindow50\tDialog\t")
               for r in [line.split("\t")] if r[2].endswith("[i0]")}
    if not indexed.issubset(callbacks):
        raise ValueError("Missing indexed family retirement")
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
        if t.text not in callbacks or stream[i+1].text!="(":
            continue
        after=ends[i+1]+1
        definition=i>0 and stream[i-1].text=="void"
        args=[x.text for x in stream[i+2:after-1]]
        expected=(["int","i0"] if definition else ["i0"]) if t.text in indexed else []
        if args!=expected:
            raise ValueError(f"Incorrect dialog callback arguments {t.text}")
        if definition and stream[after].text=="{":
            if ends[after]==after+1:
                raise ValueError(f"Empty dialog callback {t.text}")
            bodies[t.text]+=1
        elif i<prepare_end and stream[after].text==";" and not definition:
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
    wait_sites = {r.split("\t")[1] for r in rows if r.startswith("WindowRecipe49\t")}
    replay = {}
    for row in rows:
        if row.startswith("BorrowedReplay49\t"):
            _,kind,path,owner = row.split("\t")
            key = '"'+binding_key(path,kind)+'"'
            if kind!="Control" or key not in borrowed or key in replay:
                raise ValueError(f"Unbound replay claim {path}")
            replay[key] = "UMSX_Scalar"+binding_key(owner,"Dialog")
    restored = set()
    anonymous = {line.split("\t")[1] for line in rows if line.startswith("AnonymousWidget48\t")}
    if not anonymous.issubset({path for _,path,_ in factories.values()}):
        raise ValueError("Anonymous control missing from UI factory manifest")
    expected={key[:-1]+'_"': info for key,info in factories.items()}
    found=Counter()
    for source in sources:
        if "UMSL47_Claim" not in source:
            continue
        lexed = list(tokens(source))
        stream=[t.text for t in lexed]
        if borrowed and wait_sites and "UMSW49_PrepareWindow" in source:
            from ums_scenario.verification.widget_factory import separate_window_claims
            stream = separate_window_claims(lexed, wait_sites)
        if borrowed:
            if replay and "UMSX_Scalar" in source:
                from ums_scenario.parser.lexer import pairs
                ends = pairs(lexed)
                # A correct original claim cannot stand in for a missing
                # registration inside a reconstructed window, or vice versa.
                outside = stream.copy()
                for i,word in enumerate(stream):
                    if word not in replay.values() or stream[i+1:i+4]!=["(",")","{"]:
                        continue
                    stop = ends[i+3]
                    body = stream[i+4:stop]
                    seen = set()
                    check_borrowed_sources(body, borrowed, seen)
                    required = {key for key,fn in replay.items() if fn==word}
                    if seen!=required or seen & restored or any(body.count(k)!=1 for k in seen):
                        raise ValueError(f"Wrong borrowed slot in {word}")
                    restored.update(seen)
                    outside[i:stop] = [""]*(stop-i)
                check_borrowed_sources(outside, borrowed, seen_borrowed)
            else:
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
    if restored != set(replay):
        raise ValueError("Missing borrowed UI replay claim")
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


def verify_borrowed_replay(stream, rows):
    entries = [r.split("\t") for r in rows if r.startswith("BorrowedReplay49\t")]
    if not entries:
        return
    from ums_scenario.compiler.widget_slots import WidgetSlot
    compact = compact_script(stream)
    for _,kind,path,parent in entries:
        key = binding_key(path,kind)
        slot = WidgetSlot(kind,borrowed=True,replay_parent=parent)
        for save in (True,False):
            widget = f"UMSL47_Widget(k,{path},true,{str(save).lower()});"
            start = f'k="{key}"+"_"+IntToString(i0);'
            route = slot.guard(widget,path,save)
            if any(r.startswith(f"LoopRepair50\tControl\t{path}\t{parent}\t") for r in rows):
                phase = 'UMS_SaveInt(k+"Slot47",2);' if save else 'if(UMS_LoadInt(k+"Slot47")==2&&UMS_LoadBool(k+"UILive")){'
                regions = [part.partition("i0+=1;")[0] for part in compact.split(start)[1:]
                           if phase in part.partition("i0+=1;")[0]]
                target = "".join(t.text for t in tokens(route))
                if (len(regions)!=1 or regions[0].count(target)!=1 or
                        'k+"WasZero49"' not in regions[0].partition(target)[2]):
                    raise ValueError(f"Unverified replay transfer for {path}")
                continue
            route = start + route
            if compact.count("".join(t.text for t in tokens(route)))!=1:
                raise ValueError(f"Unverified replay transfer for {path}")


def verify_click_index(stream, ends, rows=()):
    verify_borrowed_replay(stream, rows)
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
    stock_labels = {}
    artwork = {}
    overlays = {}
    seat_routes = {}
    buttons = set()
    raw_buttons = {}
    edits = set()
    lists = {}
    native_labels = set()
    seat_captions = set()
    for line in rows:
        if line.startswith("SharedRawButton49\t"):
            _,role,field,owner=line.split("\t")
            if role!="Control" or field in raw_buttons:
                raise ValueError(f"Bad shared raw button {field}")
            raw_buttons[field]=owner
        if line.startswith(("SharedCheck49\t", "SharedButton49\t")):
            _, role, field, owner, callback, handle = line.split("\t")
            if role != "Control" or field in stock_labels or not field.endswith("[i0]"):
                raise ValueError(f"Bad shared event route {field}")
            stock_labels[field] = owner
            if line.startswith("SharedButton49"):
                buttons.add(field)
                if (callback, handle)==("-", "-"):
                    continue
            seat_routes[field] = callback, handle
        if line.startswith("DerivedArt50\t"):
            _, role, field, owner, kind = line.split("\t")
            if (role!="Control" or field in stock_labels or kind not in {"Label","Image"}
                    or field.endswith("[i0]") != (kind=="Image")):
                raise ValueError(f"Bad overlay child {field}")
            overlays[field] = owner
            artwork[field] = kind
            stock_labels[field] = owner
        if line.startswith("SharedArtwork49\t"):
            _, role, field, owner, kind = line.split("\t")
            if role!="Control" or field in stock_labels or "[" in field or kind not in {"Label","Image"}:
                raise ValueError(f"Bad shared artwork {field}")
            artwork[field]=kind
            stock_labels[field]=owner
        if line.startswith("SharedList50\t"):
            _,role,field,owner,kind,count=line.split("\t")
            if (role!="Control" or field in stock_labels or not field.endswith("[i0]")
                    or kind not in {"c_triggerControlTypePulldown","c_triggerControlTypeListBox"}
                    or not count.isdigit() or int(count)<1):
                raise ValueError(f"Bad shared list {field}")
            lists[field]=(kind,count)
            stock_labels[field]=owner
        if line.startswith("SharedEdit49\t"):
            _,role,field,owner=line.split("\t")
            if role!="Control" or field in stock_labels or not field.endswith("[i0]"):
                raise ValueError(f"Bad shared edit {field}")
            edits.add(field)
            stock_labels[field]=owner
        if line.startswith("SharedNativeLabel49\t"):
            _,role,field,owner=line.split("\t")
            if role!="Control" or field in stock_labels or not field.endswith("[i0]"):
                raise ValueError(f"Bad native label {field}")
            native_labels.add(field)
            stock_labels[field]=owner
        if line.startswith("SharedSeatCaption50\t"):
            _,role,field,owner=line.split("\t")
            if role!="Control" or field in stock_labels or not field.endswith("[i0]"):
                raise ValueError(f"Bad seat caption {field}")
            seat_captions.add(field)
            stock_labels[field]=owner
        if line.startswith("SharedLabel49\t"):
            _, role, field, owner = line.split("\t")
            if role != "Control" or field in stock_labels:
                raise ValueError(f"Bad shared stock label {field}")
            stock_labels[field] = owner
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
    attached = {}
    active = {}
    leaders = {}
    split = {r[2]:r[3] for r in (line.split("\t") for line in rows) if r[0]=="SplitChild48"}
    for line in rows:
        if line.startswith("ActiveCaption50\t"):
            _,role,field,owner,anchor,size = line.split("\t")
            if (role!="Control" or field in attached or field not in seat_captions or
                    owner in factories or stock_labels[field]!=owner or not 2<=int(size)<=30 or
                    not any(r.startswith(f"ChildRebind\tControl\t{anchor}\tSingle constructor on {owner},") for r in rows)
                    or not any(r.startswith(f"BuilderSurface50\tDialog\t{owner}\t") for r in rows)):
                raise ValueError(f"Bad attached active caption {field}")
            attached[field]=anchor
            leaders.setdefault(anchor,field)
            active[field]=size
            continue
        if not line.startswith("AttachedButton50\t"):
            continue
        _,role,field,owner,anchor,alias = line.split("\t")
        if (role!="Control" or field in attached or field not in buttons or field not in seat_routes
                or owner in factories or stock_labels[field]!=owner or split.get(anchor)!=owner
                or not any(r.startswith(f"BuilderControl49\tControl\t{anchor}\t{owner}\tc_triggerControlTypeLabel\tRaw48\t") for r in rows)):
            raise ValueError(f"Bad attached button {field}")
        callback,handle = seat_routes[field]
        if alias!="-":
            target=field.removesuffix("[i0]")+"[EventPlayer()]"
            if f"LocalClick49\tControl\t{field}\t{handle}\t{callback}\t{target}\t1\t{alias}" not in rows:
                raise ValueError(f"Missing attached button event alias {field}")
        attached[field]=anchor
        leaders.setdefault(anchor,field)
    broadcasts = {}
    for line in rows:
        if line.startswith("BroadcastButton50\t"):
            _, role, field, owner = line.split("\t")
            if (role!="Control" or field in broadcasts or field not in buttons or field in raw_buttons
                    or stock_labels[field]!=owner or special.get(owner) not in {"named","host"}):
                raise ValueError(f"Bad broadcast button {field}")
            broadcasts[field]=owner
    if {field for field in buttons if special.get(stock_labels[field]) in {"named","host"}} != set(broadcasts):
        raise ValueError("Missing broadcast button proof")
    if any(field not in buttons or stock_labels[field]!=owner for field,owner in raw_buttons.items()):
        raise ValueError("Missing shared raw button owner")
    for field, owner in stock_labels.items():
        expected = "UMSX_libNtve_gf_CreateDialogItemButton" if field in buttons and field not in raw_buttons else "UMSX_DialogControlCreate"
        if field in native_labels:
            expected="UMSX_libNtve_gf_CreateDialogItemLabel"
        if field in artwork:
            expected="UMSX_libNtve_gf_CreateDialogItem"+artwork[field]
            if field in overlays:
                if (special.get(owner)!="host" or field in captions
                        or (artwork[field]=="Label" and special.get(field)!="child")):
                    raise ValueError(f"Incomplete overlay child {field}")
            elif special.get(field)!="child" or special.get(owner) not in {"named","host"} or (artwork[field]=="Label")!=(field in captions):
                raise ValueError(f"Incomplete shared artwork {field}")
        if owner_checks.get(field) != owner or factories.get(field, ())[-1:] != (expected,):
            raise ValueError(f"Missing stock label factory or owner {field}")
    if any(field not in factories or special.get(field)!="child" for field in captions):
        raise ValueError("Shared caption without scalar factory")
    for field, owner in owner_checks.items():
        if (field not in factories or factories[field][:2]!=("Control",owner.removesuffix("[i0]"))
                or (field not in attached and (owner not in factories or factories[owner][0]!="Dialog"))):
            raise ValueError(f"Bad shared control owner {field}")
    from ums_scenario.verification.shared_windows import verify as verify_windows
    verify_windows(stream, ends, rows, factories)
    if labels.keys() - factories.keys():
        raise ValueError("Shared label without factory")
    if any((kind, field) not in claims.values() for field, (kind, _, _) in factories.items()):
        raise ValueError("Shared factory without checkpoint routing")
    if not claims:
        return 0
    words = [token.text for token in stream]
    if active:
        expected = [token.text for token in tokens(galaxy("ActiveCaption50"))]
        starts = [i-1 for i, word in enumerate(words) if word == "UMSF50_CaptionMask"
                  and i and words[i-1] == "int"]
        if len(starts)!=1 or words[starts[0]:starts[0]+len(expected)]!=expected:
            raise ValueError("Missing or altered caption mask remapping")
    if seat_captions:
        expected = [token.text for token in tokens(galaxy("SharedSeatCaption50"))]
        starts = [i-1 for i, word in enumerate(words) if word == "UMSF50_CaptureSeatCaption"
                  and i and words[i-1] == "void"]
        if len(starts) != 1 or words[starts[0]:starts[0]+len(expected)] != expected:
            raise ValueError("Missing or altered shared seat caption validators")
    if seat_routes:
        # Match complete tokens so a string literal or similarly named wrapper cannot
        # stand in for the actual listener. Index just the symbols used by claims.
        symbols = {word for pair in seat_routes.values() for word in pair}
        positions = {word: [] for word in symbols}
        for i, word in enumerate(words):
            if word in positions:
                positions[word].append(i)
        for field, (callback, handle) in seat_routes.items():
            root = field.removesuffix("[i0]")
            registration = [handle, ",", "c_playerAny", ",", "c_invalidDialogControlId", ",",
                            "c_triggerControlEventTypeClick" if field in buttons else "c_triggerControlEventTypeChecked", ")"]
            creation = [handle, "=", "TriggerCreate", "(", f'"{callback}"', ")"]
            listeners = [i for i in positions[handle] if i >= 2 and words[i-2] in
                         ("TriggerAddEventDialogControl", "UMSX_TriggerAddEventDialogControl")
                         and words[i-1] == "(" and words[i:i+len(registration)] == registration]
            bodies = [i for i in positions[callback] if words[i+1:i+2] == ["("]
                      and words[ends[i+1]+1:ends[i+1]+2] == ["{"]]
            creates = sum(words[i:i+len(creation)] == creation for i in positions[handle])
            if len(bodies) != 1 or len(listeners) != 1 or creates != 1:
                raise ValueError(f"Missing shared control listener {field}")
            start = ends[bodies[0]+1]+1
            # Expanded can extract actions into a synchronous zero-argument helper.
            # Follow only the helper actually called from this registered callback.
            spans = [(start, ends[start])]
            for i in range(start, ends[start]):
                if re.fullmatch(r"UMSX_Action[0-9]+", words[i]) and words[i+1:i+4] == ["(", ")", ";"]:
                    targets = [j+3 for j, token in enumerate(words) if token == words[i] and
                               words[j-1] == "bool" and words[j+1:j+4] == ["(", ")", "{"]]
                    if len(targets) != 1:
                        raise ValueError(f"Bad shared event route dispatch {field}")
                    spans.append((targets[0], ends[targets[0]]))
            alias = [root, "[", "EventPlayer", "(", ")", "]"]
            event = ["EventDialogControl", "(", ")"]
            variants = [event + ["=="] + alias, alias + ["=="] + event]
            if sum(words[i:i+len(variants[0])] in variants for lo, hi in spans for i in range(lo, hi)) != 1:
                raise ValueError(f"Missing shared checkbox comparison {field}")
    definitions = {}
    prepared = set()
    attached_order = []
    for i, word in enumerate(words):
        if (word.startswith(("UMSF47_Shared","UMSF47_Labels","UMSF47_Probe","UMSF47_Caption","UMSF48_Owner")) and words[i+1:i+2]==["("]
                and words[i-1] in ("int","bool")):
            brace = ends[i+1]+1
            if word in definitions or words[brace]!="{":
                raise ValueError(f"Invalid shared factory {word}")
            definitions[word] = "".join(words[brace:ends[brace]])
    if lists:
        # Compare tokens, so a similarly named helper or a missing branch
        # cannot satisfy the contract by leaving a diagnostic string intact.
        for template in [galaxy("RegisteredList50")] + [
            galaxy("SharedList50").replace("@key", binding_key(field,"Control"))
            .replace("@kind", kind).replace("@rows", count)
            for field,(kind,count) in lists.items()
        ]:
            expected = [t.text for t in tokens(template)]
            if sum(words[i:i+len(expected)] == expected for i,t in enumerate(words)
                   if t == expected[0] and words[i+1:i+2] == expected[1:2]) != 1:
                raise ValueError(f"Missing or altered shared list helper {expected[1]}")
    phases = {"UMS_AutoRefresh", "UMS_AutoCheckFields", "UMS_AutoSave", "UMS_AutoPrepareFields"}
    seen = Counter()
    dimensions = {}
    for i, fn in enumerate(words):
        readback = fn=="UMSX_Prepare" and stock_labels
        if (not readback and fn not in phases) or words[i+1:i+2] != ["("]:
            continue
        brace = ends[i+1]+1
        if words[brace] != "{":
            continue
        stop = ends[brace]
        last_window = None
        keys = [j for j in range(brace+3, stop) if words[j-2]=="=" and words[j-1].startswith('"A')]
        for pos, j in enumerate(keys):
            key = words[j-1]
            if key not in claims:
                continue
            kind, field = claims[key]
            probe = ("UMSF50_List"+key.strip('"') if field in lists else
                     "UMSF49_SharedEdit" if field in edits else
                     "UMSF50_SeatCaption" if field in seat_captions else
                     "UMSF49_ArtworkLabel" if field in native_labels else
                     "UMSF50_OverlayImage" if field in overlays and artwork[field]=="Image" else
                     "UMSF49_Artwork"+artwork[field] if field in artwork else
                     "UMSF49_SharedButton" if field in buttons else
                     "UMSF49_SharedCheck" if field in seat_routes else "UMSF49_SharedLabel")
            section = words[j+1:keys[pos+1]-3 if pos+1<len(keys) else stop]
            block = "".join(word.removeprefix("umsLocal_").rstrip("_")
                            if re.fullmatch(r"umsLocal_(k|p|mask|i0)_*", word) else word
                            for word in section)
            mapped = ('UMSF50_CaptionMask(UMS_LoadInt(k+"Slots47")-1,UMS_LoadInt(k+"Seats48"),'
                      +active.get(field,"0")+')')
            if readback:
                if field not in stock_labels:
                    continue
                required = ["p="+field+";", 'mask+1!=UMS_LoadInt(k+"Slots47")',
                            "UMSF48_Owner"+key.strip('"')+"(p)", probe+"(k,p,false)", "UMSX_CheckStock47(k,p)"]
                if field in active:
                    required[1]="mask!="+mapped
                if "UMSX_EndLayout" not in words[brace:j] or not all(item in block for item in required):
                    raise ValueError(f"Missing shared label readback {field}")
                seen[key,fn] += 1
                continue
            if field in stock_labels:
                if fn=="UMS_AutoSave" and field in lists:
                    control_type,count=lists[field]
                    factory=definitions.get("UMSF47_Shared"+key.strip('"'),"")
                    if ("UMSF50_ListCapture" not in section or f"if(p>0){{UMSF50_ListCapture(k,p,{control_type});}}" not in block
                            or f"UMSX_DialogControlCreate(owner,{control_type})" not in factory
                            or factory.count("UMSX_DialogControlAddItem(")!=int(count)):
                        raise ValueError(f"Incomplete shared list {field}")
                if fn=="UMS_AutoSave" and field in seat_captions and "UMSF50_CaptureSeatCaption(k,p);" not in block:
                    raise ValueError(f"Missing caption capture {field}")
                if fn=="UMS_AutoSave" and "UMSX_StockPosition47(p);" not in block:
                    raise ValueError(f"Missing shared label capture {field}")
                if fn=="UMS_AutoCheckFields" and probe+"(k,0,true)" not in block:
                    raise ValueError(f"Missing shared label preflight {field}")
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
                if field in overlays or (field in broadcasts and special.get(broadcasts[field])=="host"):
                    target = "UMSF47_Probe"+binding_key(owner_checks[field],"Dialog")+"()"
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
                if field in active and int(active[field])!=dimensions[key]:
                    raise ValueError(f"Wrong active caption width {field}")
                if field in active and fn=="UMS_AutoPrepareFields":
                    expected.append("mask="+mapped+";")
                else:
                    expected.append('mask=UMS_LoadInt(k+"Slots47")-1;')
                expected.append("mask>="+str(1<<dimensions[key]))
                if field in active and fn=="UMS_AutoCheckFields":
                    expected.append(mapped+"<0")
                if field in factories:
                    _, parent, creator = factories[field]
                    factory = "UMSF47_Shared" + key.strip('"')
                    source = definitions.get(factory, "")
                    if "id="+creator+"(" not in source or "if(id<=0){return0;}" not in source:
                        raise ValueError(f"Missing guarded shared constructor {field}")
                    if field in raw_buttons:
                        required=("id=UMSX_DialogControlCreate(owner,c_triggerControlTypeButton);",
                                  "UMSX_DialogControlSetSize(id,PlayerGroupAll(),",
                                  "UMSX_DialogControlSetPosition(id,PlayerGroupAll(),",
                                  "UMSX_libNtve_gf_SetDialogItemText(id,")
                        if any(source.count(part)!=1 for part in required):
                            raise ValueError(f"Missing shared raw button baseline {field}")
                    if field in captions and fn=="UMS_AutoCheckFields":
                        helper = "UMSF47_Caption"+key.strip('"')
                        proof = definitions.get(helper, "")
                        expected.append("mask>0&&!"+helper+"()")
                        if ('StringToText("")' not in source or 'UMSX_BankKeyExists(' not in proof
                                or '"NameT"+record+"Prop16"' not in proof or 'UMS_LoadInt(record+"Prop")&16' not in proof
                                or key[:-1]+'u"+IntToString(seat)' not in proof or "returnfound;" not in proof):
                            raise ValueError(f"Missing shared caption journal proof {field}")
                    if kind=="Control":
                        named = special.get(parent)=="named" or field in attached
                        parent_field = parent if named else parent+"[i0]"
                        if ((field not in attached and parent_field not in factories) or "owner="+parent+(";" if named else "[slot]") not in source
                                or source.count("DialogControlGetDialog(id)!=owner")!=2):
                            raise ValueError(f"Missing shared parent proof {field}")
                        if field in attached:
                            owner_key = binding_key(parent_field,"Dialog")
                            if fn=="UMS_AutoCheckFields":
                                expected.append('((mask>0)!=UMS_LoadBool("'+owner_key+'Live"))')
                                leader = leaders[attached[field]]
                                if field!=leader:
                                    expected.append('mask+1!=UMS_LoadInt("'+binding_key(leader,"Control")+'Slots47")')
                            elif fn=="UMS_AutoPrepareFields":
                                anchor_key = '"'+binding_key(attached[field],"Control")+'"'
                                earlier = words[brace:j]
                                if ("UMSX_UI"+owner_key not in earlier or anchor_key not in earlier or
                                        earlier.index("UMSX_UI"+owner_key)>=earlier.index(anchor_key)):
                                    raise ValueError(f"Out-of-order attached control {field}")
                                attached_order.append(field)
                        elif fn=="UMS_AutoCheckFields":
                            expected.append('UMS_LoadInt("'+binding_key(parent_field,"Dialog")+'Slots47")<=1')
                            if field in broadcasts or field in overlays:
                                expected.append('mask==0&&UMS_LoadInt("'+binding_key(parent_field,"Dialog")+'Slots47")>1')
                        elif parent_field not in prepared:
                            raise ValueError(f"Shared control before parent {field}")
                    if fn=="UMS_AutoPrepareFields":
                        if field in attached or field in broadcasts or field in artwork or field in raw_buttons or field in native_labels or field in seat_captions or field in edits or field in lists:
                            expected.append("if(mask==0&&p>0){UMS_RegisterControl(k,0);UMSL47_ForgetControl(p);DialogControlDestroy(p);p=0;}")
                        expected.append("p="+factory+"(p);")
                        if kind=="Dialog":
                            last_window = field
                            expected.extend(["umsSharedNew47=0;", "umsSharedNew47=p;"])
                        if field in labels:
                            if last_window != parent_field:
                                raise ValueError(f"Stale shared decoration parent {field}")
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
    if attached_order!=list(attached):
        raise ValueError("Incomplete or reordered attached buttons")
    for key, (_, field) in claims.items():
        if field in stock_labels and seen[key,"UMSX_Prepare"] != 1:
            raise ValueError(f"Missing shared label readback {field}")
        for fn in phases:
            if seen[key,fn] != 1:
                raise ValueError(f"Expected one shared UI route {field} in {fn}")
    return len(claims)


def verify_external_layouts(stream, ends, rows):
    entries=[r.split("\t") for r in rows if r.startswith("ExternalLayout49\t")]
    transparent=[r.split("\t")[2] for r in rows if r.startswith("TransparentLayout49\t")]
    passive=[r.split("\t") for r in rows if r.startswith("PassiveLayout49\t")]
    claims={r.split("\t")[2] for r in rows if r.startswith("Supported\tControl\t") and "\tPassive XML binding." in r}
    if (claims!={r[2] for r in passive} or len(passive)!=len(claims) or
            not {tuple(r[1:]) for r in passive}<={tuple(r[1:]) for r in entries}):
        raise ValueError("Unverified passive layout source")
    if not set(transparent)<={r[2] for r in entries}:
        raise ValueError("Missing external source for transparent frame")
    if not entries:
        return
    from ums_scenario.templates import galaxy
    from ums_scenario.parser.lexer import tokens
    words=[t.text for t in stream]
    compact="".join(words)
    if passive:
        helper="".join(t.text for t in tokens(galaxy("PassiveLayout49")))
        if compact.count(helper)!=1:
            raise ValueError("Altered passive layout check")
        phases=("UMS_AutoSave","UMS_AutoCheckFields","UMSX_Prepare")
        bodies={}
        for i,name in enumerate(words):
            if name in phases and words[i+1:i+2]==["("]:
                start=ends[i+1]+1
                if words[start]=="{":
                    bodies[name]="".join(words[start+1:ends[start]])
        for _,kind,field,layout in passive:
            key=binding_key(field,"Control")
            for phase,name in enumerate(phases):
                call=f'if(!UMSF49_PassiveLayout("{key}",{field},{kind},{layout},{phase}))'
                if bodies.get(name,"").count(call)!=1:
                    raise ValueError(f"Missing layout check {field} in {name}")
    expected="".join(t.text for t in tokens(galaxy("ExternalLayout49")))
    # The table tracker wraps computed keys. Its reserved-prefix return
    # must precede all journal writes for this scoped UMS.xml marker.
    variants=[expected]
    if 'stringUMSX_TableKey(stringname){stringindexKey;if(name==null||name==""||StringSub(name,1,3)=="UMS"||StringLength(name)>128){returnname;}' in compact:
        variants.append(expected.replace("DataTableSetString(true,xmlKey,layout)",
                                         "DataTableSetString(true,UMSX_TableKey(xmlKey),layout)"))
    if sum(compact.count(v) for v in variants)!=1:
        raise ValueError("Missing or altered external layout guard")
    if transparent:
        helper="".join(t.text for t in tokens(galaxy("TransparentLayout49")))
        if compact.count(helper)!=1:
            raise ValueError("Missing inherited alpha reset")
        normalized="".join("k" if re.fullmatch("umsLocal_k_*",word) else word for word in words)
        for field in transparent:
            if normalized.count(f"UMSF49_RestoreTransparent(k,{field});")!=1:
                raise ValueError(f"Missing inherited alpha route for {field}")
    saves=[]
    for i, word in enumerate(words):
        if word=="UMS_AutoSave" and words[i+1:i+2]==["("]:
            start=ends[i+1]+1
            if words[start]=="{":
                saves.append("".join("k" if re.fullmatch("umsLocal_k_*",w) else w
                                     for w in words[start:ends[start]]))
    if len(saves)!=1 or saves[0].count("UMSF49_SaveLayout(")!=len(entries):
        raise ValueError("Incomplete external layout save")
    for _,kind,field,layout in entries:
        key=binding_key(field,"Control")
        snippet=(f'k="{key}";UMS_SaveBool(k+"Live",{field}>0);'
                 f'if(!UMSF49_SaveLayout(k,{field},{kind},{layout})){{return;}}')
        if saves[0].count(snippet)!=1 or f'LayoutBinding\t{kind}\t{field}\t {layout}' not in rows:
            raise ValueError(f"Incorrect external layout route for {field}")


def verify_stock_panels(stream, ends, rows):
    """Match live sampling and deferred readback to the same checkpoint key."""
    from ums_scenario.verification.stock_slots import verify_stock_slots
    verify_external_layouts(stream, ends, rows)
    verify_stock_slots(stream, ends, rows)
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
    panels={row.split("\t")[2]:row.split("\t")[3] for row in rows if row.startswith("StartupPosition48\tControl\t")}
    sized={row.split("\t")[2]:row.split("\t")[3] for row in rows if row.startswith("StartupSize49\tControl\t")}
    buttons={r.split("\t")[2] for r in rows if r.startswith("LayoutBinding\tc_triggerControlTypeButton\t")
             and r.split("\t")[2] in panels}
    if buttons & sized.keys():
        raise ValueError("Unexpected size for stock button")
    if any(panels.get(k)!=v for k,v in sized.items()):
        raise ValueError("Missing sized panel placement")
    if not panels.keys() <= set(claimed):
        raise ValueError("Missing stock position claim for startup panel")
    words=[t.text for t in stream]
    from ums_scenario.templates import galaxy
    check = "void UMSX_CheckStock47"
    expected = [t.text for t in tokens(check + galaxy("StockPosition").split(check,1)[1])]
    starts = [i-1 for i,w in enumerate(words) if w=="UMSX_CheckStock47" and i and words[i-1]=="void"]
    if len(starts)!=1 or words[starts[0]:starts[0]+len(expected)]!=expected:
        raise ValueError("Missing or altered stock control readback")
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
            if field in owned and fn=="UMSX_Prepare" and words[j]=="UMSL48_OwnedReadback":
                args="".join(words[j+2:ends[j+1]])
                prefix=f"k,{field},UMSL47_Owns(k,true,{field})&&"
                if (not drained or words[j-3:j]!=["if","(","!"] or not args.startswith(prefix)
                        or f"UMSL47_ChildLive({field}," not in args or seen[field,"check"]):
                    raise ValueError(f"Incorrect final ownership check for {field}")
                seen[field,"ownership"]+=1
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
    if panels:
        phases = {"UMS_AutoSave": 0, "UMS_AutoCheckFields": 1, "UMSX_Prepare": 2}
        guards = Counter()
        for i, fn in enumerate(words):
            if fn not in phases or words[i+1:i+2]!=["("]:
                continue
            brace=ends[i+1]+1
            if words[brace]!="{":
                continue
            for j in range(brace+1,ends[brace]):
                if words[j] not in ("UMSF48_PanelState","UMSF49_SizedPanel","UMSF49_ButtonState"):
                    continue
                key=words[j+2]
                path=keys.get(key)
                if (path not in panels or (words[j]=="UMSF49_ButtonState")!=(path in buttons) or (words[j]=="UMSF49_SizedPanel")!=(path in sized) or words[j-3:j]!=["if","(","!"] or
                    words[j+2:ends[j+1]]!=[key,",",*re.split(r"(\.)",path),",",panels[path],",",str(phases[fn])]):
                    raise ValueError(f"Incorrect startup panel guard {key} in {fn}")
                guards[path,fn]+=1
        for path in panels:
            for fn in phases:
                if guards[path,fn]!=1:
                    raise ValueError(f"Missing or duplicate startup panel guard {path} in {fn}")
    for binding in links.values():
        for phase in ("UMS_AutoSave","UMS_AutoPrepareFields"):
            if seen[binding,phase]!=1:
                raise ValueError(f"Invalid placement {binding} in {phase}")
    for field in owned:
        if seen[field,"ownership"]!=1:
            raise ValueError(f"Missing final ownership check for {field}")
    for field in claimed:
        for phase in ("sample","write","check"):
            if seen[field,phase]!=1:
                raise ValueError(f"Expected one stock panel {phase} for {field}")
    return len(keys)
