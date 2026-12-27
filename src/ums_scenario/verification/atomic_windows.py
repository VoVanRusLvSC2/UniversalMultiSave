"""Reject missing lifetime checks or changed sibling order in the shipped script."""
import re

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
    once = {}
    for entry in rows:
        if not entry.startswith("OnceWindow50\t"):
            continue
        _, role, window, handle, clock = entry.split("\t")
        if (role!="Dialog" or window in once or not window.endswith("[i0]") or
                window not in {f[2] for f in families} or not re.fullmatch("OnceClock[0-9a-f]{14}",clock) or
                sum(packed.count(f'{fn}({handle},"{clock}",') for fn in ("UMSA_Once","UMSA_RunOnce"))!=1):
            raise ValueError("Missing or duplicate single-shot timer "+window)
        once[window] = (handle, clock)
    if once:
        clock_probe = "".join(t.text for t in tokens(galaxy("OnceWindow50")))
        if (packed.count(clock_probe)!=1 or packed.count("UMSA_InstallClocks();")!=1
                or words.count("UMSF50_OnceWindow")!=2*len(once)+1):
            raise ValueError("Missing or altered one-shot window clock validation")
    for _,kind,parent,sequence,*route in families:
        event = "TriggerAddEventMapInit"
        if parent in once:
            handle, clock = once[parent]
            if len(route)<3 or route[1]!=handle:
                raise ValueError("Changed delayed window owner "+parent)
            event = "TriggerAddEventTimeElapsed"
        members = sequence.split(",")
        names = [e[2] for e in edges if e[3]==parent]
        if (kind!="Dialog" or len(members)!=len(set(members)) or sorted(names)!=sorted(members)
                or not route or route[-1]!="InitMap" or not any(any(r.startswith(
                    f"Supported\ttrigger\t{handle}\tSingle startup binding {callback}, {event}.")
                    for r in rows) for callback,handle in zip(route,route[1:]))):
            raise ValueError("Incomplete startup family "+parent)
        indexed = parent.endswith("[i0]")
        axis = "i0" if indexed else ""
        lines = []
        retirement(lines,[],{parent:members},members,set(),indexed=indexed)
        expected = "".join(t.text for t in tokens(lines[0]))
        if packed.count(expected)!=1:
            raise ValueError("Changed family retirement "+parent)
        key = binding_key(parent,"Dialog")
        guard = f'if(!UMSF49_FixedCell("{key}",0,UMS_LoadBool("{key}Live"),true)){{returnfalse;}}'
        suffix = '+"_"+IntToString(i0)' if indexed else ''
        if indexed:
            widths = [r.split("\t")[3] for r in rows if r.startswith(f"WindowSlots50\tDialog\t{parent}\t")]
            if (len(widths)!=1 or not widths[0].isdecimal() or int(widths[0])<1
                    or any(e[4]!=parent or not e[2].endswith("[i0]") for e in edges if e[3]==parent)):
                raise ValueError("Invalid family grid "+parent)
            guard = (f'i0=0;while(i0<{widths[0]}){{'
                     f'if(!UMSF49_FixedCell("{key}"{suffix},0,UMS_LoadBool("{key}"{suffix}+"Live"),true)){{returnfalse;}}')
        if parent in once:
            guard = f'if(!UMSF50_OnceWindow("{clock}")){{returnfalse;}}' + guard
        readback = (f'if(!UMSF49_VerifyWindow(k,{parent})){{return;}}'
                    f'if(!UMSF49_FixedCell(k,{parent},UMS_LoadBool(k+"Live"),false)){{return;}}')
        rebuild = (f'if({parent}<=0&&UMS_LoadBool(k+"Live")){{{parent}=UMSF49_ResolveWindow(k,{parent});}}'
                   f'elseif(!UMS_LoadBool(k+"Live")&&{parent}>0){{UMSX_Retire{key}({axis});}}')
        if pre.count(guard)!=1 or restore.count(readback)!=1 or prepare.count(rebuild)!=1:
            raise ValueError("Missing family transfer "+parent)
        snapshot = f'UMS_SaveBool(k+"Live",{parent}>0);'
        if parent in once:
            snapshot += f'if(i0==0&&!UMSF50_OnceWindow("{clock}")){{return;}}'
        pos = prepare.index(rebuild)
        for child in members:
            slot = binding_key(child,"Control")
            check = f'if(!UMSF50_FamilySlot("{key}"{suffix},"{slot}"{suffix})){{returnfalse;}}'
            if indexed:
                guard += check
                snapshot += (f'if(({parent}>0)!=({child}>0)||({child}>0&&DialogControlGetDialog({child})!={parent}))'
                           '{DataTableSetString(true,"UMS.Block","Broken dialog family "+k);return;}')

            assign = f'{child}=UMSF48_PrepareRaw(k,{child},{parent},'
            if pre.count(check)!=1 or prepare.count(assign)!=1 or prepare.index(assign)<=pos:
                raise ValueError("Missing or reordered child "+child)
            pos = prepare.index(assign)
        if indexed and pre.count(guard+'i0+=1;}')!=1:
            raise ValueError("Incomplete family preflight "+parent)
        if indexed and bodies.get("UMS_AutoSave","").count(snapshot)!=1:
            raise ValueError("Missing family capture "+parent)
