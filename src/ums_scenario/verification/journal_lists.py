"""Verify the list/window transfer and every row writer in the staged script."""
from ..parser.lexer import tokens
from ..presentation import binding_key, index_table_names
from ..templates import galaxy


def verify(rows, words, ends, packed, phases, packed_script, index):
    records = [r.split("\t") for r in rows if r.startswith("JournalList50\t")]
    claims = [(r.split("\t")[1], r.split("\t")[2]) for r in rows
              if r.startswith("Supported\t") and ("\tJournal window." in r or "\tJournal list." in r)]
    expected = [(kind,r[i]) for r in records for kind,i in (("Dialog",1),("Control",2))]
    if sorted(claims) != sorted(expected) or len(set(expected)) != len(expected):
        raise ValueError("Invalid journal list claims")
    if not records:
        if "UMSF50_JournalList" in words:
            raise ValueError("Unreported list transfer")
        return set()
    for template in ("JournalList50","RegisteredList50","GraphControl49","StockPosition"):
        source = galaxy(template)
        variants = {"".join(t.text for t in tokens(s)) for s in (source,index_table_names(source))}
        if sum(packed.count(v) for v in variants)!=1:
            raise ValueError("Changed journal list helper "+template)
    if words.count("UMSF50_JournalList") != 1+3*len(records):
        raise ValueError("Unexpected list transfers")
    for _,parent,child,builder,callback,kind,writers in records:
        owner = binding_key(parent,"Dialog")
        key = binding_key(child,"Control")
        if (kind not in ("c_triggerControlTypeListBox","c_triggerControlTypePulldown") or
                f"BuilderSurface50\tDialog\t{parent}\t{owner}" not in rows or
                not any(row in rows for row in (f"LiveOwnerCheck\tControl\t{child}\t{parent}",
                                                f"ChildPresence48\tControl\t{child}\t{parent}")) or
                not any(r.startswith(f"WindowInputs50\tDialog\t{parent}\t{builder}\t") for r in rows) or
                not any(f"Single startup binding {callback}, TriggerAddEventMapInit." in r for r in rows)):
            raise ValueError("Unproven journal list family "+child)
        hook = f'UMSF50_JournalList("{owner}","{key}",{parent},{child},{kind},'
        for phase, name in enumerate(("UMS_AutoSave","UMS_AutoCheckFields","UMSX_Prepare")):
            failure = "return;" if phase==0 else "returnfalse;"
            if phases.get(name,"").count(f'if(!{hook}{phase})){{{failure}}}')!=1:
                raise ValueError("Missing list transfer "+name)
        release = f'UMSL47_ForgetControl({child});{child}=c_invalidDialogControlId;'
        if (phases["UMS_AutoPrepareFields"].count(f'UMSX_Retire{owner}();')!=1 or
                release not in packed or f'UMSX_DialogDestroy({parent});{parent}=c_invalidDialogId;' not in packed):
            raise ValueError("Missing list retirement "+parent)
        factories = index.starts(owner)
        if len(factories)!=1:
            raise ValueError("Missing list factory "+parent)
        body = "".join(words[factories[0]:ends[factories[0]]])
        prefix = "UMSX_" if packed_script else ""
        if (body.count(f"{prefix}DialogControlCreate({parent},{kind})")!=1 or
                body.count(f"{child}=DialogControlLastCreated();")!=1):
            raise ValueError("Wrong builder list "+child)
        if packed_script:
            # Original handlers and regenerated continuations use different
            # entry points for the same journal. Match entire callee tokens.
            calls = index.list_calls[child]
            # Even a corrupted report omitting an operation must not let an
            # untracked mutation slip through beside a valid observed call.
            native = calls.intersection({"DialogControlAddItem", "DialogControlRemoveItem",
                                         "DialogControlRemoveAllItems"})
            if native:
                raise ValueError("Unobserved list writer "+min(native))
            for writer in writers.split(","):
                op = writer.removeprefix("DialogControl")
                routes = {writer}
                if op in ("AddItem", "RemoveItem", "RemoveAllItems"):
                    routes = {"UMSX_"+op, "UMSX_"+writer}
                if calls.isdisjoint(routes):
                    raise ValueError("Missing list writer "+writer)
    return {r[1] for r in records}
