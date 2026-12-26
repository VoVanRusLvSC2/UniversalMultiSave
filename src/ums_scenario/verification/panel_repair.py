"""Verify matching parent and child coordinates in both checkpoint phases."""
import re

from ..presentation import binding_key
from ..templates import galaxy
from ..parser.lexer import tokens


def verify_panel_repairs(stream, ends, rows):
    entries = [r.split("\t") for r in rows if r.startswith("PanelRepair49\t")]
    if not entries:
        if any(t.text=="UMSP49_Transfer" for t in stream):
            raise ValueError("Unreported panel repair")
        return 0
    claims = {r.split("\t")[2] for r in rows if r.startswith(("DirectClaim48\tControl\t","BorrowedSlot48\tControl\t"))}
    phases = {}
    local = re.compile(r"^umsLocal_(k|i[01])_*$")
    for i,t in enumerate(stream[:-2]):
        if t.text in {"UMS_AutoSave","UMS_AutoPrepareFields"} and stream[i+1].text=="(":
            begin = ends[i+1]+1
            if stream[begin].text=="{":
                phases[t.text] = "".join(local.sub(r"\1",x.text) for x in stream[begin+1:ends[begin]])
    if len(phases)!=2 or any(body.count("UMSP49_Transfer(")!=len(entries) for body in phases.values()):
        raise ValueError("Incomplete panel repair phases")
    helper = "".join(t.text for t in tokens(galaxy("PanelRepair49")))
    packed = "".join(t.text for t in stream)
    if packed.count(helper)!=1 and packed.count(helper.replace('true,"UMS.VerifyError"', 'true,UMSX_TableKey("UMS.VerifyError")'))!=1:
        raise ValueError("Modified panel repair runtime")
    seen=set()
    locations={}
    for _,role,path,parent,kind,layout in entries:
        suffix = kind.removeprefix("c_triggerControlType")
        if (role!="Control" or path in seen or parent==path or not {path,parent}<=claims
                or kind!="c_triggerControlType"+suffix or suffix not in {"Image","Label"}
                or layout!=f'"TriggerDialogFrame/TriggerControl{suffix}Template"'):
            raise ValueError("Invalid panel template "+path)
        seen.add(path)
        key = '"'+binding_key(path,role)+'"+"_"+IntToString(i0)'
        if path.endswith("[i0][i1]"):
            key += '+"_"+IntToString(i1)'
        host = '"'+binding_key(parent,role)+'"+"_"+IntToString(i0)'
        args = f'UMSP49_Transfer(k,{path},{host},{parent},{kind},{layout},'
        if (phases["UMS_AutoSave"].count(f'k={key};{args}true);')!=1 or
                phases["UMS_AutoPrepareFields"].count(f'k={key};{path}={args}false);')!=1):
            raise ValueError("Misbound panel child "+path)
        locations.setdefault(parent,{})[path]=phases["UMS_AutoPrepareFields"].index(args)
    checked=set()
    for row in rows:
        if not row.startswith("PanelOrder49\t"):
            continue
        _,role,parent,names=row.split("\t")
        offsets=locations.get(parent,{})
        if (role!="Control" or parent in checked or len(offsets)<2
                or names.split(",")!=sorted(offsets,key=offsets.get)):
            raise ValueError("Panel sibling order mismatch "+parent)
        checked.add(parent)
    roots=[r.split("\t") for r in rows if r.startswith("PanelRoot49\t")]
    if any(body.count("UMSP49_Root(")!=len(roots) for body in phases.values()):
        raise ValueError("Missing or repeated panel root")
    active=set()
    for _,role,parent,host in roots:
        if (role!="Control" or parent in active or parent not in locations or parent not in claims
                or not host.isidentifier() or len(locations[parent])>1 and parent not in checked):
            raise ValueError("Invalid panel root "+parent)
        active.add(parent)
        key='"'+binding_key(parent,role)+'"+"_"+IntToString(i0)'
        args=f'UMSP49_Root(k,{parent},"{binding_key(host,"Dialog")}",{host},'
        prepare=phases["UMS_AutoPrepareFields"]
        if (phases["UMS_AutoSave"].count(f'k={key};{args}true);')!=1 or
                prepare.count(f'k={key};{parent}={args}false);')!=1 or
                prepare.index(args)>=min(locations[parent].values())):
            raise ValueError("Missing or late panel parent "+parent)
    return len(entries)
