"""Validate each private window against its staged children and bank address."""
from ..parser.lexer import tokens
from ..presentation import binding_key, index_table_names
from ..templates import galaxy


def verify(words, ends, rows):
    entries=[r.split("\t") for r in rows if r.startswith("PrivateWindow49\t")]
    claimed={r.split("\t")[2] for r in rows if r.startswith("Supported\tDialog\t")
             and "\tPrivate window with staged child." in r}
    art=[r.split("\t") for r in rows if r.startswith("ArtWindow49\t")]
    histories=[r.split("\t")[2] for r in rows if r.startswith("ArtHistory49\tDialog\t")]
    certified=[r.split("\t")[2] for r in rows if r.startswith("Supported\tDialog\t")
               and "\tPrivate artwork window." in r]
    if certified and (sorted(certified)!=sorted(histories) or sorted(certified)!=sorted(r[2] for r in art)):
        raise ValueError("Incomplete artwork history coverage")
    if len(set(histories))!=len(histories) or set(histories)-{r[2] for r in art}:
        raise ValueError("Invalid history ownership")
    if histories:
        packed="".join(words)
        from ..compiler import art_order
        dependencies={"FixedWindow49":galaxy("FixedWindow49"),"ArtHistory49":art_order.history(histories)}
        if len(histories)>1:
            dependencies["ArtOrder49"]=art_order.order(histories)
        for name,source in dependencies.items():
            variants={"".join(t.text for t in tokens(s)) for s in (source,index_table_names(source))}
            if sum(packed.count(v) for v in variants)!=1:
                raise ValueError("Missing history dependency "+name)
    elif "UMSF49_ArtHandoff" in words and not any(r.startswith(("FamilyHistory50\t","PairHistory50\t")) for r in rows):
        raise ValueError("Unreported window history")
    images = [r.split("\t") for r in rows if r.startswith("ImageWindow50\t")]
    owners = {r[2] for r in images}
    expected_images = {r.split("\t")[2] for r in rows if r.startswith("Supported\tDialog\t")
                       and "Private window with staged child. Shared image slot," in r}
    if expected_images!=owners or len(images)!=len(owners):
        raise ValueError("Incomplete staged image window inventory")
    if images:
        packed = "".join(words)
        if packed.count("".join(t.text for t in tokens(galaxy("ImageWindow50"))))!=1:
            raise ValueError("Missing staged window factory")
        for record in images:
            verify_image_window(rows, record, packed)
    elif "UMSF50_ImageWindow" in words:
        raise ValueError("Unreported staged window factory")
    if not entries and not claimed and not art:
        if "UMSF49_PrivateRecord" in words or "UMSF49_PrivateWindow" in words:
            raise ValueError("Unreported private window")
        return
    if (len(entries)!=len(claimed) or any(len(r)!=4 or not r[3] for r in entries)
            or {r[2] for r in entries}!=claimed):
        raise ValueError("Missing or duplicate private window")
    for row in art:
        if len(row)!=4 or row[1]!="Dialog" or row[2] in claimed or (
                f"DialogLifetime\tDialog\t{row[2]}\tPrivate constructor, 0 children, explicit absence" not in rows):
            raise ValueError("Invalid artwork lifetime")
        claimed.add(row[2])
        entries.append([*row[:3],""])
    from . import window_art
    window_art.verify(words, ends, [(r[2],r[3]) for r in art])
    phases={"UMS_AutoSave","UMS_AutoCheckFields","UMS_AutoPrepareFields","UMS_AutoRestore"}
    bodies={}
    for i,name in enumerate(words[:-2]):
        if name in phases and words[i+1]=="(":
            begin=ends[i+1]+1
            if words[begin]=="{":
                if name in bodies:
                    raise ValueError("Duplicate window phase")
                bodies[name]="".join(words[begin+1:ends[begin]])
    template="".join(t.text for t in tokens(galaxy("PrivateWindow49")))
    if bodies.keys()!=phases or "".join(words).count(template)!=1:
        raise ValueError("Incomplete private window transfer")
    if len(histories)>1:
        expected={"UMS_AutoSave":"if(!UMSF49_ArtOrder(0)){return;}",
                  "UMS_AutoCheckFields":"if(!UMSF49_ArtOrder(1)){returnfalse;}",
                  "UMS_AutoRestore":"if(!UMSF49_ArtOrder(2)){return;}",
                  "UMS_AutoPrepareFields":"if(!UMSF49_ArtOrder(3)){return;}"}
        if words.count("UMSF49_ArtOrder")!=5 or any(bodies[k].count(v)!=1 for k,v in expected.items()):
            raise ValueError("Missing or repeated art order transfer")
        prepare=bodies["UMS_AutoPrepareFields"]
        if prepare.index("UMSF49_ArtOrder")>prepare.index("UMSF49_ArtPrepare"):
            raise ValueError("Artwork sequence applied after a local window")
    from ..source import shape
    selectors={shape(r[2]):r[3].split(",") for r in (line.split("\t") for line in rows) if r[0]=="SelectorArray49"}
    stages={r[2]:r[3:7] for r in (line.split("\t") for line in rows) if r[0]=="StagedChild49"}
    for _,kind,parent,group in entries:
        children=group.split(",") if group else []
        bindings=[r.split("\t")[3:] for r in rows if r.startswith(f"SelectorWindow49\tDialog\t{parent}\t")]
        local = any(r.startswith(f"Supported\tDialog\t{parent}\tPrivate window with staged child. Ordered private children") for r in rows)
        if local and len(children)==1:
            if (rows.count(f"StagedDefault49\tControl\t{group}\t{parent}")!=1 or
                    not any(r.startswith(f"Supported\tControl\t{group}\t") for r in rows) or
                    not any(r.startswith(f"BuilderControl49\tControl\t{group}\t{parent}\tc_triggerControlTypeImage\tChild\t") for r in rows)):
                raise ValueError("Missing stock window child "+parent)
        if local and (bindings or len(set(children))!=len(children) or
                      f"DialogLifetime\tDialog\t{parent}\tPrivate constructor, {len(children)} children, explicit absence" not in rows):
            raise ValueError("Incomplete ordered private family "+parent)
        if bindings or local:
            if (any(child not in children or child not in selectors.get(source,()) for child,source in bindings)
                    or any(child not in stages or stages[child][0]!=parent for child in children)
                    or len({tuple(stages[c][1:3]) for c in children})!=1
                    or any(int(stages[a][3])>=int(stages[b][3]) for a,b in zip(children,children[1:]))):
                raise ValueError("Broken staged selector family "+parent)
        elif group and parent not in owners and f"StagedInheritance49\tControl\t{group}\t{parent}" not in rows:
            raise ValueError("Unmatched window child "+parent)
        if kind!="Dialog":
            raise ValueError("Invalid private window type")
        key=binding_key(parent,"Dialog")
        records="" if children else f'if(!UMSF49_ArtRecord("{key}")){{returnfalse;}}'
        previous=None
        for child in children:
            slot=binding_key(child,"Control")
            records+=f'if(!UMSF49_PrivateRecord("{key}","{slot}")){{returnfalse;}}'
            if previous:
                records+=f'if(!UMSF49_PrivateOrder("{previous}","{slot}")){{returnfalse;}}'
            previous=slot
        addr=f'k="{key}";'
        checks={
            "UMS_AutoSave":addr+f'UMS_SaveBool(k+"Live",{parent}>0);if({parent}<=0){{UMS_SaveInt(k+"Life",1);}}else{{UMS_SaveInt(k+"Life",2);}}',
            "UMS_AutoCheckFields":records,
            "UMS_AutoPrepareFields":addr+f'if(UMS_LoadBool(k+"Live")&&{parent}<=0){{UMSX_UI{key}();}}'
                f'elseif(!UMS_LoadBool(k+"Live")&&UMS_LoadInt(k+"Life")==1&&{parent}>0){{UMSX_Retire{key}();}}',
            "UMS_AutoRestore":addr+f'if(!UMSF49_PrivateWindow(k,{parent})){{return;}}',
        }
        if parent in owners:
            checks["UMS_AutoPrepareFields"]=checks["UMS_AutoPrepareFields"].replace(
                f"UMSX_UI{key}();", f"{parent}=UMSF50_ImageWindow(k,{parent});")
        if parent in histories:
            recipe=galaxy("ArtPrepare49").replace("@key",key).replace("@owner",parent)
            assignment=f'{parent}=UMSF49_ArtHandoff("{key}",{parent},DialogLastCreated());'
            if packed.count(assignment)!=1 or packed.count("".join(t.text for t in tokens(recipe)))!=1:
                raise ValueError("Broken window history "+parent)
            checks["UMS_AutoPrepareFields"]=checks["UMS_AutoPrepareFields"].replace(
                addr,addr+f'if(!UMSF49_ArtPrepare{key}()){{return;}}',1)
            checks["UMS_AutoSave"]+='if(!UMSF49_ArtHistory(k,0,0)){return;}'
            checks["UMS_AutoCheckFields"]+=f'if(!UMSF49_ArtHistory("{key}",1,0)){{returnfalse;}}'
            checks["UMS_AutoRestore"]+=f'if(!UMSF49_ArtHistory(k,2,{parent})){{return;}}'
        for phase,check in checks.items():
            if bodies[phase].count(check)!=1:
                raise ValueError("Wrong private window transfer "+parent+" in "+phase)


