"""Verify control copies, map initialization and per-control state transfer."""
from collections import Counter

from ums_scenario.parser.lexer import tokens
from ums_scenario.presentation import binding_key

if __package__:
    from .check_dialog_routes import dialog_callbacks, verify_dialogs
else:
    from check_dialog_routes import dialog_callbacks, verify_dialogs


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
        # The native builder uses StockPosition for staged controls with
        # full stock readback. verify_stock_panels checks that path first.
        placed={row.split("\t")[2] for row in rows if row.startswith(
            ("StagedPosition\tControl\t", "StockPosition\tControl\t"))}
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
