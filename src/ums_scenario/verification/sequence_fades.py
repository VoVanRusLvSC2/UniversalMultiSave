"""Audit the bank-to-continuation boundary of transient UI workers."""
from .packed_tokens import compact_script
from ..compiler.sequence_fades import fixed_key
from ..frontend.calls import calls
from ..parser.lexer import tokens
from ..presentation import binding_key, index_table_names
from ..templates import galaxy


def compact(text):
    return "".join(t.text for t in tokens(text))


def slot_address(child):
    """Derive the bank address independently from the destination lvalue."""
    words = [token.text for token in tokens(child)]
    path, suffix = [], []
    i = 0
    while i<len(words):
        if words[i]=="[":
            if i+2>=len(words) or words[i+2]!="]" or not words[i+1].isdecimal():
                raise ValueError("Invalid sequence destination "+child)
            path.append(f"[i{len(suffix)}]")
            suffix.append('+"_"+IntToString('+words[i+1]+')')
            i+=3
        else:
            path.append(words[i])
            i+=1
    return '"'+binding_key("".join(path),"Control")+'"'+"".join(suffix)


def verify(stream, workers):
    resumptions = ("UMSW_ResumeFade50","UMSW_ResumeLocal50")
    if not workers and not any(t.text in resumptions for t in stream):
        return 0
    packed = compact_script(stream)
    count = 0
    expected = []
    captures = []
    for owner in sorted(workers,key=int):
        source = workers[owner]
        body = compact(source)
        reads = []
        writes = []
        for call in calls(source):
            if call.name not in resumptions:
                continue
            key, child, parent, phase, slot = map(compact,call.args)
            if slot!="uwSlot" or not fixed_key(key) or slot_address(child)!=key or not phase.isdecimal() or int(phase)<1:
                raise ValueError("Invalid sequence capture address")
            assignment = f"{child}=UMSL47_Claim({key},true,UMSL47_DialogControlLastCreated());"
            if call.name=="UMSW_ResumeLocal50":
                if not child.isidentifier() or not child.startswith("lv_") or f"{child}=uwData" in body:
                    raise ValueError("Invalid local sequence binding "+child)
                assignment = f"{child}=UMSL47_DialogControlLastCreated();"
            elif child.startswith("lv_"):
                raise ValueError("Local sequence bound as global "+child)
            local = f"uwPinnedChild50_{len(reads)}"
            assignment += f"{local}={child};{local}Stamp=UMSW_ChildStamp50({local});"
            pin = f"UMSW_PinChild50(uwSlot,{key},{local},{local}Stamp);"
            replay = f"if(uwPc>={phase}){{{call.name}({key},{child},{parent},{phase},uwSlot);{pin}}}"
            if body.count(pin)<2:
                raise ValueError("Missing live sequence pin "+child)
            writes.append(f"if(uwStep[i]>={phase}){{UMSW_SaveChild50(i,k,{key});}}")
            stamp = f'"UMS47.Sequence."+IntToString({parent})'
            if (stamp not in body or body.count(assignment)!=2 or body.count(replay)!=1 or
                    not body.index(assignment)<body.index(replay)<body.rindex(assignment)):
                raise ValueError("Missing or mismatched sequence child "+child)
            reads.append(f"if(step>={phase}&&!UMSW_StageFade50({key},{phase},i,k)){{returnfalse;}}")
            count+=1
        if reads:
            captures.append(f"if(uwOwner[i]=={owner}){{{''.join(writes)}}}")
            expected.append(f"if(owner=={owner}){{{''.join(reads)}}}")
    if not count:
        if "UMSW_StageFade50(" in packed or any(n+"(" in packed for n in resumptions):
            raise ValueError("Unbound sequence fade runtime")
        return 0
    source = galaxy("SequenceFade50")
    bodies = {compact(source),compact(index_table_names(source))}
    if (sum(packed.count(b) for b in bodies)!=1 or
            packed.count("UMSW_StageFade50(")!=count+1 or
            sum(packed.count(n+"(") for n in resumptions)!=count+2):
        raise ValueError("Invalid sequence fade runtime")
    save = "".join(captures)+"UMSW_Fields(i,k,true);"
    if packed.count(save)!=1:
        raise ValueError("Missing sequence snapshot at frame save")
    load = "".join(expected)+"UMSW_Fields(i,k,false);"
    if packed.count(load)!=1:
        raise ValueError("Missing sequence fade snapshot at frame load")
    from ..compiler.sequence_vacancy import project
    save, drop = project(workers)
    if save:
        helper = galaxy("SequenceRetired50")
        variants = {compact(helper),compact(index_table_names(helper))}
        if sum(packed.count(b) for b in variants)!=1:
            raise ValueError("Invalid retired sequence generation proof")
        prefix = 'UMS_SaveInt("UWNext",uwNextId);'
        completion = 'if(uwRestored!=n){DataTableSetString(true,"UMS.Block","Missing continuation reference");returnfalse;}'
        if (packed.count(prefix+compact(save))!=1 or
                packed.count(completion+compact(drop)+"returntrue;}")!=1):
            raise ValueError("Incomplete sequence vacancy or retirement")
    return count
