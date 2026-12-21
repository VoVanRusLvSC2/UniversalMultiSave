"""Bind NativeLib timer references and evaluate thresholds once at entry."""
from ..frontend.calls import calls, tokens
from ..semantics.symbols import stable_timers
from .countdown import countdowns


def lower_timer_waits(body, source):
    if "libNtve_gf_WaitForTimer" not in body:
        return body, 0
    body, count = countdowns(body)
    ts = list(tokens(body))
    waits = [c for c in calls(body) if c.name=="libNtve_gf_WaitForTimer"]
    if not waits:
        return body,count
    timers = stable_timers(source)
    hidden = {ts[i+1].text for i,t in enumerate(ts[:-1]) if t.text=="timer"}
    identifiers = {t.text for t in ts}
    for c in reversed(waits):
        if len(c.args)!=3 or c.after>=len(ts) or ts[c.after].text!=";":
            continue
        if c.index and ts[c.index-1].text not in {";", "{", "}"}:
            continue
        timer,limit,mode = c.args
        if timer not in timers-hidden:
            continue
        prefix = []
        def capture(expr,kind):
            var = f"lv_ums{kind}{c.index}"
            while var in identifiers:
                var += "_"
            prefix.append(f"{kind} {var} = {expr};")
            return var
        parts = list(tokens(limit))
        if len(parts)!=1 or parts[0].kind!="number":
            limit = capture(limit,"fixed")
        elapsed = f"TimerGetElapsed({timer}) < {limit}"
        remaining = f"TimerGetRemaining({timer}) > {limit}"
        if mode in {"true","false"}:
            test = elapsed if mode=="true" else remaining
        else:
            flag = capture(mode,"bool")
            test = f"({flag} && {elapsed}) || (!{flag} && {remaining})"
        prefix.extend([f"while ({test}) {{","    Wait(0.05, c_timeGame);","}"])
        body = body[:c.start]+"\n".join(prefix)+body[ts[c.after].end:]
        count += 1
    return body,count
