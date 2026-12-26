"""Reject missing lifetime checks or changed sibling order in the shipped script."""
from ..compiler.dialogs import retirement
from ..parser.lexer import tokens
from ..presentation import binding_key
from ..templates import galaxy


def verify_atomic(words, bodies, rows, families):
    pre = bodies["UMS_AutoCheckFields"]
    prepare = bodies["UMS_AutoPrepareFields"]
    restore = bodies["UMS_AutoRestore"]
    packed = "".join(words)
    template = "".join(t.text for t in tokens(galaxy("AtomicWindow50")))
    if packed.count(template)!=1:
        raise ValueError("Changed family consistency check")
    edges = [row.split("\t") for row in rows if row.startswith("WindowEdge49\tControl\t")]
    for _,kind,parent,sequence,*route in families:
        members = sequence.split(",")
        names = [e[2] for e in edges if e[3]==parent]
        if (kind!="Dialog" or len(members)!=len(set(members)) or sorted(names)!=sorted(members)
                or not route or route[-1]!="InitMap" or not any(any(r.startswith(
                    f"Supported\ttrigger\t{handle}\tSingle startup binding {callback}, TriggerAddEventMapInit.")
                    for r in rows) for callback,handle in zip(route,route[1:]))):
            raise ValueError("Incomplete startup family "+parent)
        lines = []
        retirement(lines,[],{parent:members},members,set())
        expected = "".join(t.text for t in tokens(lines[0]))
        if packed.count(expected)!=1:
            raise ValueError("Changed family retirement "+parent)
        key = binding_key(parent,"Dialog")
        guard = f'if(!UMSF49_FixedCell("{key}",0,UMS_LoadBool("{key}Live"),true)){{returnfalse;}}'
        readback = (f'if(!UMSF49_VerifyWindow(k,{parent})){{return;}}'
                    f'if(!UMSF49_FixedCell(k,{parent},UMS_LoadBool(k+"Live"),false)){{return;}}')
        rebuild = (f'if({parent}<=0&&UMS_LoadBool(k+"Live")){{{parent}=UMSF49_ResolveWindow(k,{parent});}}'
                   f'elseif(!UMS_LoadBool(k+"Live")&&{parent}>0){{UMSX_Retire{key}();}}')
        if pre.count(guard)!=1 or restore.count(readback)!=1 or prepare.count(rebuild)!=1:
            raise ValueError("Missing family transfer "+parent)
        pos = prepare.index(rebuild)
        for child in members:
            slot = binding_key(child,"Control")
            check = f'if(!UMSF50_FamilySlot("{key}","{slot}")){{returnfalse;}}'
            assign = f'{child}=UMSF48_PrepareRaw(k,{child},{parent},'
            if pre.count(check)!=1 or prepare.count(assign)!=1 or prepare.index(assign)<=pos:
                raise ValueError("Missing or reordered child "+child)
            pos = prepare.index(assign)
