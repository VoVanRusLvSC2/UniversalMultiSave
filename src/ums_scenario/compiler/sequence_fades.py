"""Join projected UI handoffs to frame loading before releasing the bank."""
from ..parser.lexer import tokens
from ..frontend.calls import calls
from ..templates import galaxy


def fixed_key(address):
    """Only copy a compiler key with literal indices into the earlier hook."""
    words = [token.text for token in tokens(address)]
    if not words:
        return False
    root = words[0]
    if len(root)!=19 or not root.startswith('"A') or root[-1]!='"':
        return False
    if not all(c in "0123456789abcdef" for c in root[2:-1]):
        return False
    for i in range(1,len(words),7):
        if (words[i:i+5]!=["+", '"_"', "+", "IntToString", "("] or
                i+6>=len(words) or not words[i+5].isdecimal() or words[i+6]!=")"):
            return False
    return True


def stage_fades(workers, io):
    branches = []
    captures = []
    for owner, (_, worker, _, _) in sorted(workers.items()):
        if "UMSW_ResumeFade50" not in worker and "UMSW_ResumeLocal50" not in worker:
            continue
        # These are generated calls. The AST has already restricted addresses
        # to a binding key followed by zero or more literal array indices.
        reads = []
        writes = []
        for call in calls(worker):
            if call.name not in ("UMSW_ResumeFade50","UMSW_ResumeLocal50"):
                continue
            address, _, _, step, slot = call.args
            if slot!="uwSlot" or not fixed_key(address):
                raise ValueError("Invalid UI sequence slot")
            if not step.isdecimal() or int(step)<1:
                raise ValueError("Invalid UI sequence phase")
            writes.append(f"                if (uwStep[i]>={step}) {{ UMSW_SaveChild50(i,k,{address}); }}")
            reads.append(f"                    if (step>={step} && !UMSW_StageFade50({address},{step},i,k)) {{ return false; }}")
        if reads:
            captures.extend([f"            if (uwOwner[i]=={owner}) {{", *writes, "            }"])
            branches.extend([f"                if (owner=={owner}) {{", *reads, "                }"])
    if not branches:
        return io
    save = "            UMSW_Fields(i,k,true);"
    if io.count(save)!=1:
        raise ValueError("Missing or repeated frame save for UI sequence")
    io = io.replace(save, "\n".join([*captures,save]))
    anchor = "                UMSW_Fields(i,k,false);"
    if io.count(anchor)!=1:
        raise ValueError("Missing or repeated frame load for UI sequence")
    return galaxy("SequenceFade50")+"\n"+io.replace(anchor, "\n".join([*branches,anchor]))
