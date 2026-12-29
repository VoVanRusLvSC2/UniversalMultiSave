"""Verify matching parent and child coordinates in both checkpoint phases."""
from .packed_tokens import compact_script, has_word, matching_positions
import re

from ..presentation import binding_key
from ..templates import galaxy
from ..parser.lexer import tokens


def verify_panel_repairs(stream, ends, rows):
    shells = [r.split("\t") for r in rows if r.startswith("PanelShell50\t")]
    if len(shells) != sum(stream[i-1].text=="bool" for i in matching_positions(stream, "UMSP50_New")):
        raise ValueError("Panel shell inventory mismatch")
    entries = [r.split("\t") for r in rows if r.startswith("PanelRepair49\t")]
    if not entries:
        if (has_word(stream, "UMSP49_Transfer")
                or any(r.startswith("PanelRows50\t") or "\tClosed template row." in r for r in rows)):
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
    helper = "".join(t.text for t in tokens(galaxy("PanelRepair49")+galaxy("PanelAudit50")+galaxy("PanelSeats50")))
    packed = compact_script(stream)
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
                or layout not in {'""', f'"TriggerDialogFrame/TriggerControl{suffix}Template"'}):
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
    if shells:
        verify_shells(shells, roots, phases, checks, post, stream, ends)
    from .panel_rows import verify_rows
    verify_rows(rows, shells, locations, stream, ends, packed)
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
            seat = f"UMSP50_Seats(k,0,{native},true)" if phase is checks else f"UMSP50_Seats(k,{path},{native},false)"
            if phase.count(prefix+key+"if(!"+call+"||!"+seat+"){returnfalse;}"+close)!=1:
                raise ValueError("Misbound panel validation "+path)


def verify_shells(shells, roots, phases, checks, post, stream, ends):
    from ..native import core
    digest, guard = core.panel_digest, core.panel_guard
    from ..presentation import index_table_names

    hosts = {parent:host for _,_,parent,host in roots}
    save = phases["UMS_AutoSave"]
    prepare = phases["UMS_AutoPrepareFields"]
    seen = set()
    for _,role,host,cell,parent,checksum in shells:
        if role!="Dialog" or hosts.get(parent)!=host or host in seen:
            raise ValueError("Invalid panel host "+host)
        seen.add(host)
        key = binding_key(host, role)
        fn = "UMSP50_Shell"+key
        definitions = [i for i,t in enumerate(stream) if t.text==fn and stream[i-1].text=="bool"]
        if len(definitions)!=1:
            raise ValueError("Missing panel factory "+host)
        i = definitions[0]
        body = " ".join(t.text for t in stream[i-6:ends[ends[i+1]+1]+1])
        if digest(body)!=checksum or "intaliasId="+cell+";" not in body.replace(" ",""):
            raise ValueError("Modified panel factory "+host)
        for phase,block in enumerate((save,checks,prepare,prepare,post)):
            source = guard(key,phase)
            variants = {"".join(t.text for t in tokens(text)) for text in (source,index_table_names(source))}
            if sum(block.count(text) for text in variants)!=1:
                raise ValueError(f"Missing panel host phase {phase} for {host}")
        if (prepare.index(fn+"(2)")>prepare.index("UMSP49_Root(") or
                prepare.index(fn+"(3)")<prepare.rindex("UMSP49_Transfer(")):
            raise ValueError("Unordered panel host "+host)
