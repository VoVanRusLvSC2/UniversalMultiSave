"""Retain each iteration of a player UI loop that overwrites scalar handles."""
from ..parser.lexer import tokens, pairs
from ..presentation import binding_key
from ..templates import galaxy


def storage(field, kind):
    return "ums49Slots" + binding_key(field, kind)


def head(field, kind, panel):
    return (galaxy("PlayerHistory49").replace("@key", binding_key(field,kind))
            .replace("@panel",binding_key(panel,"Dialog"))
            .replace("@slots",storage(field,kind)).replace("@field",field)
            .replace("@kind","Dialog" if kind=="Dialog" else "DialogControl")
            .replace("@threshold","2" if kind=="Dialog" else "3"))


def publish(field, kind, seat):
    return f"{storage(field,kind)}[{seat}]={field};"


def branch(field, kind):
    getter = "DialogLastCreated" if kind=="Dialog" else "DialogControlLastCreated"
    return (f"if(uwHandoffResume){{{field}=uwHandoffNew;uwHandoffResume=false;}}"
            f"else{{{field}={getter}();}}")


def instrument(code, histories):
    """Attach the private mirror after both arms of each generated handoff.

    Recovery proved the original loop and the frame compiler confirmed the
    two targets. Require an exact match in the final generated worker too.
    """
    if not histories:
        return code
    stream = list(tokens(code))
    ends = pairs(stream)
    names = {row[0] for row in histories.values()}
    workers = {}
    for i, token in enumerate(stream):
        if token.text in names and stream[i-1].text=="bool":
            start = ends[i+1]+1
            if stream[start].text=="{":
                if token.text in workers:
                    raise ValueError(f"Duplicate player loop {token.text}")
                workers[token.text] = stream[start+1:ends[start]]
    edits, declarations = [], []
    for field,(worker,kind,seat) in histories.items():
        window = workers.get(worker, [])
        pattern = [t.text for t in tokens(branch(field,kind))]
        words = [t.text for t in window]
        hits = [i for i,w in enumerate(words) if w=="if" and words[i:i+len(pattern)]==pattern]
        if len(hits)!=1:
            raise ValueError(f"Unmatched UI handoff {worker} {field}")
        end = window[hits[0]+len(pattern)-1].end
        edits.append((end, publish(field,kind,seat)))
        declarations.append(f"int[16] {storage(field,kind)};")
    parts, last = [], 0
    for end, statement in sorted(edits):
        parts.extend((code[last:end], " "+statement))
        last = end
    return "\n".join(declarations)+"\n"+"".join(parts)+code[last:]

def eligible(parent,child,fields,blocked,report,handoffs,readback):
    if handoffs is None or readback is None:
        return False
    for field,kind,reason in ((parent,"Dialog","Existing window"),(child,"Control","Existing control")):
        if (field not in fields or fields[field][0]!=kind or fields[field][1] or field in blocked
                or field in handoffs.histories or field in {"last","headIndex","state","seat","phase","issue"}
                or storage(field,kind) in handoffs.source
                or "UMSF49_Head"+binding_key(field,kind) in handoffs.source
                or f"Partial\t{kind}\t{field}\t{reason}" not in report):
            return False
    return True


def bind(parent,child,panel,image,owner,seat,writes,rows,report,handoffs,checks,readback,lines):
    # The array owns the objects. The author's field remains a reference,
    # never a second registry entry for the same engine ID.
    for field,kind,slot in ((parent,"Dialog",panel),(child,"Control",image)):
        handoffs.histories[field]=(f"UMSW_Run{owner}",kind,seat)
        rows.append((slot,kind,(("i0","16"),)))
        key=binding_key(field,kind)
        lines.append(head(field,kind,panel))
        checks.append(f"    if (!UMSF49_Head{key}(1)) {{ return false; }}")
        readback.append(f"    if (!UMSF49_Head{key}(2)) {{ return false; }}")
        prefix=f"Partial\t{kind}\t{field}\t"
        i=next(i for i,row in enumerate(report) if row.startswith(prefix))
        report[i]=(f"Supported\t{kind}\t{field}\tPlayer loop history. Independent published handle "
                   "and all per-player instances checked. Fade interpolation approximate.")
        report.append(f"PlayerHead49\t{kind}\t{field}\t{slot}\t{panel}\tUMSW_Run{owner}\t{seat}")
    report.append(f"PlayerImageWrites\t{panel}\t{image}\t{','.join(writes)}")
