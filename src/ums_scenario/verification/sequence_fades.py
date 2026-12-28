"""Audit the bank-to-continuation boundary of transient UI workers."""
from ..compiler.sequence_fades import fixed_key
from ..frontend.calls import calls
from ..parser.lexer import tokens
from ..presentation import index_table_names
from ..templates import galaxy


def compact(text):
    return "".join(t.text for t in tokens(text))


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
            if not fixed_key(key) or not phase.isdecimal() or int(phase)<1:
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
    return count
