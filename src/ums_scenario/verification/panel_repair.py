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
        if t.text in {"UMS_AutoSave","UMS_AutoPrepareFields","UMS_AutoCheckFields","UMSX_Prepare"} and stream[i+1].text=="(":
            begin = ends[i+1]+1
            if stream[begin].text=="{":
                phases[t.text] = "".join(local.sub(r"\1",x.text) for x in stream[begin+1:ends[begin]])
    checks = phases.pop("UMS_AutoCheckFields","")
    post = phases.pop("UMSX_Prepare","").partition("UMSX_EndLayout();")[2]
    if len(phases)!=2 or any(body.count("UMSP49_Transfer(")!=len(entries) for body in phases.values()):
        raise ValueError("Incomplete panel repair phases")
    helper = "".join(t.text for t in tokens(galaxy("PanelRepair49")+galaxy("PanelAudit50")))
    packed = "".join(t.text for t in stream)
    routed = helper
    for name in ("UMS.VerifyError", "UMS.Block"):
        routed = routed.replace(f'true,"{name}"', f'true,UMSX_TableKey("{name}")')
    if packed.count(helper)!=1 and packed.count(routed)!=1:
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
    verify_panel_audit(entries, roots, phases["UMS_AutoSave"], phases["UMS_AutoPrepareFields"], checks, post)
    return len(entries)


def verify_panel_audit(entries, roots, capture, prepare, checks, post):
    from ..analysis.ui_graph import grid_key

    parents = {root:host for _,_,root,host in roots}
    targets = [(child, parent, kind) for _,_,child,parent,kind,_ in entries]
    targets.extend((root, host, "c_triggerControlTypePanel") for root, host in parents.items())
    if checks.count("UMSP50_Record(")!=len(targets) or post.count("UMSP50_Result(")!=len(targets):
        raise ValueError("Incomplete panel validation")
    before = capture.partition("UMSP49_")[0]
    after = prepare.rpartition("UMSP49_")[2].partition("UMSL47_LinkEnd(false);")[0]
    if "UMSL47_LinkEnd(false);" not in prepare or any(
        body.count("UMSP50_Index(")!=len(targets) for body in (before,after,capture,prepare)
    ):
        raise ValueError("Incomplete or out-of-order panel anchor registration")
    for path, parent, native in targets:
        panel = "true" if path in parents else "false"
        owner = grid_key(parent) if panel=="false" else '"'+binding_key(parent,"Dialog")+'"'
        root = owner if parent in parents else '""'
        key = "k="+grid_key(path)+";"
        # Validation and readback must cover exactly the saved iteration space.
        axes = ["i"+str(i) for i in range(path.count("["))]
        head, marker, _ = capture.partition(key+"UMSP49_")
        if not marker:
            raise ValueError("Missing panel capture "+path)
        prefix = ""
        for axis in reversed(axes):
            head, loop, size = head.rpartition(axis+"=0;while("+axis+"<")
            if not loop or not size.endswith("){") or ";" in size:
                raise ValueError("Missing panel capture loop "+path)
            prefix = loop+size+prefix
        close = "".join(axis+"+=1;}" for axis in reversed(axes))
        anchor = f"UMSP50_Index({grid_key(path)},{path},{owner},{parent},{native},{panel});"
        if any(phase.count(prefix+anchor+close)!=1 for phase in (before,after)):
            raise ValueError("Misbound panel anchor "+path)
        for phase,call in ((checks,f"UMSP50_Record(k,{root},{panel})"),
                           (post,f"UMSP50_Result(k,{path},{owner},{parent},{native},{panel})")):
            if phase.count(prefix+key+"if(!"+call+"){returnfalse;}"+close)!=1:
                raise ValueError("Misbound panel validation "+path)
