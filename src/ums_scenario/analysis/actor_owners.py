"""Compile visual identities from proven constructor destinations in local scripts."""
from bisect import bisect_left
import json
import re

from ..frontend.recovery_ast import _parser_input, _worker_parser
from ..templates import galaxy
from ..source import shape


def observe_actors(files,runtime,state):
    candidates={shape(name) for name,kind,_ in state.rows if kind=="actor"}
    if any("DataTableSetActor" in s for s in [runtime,*files.values()]):
        candidates.add("@table")
    if not candidates:
        return runtime
    # Keep hooks inside the owning include and its lifted workers. A second
    # provider might destroy an alias without passing through the same hook.
    matching=[path for path,s in files.items() if "libNtve_gf_ActorLastCreated" in s or "ActorSend(" in s or "ActorFromDoodad" in s]
    if len(matching)!=1:
        return runtime
    path=matching[0]
    source=files[path]
    if "UMSV47_" in source+runtime:
        return runtime
    imports=list(re.finditer(r'(?m)^include\s+"TriggerLibs/[^"]+"[ \t]*$',source))
    if not imports:
        return runtime
    start=imports[0].end()
    vm,_=_worker_parser()
    targets=set()
    conditional=set()
    patches=[]
    analyses=[]
    for script in [source,runtime]:
        parsed=vm.get("umsActorOwners")(_parser_input(script))
        if not parsed:
            return runtime
        owners,hooks,invalid=json.loads(parsed)
        candidates.difference_update(invalid)
        analyses.append((script,owners,hooks))
    for script,owners,hooks in analyses:
        edits={}
        extra=[]
        for i,c in enumerate(_parser_input(script)):
            if ord(c)>65535:
                extra.append(i+len(extra)+1)
        replacements={}
        for key,pos,fn,covered,*host in owners:
            if key in candidates:
                if not covered:
                    conditional.add(key)
                targets.add(key)
                edits[pos]=fn
                if host:
                    offset, original, placed = host[0]
                    edits[offset]=original
                    replacements[offset]=placed
        edits.update(hooks)
        for pos,fn in sorted(edits.items(),reverse=True):
            offset=pos-bisect_left(extra,pos)
            if not script.startswith(fn,offset):
                raise ValueError("Invalid visual constructor source range")
            script=script[:offset]+replacements.get(pos,"UMSV47_"+fn)+script[offset+len(fn):]
        patches.append(script)
    if not targets:
        return runtime
    shared="@table" in targets
    targets.discard("@table")
    state.actor_owners.update(targets - conditional)
    state.conditional_actors.update(conditional)
    hooks=galaxy("ActorOwners")
    if shared:
        hooks+="\n"+galaxy("ActorTable")
    files[path]=patches[0][:start]+"\n"+hooks+"\n"+patches[0][start:]
    return patches[1]


def observe_map_actors(files, code, runtime, original, state):
    """Cover GUI variables in generated map workers with proven constructor sites."""
    if (("libNtve_gf_ActorLastCreated" not in original and "ActorFromDoodad" not in original) or "UMSV47_" in runtime+code
            or state.actor_owners or state.conditional_actors
            or any("void UMSV47_DataTableSetActor(" in text for text in files.values())):
        return code, runtime
    from ..source import fields
    from .globals import ScriptState
    rows=[row for row in fields(original,state.external_sizes) if row[1]=="actor" and
          all(row[0].split("[")[0].split(".")[0] not in src for src in files.values())]
    if not rows and "DataTableSetActor" not in code+runtime:
        return code, runtime
    start=max(0,code.find("void libA55E0401_InitLib ("))
    marks=[code.find(mark,start) for mark in ("// Global Structures","// Global Variables")]
    split=min((v for v in marks if v>=0),default=-1)
    if split<0:
        return code,runtime
    prefix='include "TriggerLibs/NativeLib"'
    tail={"map":prefix+"\n"+code[split:]}
    view=ScriptState(rows=rows)
    updated=observe_actors(tail,runtime,view)
    if not (view.actor_owners or view.conditional_actors or "void UMSV47_DataTableSetActor(" in tail["map"]):
        return code,runtime
    state.actor_owners.update(view.actor_owners)
    state.conditional_actors.update(view.conditional_actors)
    return code[:split]+tail["map"][len(prefix):],updated
