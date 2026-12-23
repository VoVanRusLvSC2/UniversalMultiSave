"""Transfer verified asynchronous visual factories across wait boundaries."""
from contextlib import contextmanager
from contextvars import ContextVar
import json

from ..frontend.recovery_ast import _worker_parser, _parser_input
from ..frontend.calls import calls

_FACTORIES = ContextVar("visual_factories",default={})


@contextmanager
def timed_factories(source, delays):
    facts={}
    if delays and "libNtve_gf_CreateModelWithPointFacing" in source:
        vm,_=_worker_parser()
        result=vm.get("umsTimedModels")(_parser_input(source),json.dumps(sorted(delays)))
        for fn,types,pos in json.loads(result or "[]"):
            facts[fn]=types,pos
    token=_FACTORIES.set(facts)
    try:
        yield
    finally:
        _FACTORIES.reset(token)


def lifetime_models(actions, plans):
    """Only reapply a proven visual helper. Recompute time left, never game inputs."""
    factories=_FACTORIES.get()
    if not any(fn in actions for fn in factories):
        return actions
    from ..analysis.liveness import live_after_wait
    from ..parser.lexer import tokens
    live=live_after_wait(actions)
    lines=actions.splitlines()
    for c in calls(actions):
        if c.name not in factories:
            continue
        kinds, lifetime=factories[c.name]
        lhs, sep, rhs=lines[c.line-1].partition("=")
        var=lhs.strip()
        if not sep or not var.isidentifier() or var not in live:
            continue
        if var in plans or len(kinds)!=len(c.args) or rhs.strip()!=actions[c.start:c.end]+";":
            raise ValueError("ambiguous time-limited visual origin")
        if not all(arg.isidentifier() for arg in c.args):
            raise ValueError("time-limited effect requires stable inputs")
        prefix=f"uwClocked47_{c.line}_"
        slots=[(kind,prefix+str(i)) for i,kind in enumerate(kinds)]
        deadline=prefix+"until"
        # Capture the realized scale changes so a resumed effect has the
        # last requested state even if the driving variable has since changed.
        last=prefix+"last"
        capture=[f"{name}={arg};" for (_,name),arg in zip(slots,c.args)]
        capture.extend([f'{last}="";',f"{deadline}=GameGetMissionTime()+{c.args[lifetime]};"])
        lines[c.line-1]="\n".join(capture+[lines[c.line-1]])
        for msg in calls(actions):
            if msg.name!="ActorSend" or len(msg.args)!=2 or msg.args[0]!=var:
                continue
            if msg.line<=c.line or not next((t.text.startswith('"SetScale ') for t in tokens(msg.args[1])
                                              if t.text!="("),False):
                raise ValueError("unclassified effect state")
            if lines[msg.line-1].strip()!=actions[msg.start:msg.end]+";":
                raise ValueError("nested visual message")
            lines[msg.line-1]=f"{last}={msg.args[1]};\nActorSend({var},{last});"
        args=[name for _,name in slots]
        args[lifetime]=f"({deadline}-GameGetMissionTime())"
        recipe=f"{c.name}("+",".join(args)+");"
        recipe+=f' if ({last}!="") {{ ActorSend(libNtve_gf_ActorLastCreated(),{last}); }}'
        slots.extend([("until",deadline),("string",last)])
        plans[var]=[(c.line,slots,recipe)]
    return "\n".join(lines)
