"""Verify the journal and parent handoff in packed startup choice handlers."""
from ums_scenario.presentation import binding_key


def verify_choices(stream, ends, rows):
    choices=[r.split("\t")[1:] for r in rows if r.startswith("ChoiceRows\t")]
    if not choices:
        return 0
    panels={}
    for line in rows:
        if line.startswith("LocalPanel\t"):
            _,trigger,local,child,worker,key=line.split("\t")
            if child in panels or key!=binding_key(child,"Dialog"):
                raise ValueError(f"Ambiguous choice panel {trigger}")
            panels[child]=(local,worker,key)
    wanted={"UMS_AutoRefresh","UMS_AutoSave","UMS_AutoPrepareFields","UMS_AutoCheckFields",
            "UMSF47_StartupSlots","UMSF48_Choice"}
    for _,worker,key in panels.values():
        wanted.update((worker,"UMSF47_Panel"+key))
    body={}
    for i,t in enumerate(stream):
        if t.text not in wanted or not i or stream[i-1].text not in {"bool","void"} or stream[i+1].text!="(":
            continue
        brace=ends[i+1]+1
        if stream[brace].text!="{":
            continue
        if t.text in body:
            raise ValueError(f"Duplicate definition {t.text}")
        body[t.text]="".join(a.text for a in stream[brace+1:ends[brace]])
    if wanted-set(body):
        raise ValueError(f"Missing menu routines {sorted(wanted-set(body))}")

    def require(name,call):
        if body[name].count(call)!=1:
            raise ValueError(f"Wrong menu binding in {name} for {call}")

    require("UMS_AutoSave","if(!UMSF47_StartupSlots(true)){return;}")
    require("UMS_AutoCheckFields","if(!UMSF47_StartupSlots(false)){returnfalse;}")
    require("UMSF48_Choice","!UMSX_ListValid(seat,count)")
    seen=set()
    for path,index,key,sibling in choices:
        base=binding_key(path,"Control")
        if key!=f"{base}_{index}" or key in seen or sibling not in panels:
            raise ValueError(f"Invalid menu key or owner {key}")
        seen.add(key)
        local,worker,host=panels[sibling]
        slot=path.replace("[i0]",f"[{index}]")
        require("UMSF47_StartupSlots",f'if(!UMSF48_Choice("{key}",{slot},save)){{returnfalse;}}')
        require("UMSF47_StartupSlots",f'UMSF47_StartupSlot("{key}",{slot},{sibling},')
        require(worker,f"{local}=DialogControlGetDialog({sibling});")
        require(worker,f"{slot}=DialogControlLastCreated();")
        require("UMS_AutoRefresh",f"UMSF47_Panel{host}(true);")
        require("UMSF47_Panel"+host,f"host=DialogControlGetDialog({sibling});")
        require("UMSF47_Panel"+host,f'UMS_RegisterDialog("{host}",host);')
        for action,value in (("UMS_AutoSave","true"),("UMS_AutoPrepareFields","false")):
            require(action,f'k="{base}"+"_"+IntToString(i0);if({path}>0){{UMSX_Control(k,{path},{value});}}')
        journal=body[worker].replace("UMSX_DialogControlAddItem(","UMSX_AddItem(")
        if "UMSX_AddItem(" not in journal or "DialogControlAddItem(" in journal:
            raise ValueError(f"Missing list journal {worker}")
    if body["UMSF47_StartupSlots"].count("UMSF48_Choice(")!=len(seen):
        raise ValueError("Unreported choice rows")
    return len(seen)
