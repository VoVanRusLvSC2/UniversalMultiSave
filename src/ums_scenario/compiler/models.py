"""Query Recovery for visual constructor, attachment and ownership proofs."""
import json
import re

from ..frontend.recovery_ast import _parser_input, _worker_parser
from ..native import core
from ..frontend.recovery_ast import _analysis


def borrowed_actors(actions, declarations):
    return core.borrowed_actors(_analysis(), actions, declarations)


def cleanup_factories(files, state):
    """Mark only single-use async argument cells and their proven factories."""
    from ..frontend.recovery_ast import SourcePositions
    from ..templates import galaxy
    providers = [(key,code) for key,code in files.items() if "libNtve_gf_CreateModelAtPoint" in code
                 and '"Destroy Immediate"' in code and "TriggerCreate" in code]
    if len(providers)!=1:
        return
    path, source = providers[0]
    if "UMSW47_CleanupOwner" in source:
        return
    include = re.search(r'(?m)^include\s+"TriggerLibs/[^"]+"[ \t]*$',source)
    if not include:
        return
    vm, _ = _worker_parser()
    script = _parser_input(source)
    plans = json.loads(vm.get("umsDelayedCleanup")(script) or "[]")
    if not plans:
        return
    positions = SourcePositions(script)
    edits={}
    for name, origins, read in plans:
        if any(name in content for p,content in files.items() if p!=path):
            continue
        for pos in origins:
            edits[pos]=("libNtve_gf_CreateModelAtPoint","UMSW47_ModelAtPoint")
        edits[read]=(name,"UMSW47_CleanupOwner("+name+")")
        state.rows[:]=[row for row in state.rows if row[0]!=name]
        state.warnings.append(f"TransientArgument\tactor\t{name}\tPrivate cleanup parameter transferred to its invocation")
    if edits:
        for i,(before,after) in sorted(edits.items(),reverse=True):
            offset=positions(i)
            if not source.startswith(before,offset):
                raise ValueError("Invalid cleanup constructor range")
            source=source[:offset]+after+source[offset+len(before):]
        files[path]=source[:include.end()]+"\n"+galaxy("WaitVisualFactory")+"\n"+source[include.end():]
