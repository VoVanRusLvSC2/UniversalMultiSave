"""Verify the array index, worker and both object identities in a packed map."""
from ums_scenario.verification.packed_tokens import matching_names
from ums_scenario.compiler.player_images import placement
from ums_scenario.compiler import player_history as history
from ums_scenario.parser.lexer import tokens
from ums_scenario.presentation import binding_key
from ums_scenario.templates import galaxy


# The packed verifier builds its own expectation independently of Rust.
def emit(pairs, panel, save):
    image,args=pairs[panel]
    template=galaxy("PlayerImageSave" if save else "PlayerImagePrepare")
    return (template.strip().replace("@panel",panel).replace("@image",image)
            .replace("@childKey",binding_key(image,"Control")).replace("@args",",".join(args)))


def compact(script):
    return "".join(t.text for t in tokens(script))


def verify_player_images(stream, ends, rows):
    entries=[row.split("\t")[1:] for row in rows if row.startswith("PlayerImage\t")]
    claims = {(a[1],a[2]) for row in rows if (a:=row.split("\t"))[0]=="Supported"
              and len(a)>3 and a[3].startswith("Player loop history.")}
    # Native reports publish both directions of the source-to-storage link.
    # Require the paired verdict before checking the actual head and phases.
    prefix = ("16 private seats. Publication, empty stage, recreation, properties and "
              "head rebinding checked. Fade interpolation estimated.")
    for row in rows:
        if not row.startswith("Supported\t") or f"\t{prefix} Private storage " not in row:
            continue
        _,kind,field,detail = row.split("\t")
        slot = history.storage(field,kind)+"[i0]"
        if (detail != f"{prefix} Private storage {slot}" or (kind,field) in claims or
                rows.count(f"Supported\t{kind}\t{slot}\t{prefix} Source {field}") != 1):
            raise ValueError("Invalid UI storage link "+field)
        claims.add((kind,field))
    heads = {}
    for row in rows:
        if row.startswith("PlayerHead49\t"):
            _,kind,field,slot,panel,worker,seat=row.split("\t")
            if (kind,field) not in claims or slot in heads or slot!=history.storage(field,kind)+"[i0]":
                raise ValueError("Invalid UI history "+field)
            claims.remove((kind,field))
            heads[slot]=(kind,field,panel,worker,seat)
    if claims or (heads and not entries):
        raise ValueError("Incomplete UI history")
    positions = {a[2] for row in rows if (a:=row.split("\t"))[0]=="PlayerImageWrites"
                 and "DialogControlSetPosition" in a[3].split(",")}
    funcs = {"UMSF50_PlayerPlacement"+binding_key(image,"Control") for image in positions}
    if funcs != matching_names(stream, "UMSF50_PlayerPlacement"):
        raise ValueError("Missing or orphan player placement")
    if not positions <= {entry[1] for entry in entries}:
        raise ValueError("Unbound player placement")
    if not entries:
        return 0
    wanted={"UMSF48_PlayerPanel","UMS_AutoRestore","UMS_AutoRefresh","UMSF48_PlayerImageRoster","UMSF48_PlayerFrames","UMS_AutoSave","UMS_AutoPrepareFields","UMS_AutoCheckFields"}
    wanted.update(entry[2] for entry in entries)
    if positions:
        wanted.update(funcs)
        wanted.add("UMSX_Prepare")
    if heads:
        wanted.add("UMSX_Prepare")
        wanted.update("UMSF49_Head"+binding_key(field,kind) for kind,field,*_ in heads.values())
    definitions={}
    for i,word in enumerate(stream[:-2]):
        if word.text not in wanted or not i or stream[i-1].text not in {"void","bool"} or stream[i+1].text!="(":
            continue
        brace=ends[i+1]+1
        if stream[brace].text!="{":
            continue
        if word.text in definitions:
            raise ValueError("Repeated player image routine "+word.text)
        definitions[word.text]=brace
    if wanted-set(definitions):
        raise ValueError("Missing player image routines")

    if heads:
        mirrors={slot.split("[")[0] for slot in heads}
        declarations=set()
        # Prepare clears and recreates handles. Its entire transfer is checked below.
        writes={name:0 for name in mirrors}
        start=definitions["UMS_AutoPrepareFields"]
        for i,token in enumerate(stream):
            name=token.text
            if name not in mirrors:
                continue
            if i>=4 and [w.text for w in stream[i-4:i]]==["int","[","16","]"]:
                if name in declarations:
                    raise ValueError("Duplicate UI mirror "+name)
                declarations.add(name)
            elif stream[i+1].text=="[":
                if not start<i<ends[start] and stream[ends[i+1]+1].text=="=":
                    writes[name]+=1
            else:
                raise ValueError("Unexpected UI mirror use "+name)

    def routine(name):
        start=definitions[name]
        return "".join(t.text for t in stream[start+1:ends[start]])

    roster=compact(galaxy("PlayerImageRoster")).split("{",1)[1][:-1]
    if routine("UMSF48_PlayerImageRoster")!=roster:
        raise ValueError("Changed player image roster validation")
    # The table observer wraps dynamic keys uniformly in a packed map.
    # Accept only the two complete bodies, including all error writes.
    panel_body=compact(galaxy("PlayerPanel")).split("{",1)[1][:-1]
    indexed=panel_body.replace("DataTableSetString(true,error,", "DataTableSetString(true,UMSX_TableKey(error),")
    if routine("UMSF48_PlayerPanel") not in (panel_body,indexed):
        raise ValueError("Changed player image panel validation")
    restore=routine("UMS_AutoRestore")
    refresh=routine("UMS_AutoRefresh")
    save=routine("UMS_AutoSave")
    prepare=routine("UMS_AutoPrepareFields")
    check=routine("UMS_AutoCheckFields")
    frames=routine("UMSF48_PlayerFrames")
    if check.count("if(!UMSF48_PlayerFrames()){returnfalse;}")!=1:
        raise ValueError("Missing player image frame check")
    seen=set()
    for panel,image,worker,index,width in entries:
        if panel in seen or image in seen or panel==image:
            raise ValueError("Duplicate player image "+panel)
        seen.update((panel,image))
        body=routine(worker)
        window=panel.replace("[i0]","["+index+"]")
        child=image.replace("[i0]","["+index+"]")
        if image in positions:
            fn="UMSF50_PlayerPlacement"+binding_key(image,"Control")
            expected=compact(placement(image,width)).split("{",1)[1][:-1]
            mapped=expected.replace("DataTableSetString(true,error,", "DataTableSetString(true,UMSX_TableKey(error),")
            layout=routine("UMSX_Prepare").partition("UMSX_EndLayout();")[2]
            if (routine(fn) not in (expected,mapped)
                    or check.count("if(!"+fn+"(false)){returnfalse;}")!=1
                    or layout.count("if(!"+fn+"(true)){returnfalse;}")!=1):
                raise ValueError("Changed player placement "+image)
        if panel in heads or image in heads:
            if width!="16" or panel not in heads or image not in heads:
                raise ValueError("Incomplete UI pair")
            window,child=heads[panel][1],heads[image][1]
            for slot,kind,field in ((panel,"Dialog",window),(image,"Control",child)):
                if heads.pop(slot)!=(kind,field,panel,worker,index):
                    raise ValueError("Wrong UI worker "+field)
                mirror=history.storage(field,kind)
                handoff=history.branch(field,kind)+history.publish(field,kind,index)
                if mirror not in declarations or writes[mirror]!=1 or body.count(handoff)!=1:
                    raise ValueError("Missing UI mirror "+field)
                fn="UMSF49_Head"+binding_key(field,kind)
                if routine(fn)!=compact(history.head(field,kind,panel)).split("{",1)[1][:-1]:
                    raise ValueError("Changed UI history "+field)
                layout=routine("UMSX_Prepare").partition("UMSX_EndLayout();")[2]
                for phase,target in enumerate((save,check,layout)):
                    guard=f"if(!{fn}({phase}))"+"{return"+("false" if phase else "")+";}"
                    if target.count(guard)!=1:
                        raise ValueError("Missing UI history guard "+field)
        for edge in (window+"=uwHandoffNew;",child+"=uwHandoffNew;",
                     "uwHandoffNew=UMSX_DialogControlCreate("+window+",c_triggerControlTypeImage);"):
            if body.count(edge)!=1:
                raise ValueError("Split player image worker "+worker)
        constructor="uwHandoffNew=DialogCreate("
        if body.count(constructor)!=1:
            raise ValueError("Ambiguous player image creation "+worker)
        args=body.split(constructor,1)[1].split(");",1)[0].split(",")
        pairs={panel:(image,args)}
        key=binding_key(panel,"Dialog")
        # Cross-check actual load slots and handoff PCs, independent of the AST report.
        first=definitions[worker]
        words=[t.text for t in stream[first+1:ends[first]]]
        slots=[words[i] for i in range(2,len(words)-3) if words[i-1]=="=" and
               words[i+1:i+4]==["[","uwSlot","]"] and
               (words[i-2]==index or words[i].startswith("uwDataplayergroup"))]
        steps=[words[i] for i in range(2,len(words)-4) if words[i-2:i]==["uwPc","=="] and
               words[i+1:i+6]==[")","{","uwHandoffNew","=","uwHandoff"]]
        if len(steps)!=2 or len(slots)!=2:
            raise ValueError("Ambiguous player image frame "+worker)
        group=next((x for x in slots if x.startswith("uwDataplayergroup")),None)
        cursor=next((x for x in slots if x.startswith("uwDataint")),None)
        if not group or not cursor:
            raise ValueError("Untyped player image frame "+worker)
        # Infer the startup delay from the actual worker. A wait inside
        # the loop has a live group and cannot use the empty-frame rule.
        first_wait=body.find("UMSW_Park(")
        group_init=body.find("PlayerGroupActive()")
        delayed=0<=first_wait<group_init
        case=(galaxy("PlayerFrameCase").replace("@initial",galaxy("PlayerFrameInitial49") if delayed else "").replace("@owner",worker.removeprefix("UMSW_Run"))
              .replace("@panelStep",steps[0]).replace("@imageStep",steps[1]).replace("@panelKey",key)
              .replace("@width",width).replace("@cursor",cursor[6:]).replace("@group",group[6:]))
        flag="boolseen"+worker.removeprefix("UMSW_Run")+"=false;"
        if frames.count(compact(case))!=1 or frames.count(flag)!=1:
            raise ValueError("Wrong player image cursor validation "+worker)
        verify=galaxy("PlayerImageCheck").replace("@modal",args[-1]).replace("@width",width).replace("@window",key).replace("@image",binding_key(image,"Control"))
        if check.count(compact(verify))!=1:
            raise ValueError("Missing player image preflight "+panel)
        readback=(f'i0=0;while(i0<{width}){{k="{key}"+"_"+IntToString(i0);'
                  f'if(!UMSF48_PlayerPanel(k,{args[-1]},{panel},true)){{return;}}')
        if restore.count(readback)!=1:
            raise ValueError("Missing player image panel readback "+panel)
        for script,write in [(save,True),(prepare,False)]:
            prefix=f'i0=0;while(i0<{width}){{k="{key}"+"_"+IntToString(i0);'
            if write:
                prefix+=f'UMS_SaveBool(k+"Live",{panel}>0);'
            if script.count(prefix+compact(emit(pairs,panel,write)))!=1:
                raise ValueError("Incorrect player image transfer "+panel)
        source=binding_key(image,"Control")
        for kind,field,binding in (("Dialog",panel,key),("Control",image,source)):
            register=(f'i0=0;while(i0<{width}){{k="{binding}"+"_"+IntToString(i0);'
                      f'if({field}>0){{UMS_Register{kind}(k,{field});')
            if refresh.count(register)!=1:
                raise ValueError("Missing player image registration "+field)
        expected=f'k="{source}"+"_"+IntToString(i0);if({image}>0){{UMSX_Control(k,{image},true);}}'
        if save.count(expected)!=1:
            raise ValueError("Missing player image properties "+image)
    if heads:
        raise ValueError("Unbound UI history")
    return len(entries)
