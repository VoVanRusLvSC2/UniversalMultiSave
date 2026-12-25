"""Verify the array index, worker and both object identities in a packed map."""
from ums_scenario.compiler.player_images import emit
from ums_scenario.parser.lexer import tokens
from ums_scenario.presentation import binding_key
from ums_scenario.templates import galaxy


def compact(script):
    return "".join(t.text for t in tokens(script))


def verify_player_images(stream, ends, rows):
    entries=[row.split("\t")[1:] for row in rows if row.startswith("PlayerImage\t")]
    if not entries:
        return 0
    wanted={"UMSF48_PlayerPanel","UMS_AutoRestore","UMS_AutoRefresh","UMSF48_PlayerImageRoster","UMSF48_PlayerFrames","UMS_AutoSave","UMS_AutoPrepareFields","UMS_AutoCheckFields"}
    wanted.update(entry[2] for entry in entries)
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
        case=(galaxy("PlayerFrameCase").replace("@owner",worker.removeprefix("UMSW_Run"))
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
    return len(entries)
