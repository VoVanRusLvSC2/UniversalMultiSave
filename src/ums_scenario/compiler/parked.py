"""Lower replayable engine barriers and resolve constant local dimensions."""

import json
import re

from ..analysis.globals import extent
from ..frontend.recovery_ast import _worker_parser, _parser_input, index
from ..parser.lexer import tokens
from ..source import clean

IDLE = {"UnitWaitUntilIdle": ("unit", "bool"),
        "UnitGroupWaitUntilIdle": ("unitgroup", "int", "bool")}


def idle_calls(actions, body):
    if "WaitUntilIdle" not in actions and "SoundWait" not in actions:
        return actions, []
    vm, _ = _worker_parser()
    parsed = vm.get("umsIdleStatements")(_parser_input("bool Test(){\n"+actions+"\n}"))
    if not parsed:
        raise ValueError("unresolved idle barrier")
    lines = actions.splitlines()
    declared = {}
    # All barriers in the worker share slots. Clear handles immediately on
    # completion so a later timed wait cannot hold a dead unit or group.
    for lineno, name, args in json.loads(parsed):
        i = lineno - 1
        if name == "SoundWait":
            # The native last-sound register changes on every subsequent play,
            # including unrelated triggers. Bind once before parking.
            if (i < 0 or i >= len(lines) or len(args)!=3 or
                    not lines[i].strip().startswith("SoundWait(") or
                    args[0]!="SoundLastPlayed()" or not re.fullmatch(r"0(?:\.0+)?",args[1]) or
                    args[2]!="c_soundOffsetEnd" or re.search(r"\buwCue47\b",clean(body))):
                raise ValueError("unbound SoundWait")
            declared["uwCue47"]="waitsound"
            lines[i]="uwCue47=SoundLastPlayed();\nSoundWait(uwCue47,0.0,c_soundOffsetEnd);\nuwCue47=null;"
            continue
        kinds = IDLE[name]
        if len(kinds) != len(args) or i < 0 or i >= len(lines) or not lines[i].strip().startswith(name+"("):
            raise ValueError("invalid idle barrier span")
        names = ["uwIdle"+kind for kind in kinds]
        for kind, var in zip(kinds, names):
            if re.search(r"\b"+var+r"\b",clean(body)):
                raise ValueError("idle barrier local name conflict")
            declared[var] = kind
        lines[i] = "\n".join([*(v+"="+e+";" for v,e in zip(names,args)),
                              name+"("+",".join(names)+");", names[0]+"=null;"])
    return "\n".join(lines), [(kind,var) for var,kind in declared.items()]


def constant_extents(declarations, source):
    if not re.search(r"\[[^\]\n]*[A-Za-z_+]",declarations):
        return declarations
    constants = {}
    if source and "const" in source:
        tree = index(source)
        if not tree["errors"]:
            constants.update((n,int(v)) for n,v in tree["intConstants"] if v.isdecimal())
    # Only fold numeric bounds in declarations. Do not rewrite subscripts
    # in initializers or user statements.
    def fold(m):
        size = extent([t.text for t in tokens(m[1])],constants)
        return f"[{size}]" if size and size<=512 else m[0]
    lines = declarations.splitlines()
    for i,line in enumerate(lines):
        match = re.fullmatch(r"\s*const\s+int\s+(\w+)\s*=\s*([^;]+);",line)
        if match:
            constants[match[1]] = extent([t.text for t in tokens(match[2])], constants)
        elif re.fullmatch(r"\s*\w+(?:\[[^\]]+\])+\s+\w+;",line):
            lines[i] = re.sub(r"\[([^\]]+)\]",fold,line)
    return "\n".join(lines)


def private_timers(declarations, initial, actions):
    """Prove non-escaping countdown ownership before allowing handle transfer."""
    if "TimerCreate" not in initial or "timer" not in declarations:
        return set()
    vm, _ = _worker_parser()
    source = "\n".join(("bool TimerWorker(){",declarations,initial,actions,"}"))
    parsed = vm.get("umsPrivateTimers")(_parser_input(source))
    return set(json.loads(parsed)) if parsed else set()


def bank_aliases(actions, declarations, source):
    if not source or "bank" not in declarations or "BankLastCreated" not in source:
        return actions
    for name in re.findall(r"(?m)^\s*bank\s+(\w+)\s*;",clean(declarations)):
        vm,_=_worker_parser()
        parsed=vm.get("umsBorrowedBank")(_parser_input("bool Test(){\n"+actions+"\n}"),name)
        if parsed:
            base,rebound=json.loads(parsed)
            if vm.get("umsProfileOrigin")(_parser_input(source),base):
                actions=rebound.split("\n",1)[1].rsplit("\n",1)[0]
    return actions
