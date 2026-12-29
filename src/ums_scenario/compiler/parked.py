"""Lower replayable engine barriers and resolve constant local dimensions."""

import json

from ..native import core
from ..frontend.recovery_ast import _worker_parser, _parser_input, index


def idle_calls(actions, body):
    if "WaitUntilIdle" not in actions and "SoundWait" not in actions:
        return actions, []
    vm, _ = _worker_parser()
    parsed = vm.get("umsIdleStatements")(_parser_input("bool Test(){\n"+actions+"\n}"))
    if not parsed:
        raise ValueError("unresolved idle barrier")
    return core.idle_statements(actions, body, parsed)


def constant_extents(declarations, source):
    if "[" not in declarations:
        return declarations
    constants = {}
    if source and "const" in source:
        tree = index(source)
        if not tree["errors"]:
            constants = {n: int(v) for n, v in tree["intConstants"] if v.isdecimal() and len(v) <= 18}
    return core.worker_extents(declarations, constants)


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
    for name in core.bank_locals(declarations):
        vm,_=_worker_parser()
        parsed=vm.get("umsBorrowedBank")(_parser_input("bool Test(){\n"+actions+"\n}"),name)
        if parsed:
            base,rebound=json.loads(parsed)
            if vm.get("umsProfileOrigin")(_parser_input(source),base):
                actions=rebound.split("\n",1)[1].rsplit("\n",1)[0]
    return actions
