"""Audit the bank-to-continuation boundary of transient UI workers."""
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
    if not workers and not any(t.text=="UMSW_ResumeFade50" for t in stream):
        return 0
    packed = "".join(t.text for t in stream)
    count = 0
    expected = []
    for owner in sorted(workers,key=int):
        source = workers[owner]
        body = compact(source)
        reads = []
        for call in calls(source):
            if call.name!="UMSW_ResumeFade50":
                continue
            key, child, parent, phase = map(compact,call.args)
            if not fixed_key(key) or slot_address(child)!=key or not phase.isdecimal() or int(phase)<1:
                raise ValueError("Invalid sequence capture address")
            assignment = f"{child}=UMSL47_Claim({key},true,UMSL47_DialogControlLastCreated());"
            replay = f"if(uwPc>={phase}){{UMSW_ResumeFade50({key},{child},{parent},{phase});}}"
            stamp = f'"UMS47.Sequence."+IntToString({parent})'
            if (stamp not in body or body.count(assignment)!=2 or body.count(replay)!=1 or
                    not body.index(assignment)<body.index(replay)<body.rindex(assignment)):
                raise ValueError("Missing or mismatched sequence child "+child)
            reads.append(f"if(step>={phase}&&!UMSW_StageFade50({key},{phase})){{returnfalse;}}")
            count+=1
        if reads:
            expected.append(f"if(owner=={owner}){{{''.join(reads)}}}")
    if not count:
        if "UMSW_StageFade50(" in packed or "UMSW_ResumeFade50(" in packed:
            raise ValueError("Unbound sequence fade runtime")
        return 0
    source = galaxy("SequenceFade50")
    bodies = {compact(source),compact(index_table_names(source))}
    if (sum(packed.count(b) for b in bodies)!=1 or
            packed.count("UMSW_StageFade50(")!=count+1 or
            packed.count("UMSW_ResumeFade50(")!=count+1):
        raise ValueError("Invalid sequence fade runtime")
    load = "".join(expected)+"UMSW_Fields(i,k,false);"
    if packed.count(load)!=1:
        raise ValueError("Missing sequence fade snapshot at frame load")
    from ..compiler.sequence_vacancy import project
    save, drop = project(workers)
    if save:
        prefix = 'UMS_SaveInt("UWNext",uwNextId);'
        completion = 'if(uwRestored!=n){DataTableSetString(true,"UMS.Block","Missing continuation reference");returnfalse;}'
        if (packed.count(prefix+compact(save))!=1 or
                packed.count(completion+compact(drop)+"returntrue;}")!=1):
            raise ValueError("Incomplete sequence vacancy or retirement")
    return count
