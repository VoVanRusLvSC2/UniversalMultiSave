"""Remove a phased panel only for a proven empty checkpoint family."""
from collections import defaultdict

from ..frontend.calls import calls
from ..frontend.recovery_ast import panel_stamps
from ..parser.lexer import tokens
from ..presentation import binding_key
from ..templates import galaxy


def _literal_slot(field):
    """The earlier load hook must never re-evaluate a gameplay expression."""
    words = [t.text for t in tokens(field)]
    if not words or not words[0].isidentifier() or not words[0].startswith("gv_"):
        return False
    i = 1
    while i < len(words):
        if words[i]=="." and i+1<len(words) and words[i+1].isidentifier():
            i+=2
        elif (words[i]=="[" and i+2<len(words) and words[i+1].isdecimal()
              and words[i+2]=="]"):
            i+=3
        else:
            return False
    return True


def families(workers):
    from .sequence_fades import fixed_key

    writers = defaultdict(list)
    children = defaultdict(dict)
    rejected = set()
    for source in workers.values():
        owns, needs = panel_stamps(source)
        if not owns and not needs:
            continue
        body = "".join(t.text for t in tokens(source))
        for parent in owns:
            key = '"'+binding_key(parent, "Dialog")+'"'
            signature = f"{parent}=UMSL47_Claim({key},false,UMSL47_DialogLastCreated());"
            if not _literal_slot(parent) or body.count(signature)!=2:
                rejected.add(parent)
            writers[parent].append(key)
        for site in calls(source):
            if site.name!="UMSW_ResumeFade50":
                continue
            address, child, parent, _, _ = site.args
            address = "".join(t.text for t in tokens(address))
            if (parent not in (*owns,*needs) or not _literal_slot(child) or not fixed_key(address)
                    or child in children[parent] or address in children[parent].values()):
                rejected.add(parent)
                continue
            children[parent][child]=address
    for parent, keys in sorted(writers.items()):
        if parent not in rejected and len(keys)==1 and children[parent]:
            yield parent, keys[0], sorted(children[parent].items())


def project(workers):
    saves, drops = [], []
    for parent, key, members in families(workers):
        absent = [f"{parent}==c_invalidDialogId"]
        absent.extend(f"{child}==c_invalidDialogControlId" for child,_ in members)
        # Closing the dialog does not clear Galaxy variables. A nonzero
        # stale handle alone proves nothing about the previous owner.
        expired = [f"UMSW_ExpiredSlot50({key},{parent},{parent},false)"]
        expired.extend(f"({child}==c_invalidDialogControlId || UMSW_ExpiredSlot50({slot},{child},{parent},true))"
                       for child,slot in members)
        empty = "("+" && ".join(absent)+") || ("+" && ".join(expired)+")"
        save = galaxy("SequenceAbsent50").replace("@empty",empty)
        clears = [galaxy("SequenceDetach50").replace("@child",child).replace("@slot",slot)
                  for child,slot in members]
        drop = galaxy("SequenceDrop50").replace("@clears","\n".join(clears))
        saves.append(save.replace("@key",key))
        drops.append(drop.replace("@key",key).replace("@parent",parent))
    return "\n".join(saves), "\n".join(drops)


def bind(workers, io):
    save, drop = project({owner:row[1] for owner,row in workers.items()})
    if not save:
        return io
    start = '    UMS_SaveInt("UWNext",uwNextId);'
    end = '    if (uwRestored!=n) { DataTableSetString(true,"UMS.Block","Missing continuation reference"); return false; }'
    if io.count(start)!=1 or io.count(end)!=1:
        raise ValueError("Missing sequence vacancy hooks")
    return galaxy("SequenceRetired50")+"\n"+io.replace(start,start+"\n"+save).replace(end,end+"\n"+drop)
