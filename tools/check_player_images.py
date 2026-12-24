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
    wanted={"UMS_AutoSave","UMS_AutoPrepareFields","UMS_AutoCheckFields"}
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

    save=routine("UMS_AutoSave")
    prepare=routine("UMS_AutoPrepareFields")
    check=routine("UMS_AutoCheckFields")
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
        verify=galaxy("PlayerImageCheck").replace("@width",width).replace("@window",key)
        if check.count(compact(verify))!=1:
            raise ValueError("Missing player image preflight "+panel)
        for script,write in [(save,True),(prepare,False)]:
            prefix=f'i0=0;while(i0<{width}){{k="{key}"+"_"+IntToString(i0);'
            if write:
                prefix+=f'UMS_SaveBool(k+"Live",{panel}>0);'
            if script.count(prefix+compact(emit(pairs,panel,write)))!=1:
                raise ValueError("Incorrect player image transfer "+panel)
        source=binding_key(image,"Control")
        expected=f'k="{source}"+"_"+IntToString(i0);if({image}>0){{UMSX_Control(k,{image},true);}}'
        if save.count(expected)!=1:
            raise ValueError("Missing player image properties "+image)
    return len(entries)
