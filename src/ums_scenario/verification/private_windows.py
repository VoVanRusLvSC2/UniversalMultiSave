"""Validate each private window against its only staged child and bank address."""
from ..parser.lexer import tokens
from ..presentation import binding_key
from ..templates import galaxy


def verify(words, ends, rows):
    entries=[r.split("\t") for r in rows if r.startswith("PrivateWindow49\t")]
    claimed={r.split("\t")[2] for r in rows if r.startswith("Supported\tDialog\t")
             and "\tPrivate window with staged child." in r}
    if not entries and not claimed:
        if "UMSF49_PrivateRecord" in words or "UMSF49_PrivateWindow" in words:
            raise ValueError("Unreported private window")
        return
    if (len(entries)!=len(claimed) or any(len(r)!=4 for r in entries)
            or {r[2] for r in entries}!=claimed):
        raise ValueError("Missing or duplicate private window")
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
    for _,kind,parent,child in entries:
        if kind!="Dialog" or f"StagedInheritance49\tControl\t{child}\t{parent}" not in rows:
            raise ValueError("Unmatched window child "+parent)
        key=binding_key(parent,"Dialog")
        slot=binding_key(child,"Control")
        addr=f'k="{key}";'
        checks={
            "UMS_AutoSave":addr+f'UMS_SaveBool(k+"Live",{parent}>0);if({parent}<=0){{UMS_SaveInt(k+"Life",1);}}else{{UMS_SaveInt(k+"Life",2);}}',
            "UMS_AutoCheckFields":f'if(!UMSF49_PrivateRecord("{key}","{slot}")){{returnfalse;}}',
            "UMS_AutoPrepareFields":addr+f'if(UMS_LoadBool(k+"Live")&&{parent}<=0){{UMSX_UI{key}();}}'
                f'elseif(!UMS_LoadBool(k+"Live")&&UMS_LoadInt(k+"Life")==1&&{parent}>0){{UMSX_Retire{key}();}}',
            "UMS_AutoRestore":addr+f'if(!UMSF49_PrivateWindow(k,{parent})){{return;}}',
        }
        for phase,check in checks.items():
            if bodies[phase].count(check)!=1:
                raise ValueError("Wrong private window transfer "+parent+" in "+phase)