def verify_image_window(rows, record, packed):
    """Match the concrete array element and the complete retirement function."""
    from ..compiler.dialogs import retirement

    _, role, parent, path, cell = record
    orders = [r.split("\t") for r in rows if r.startswith(f"ImageOrder50\tDialog\t{parent}\t")]
    if role!="Dialog" or len(orders)!=1 or not cell.isdecimal() or not path.endswith("[i0]"):
        raise ValueError("Invalid shared slot owner "+parent)
    _,_,_,worker,group = orders[0]
    members = group.split(",")
    siblings = ",".join(m for m in members if m!=path)
    if (members.count(path)!=1 or not siblings or
            not any(r.startswith(f"ImageCell50\tControl\t{path}\t{cell}\t{parent}\t{worker}\t") for r in rows)
            or not any(r.startswith(f"ImageArray50\tControl\t{path}\t") for r in rows)
            or rows.count(f"PrivateWindow49\tDialog\t{parent}\t{siblings}")!=1):
        raise ValueError("Incorrect staged window slot "+parent)
    target = path.replace("[i0]",f"[{cell}]")
    members[members.index(path)] = target
    lines, expected = [], []
    retirement(lines, expected, {parent: members}, members, set(),
               cell_keys={target:binding_key(path,"Control")+"_"+cell})
    if not lines or rows.count(expected[0])!=1 or packed.count("".join(t.text for t in tokens(lines[0])))!=1:
        raise ValueError("Invalid staged window retirement "+parent)
