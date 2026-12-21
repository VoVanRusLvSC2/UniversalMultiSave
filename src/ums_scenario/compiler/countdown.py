"""Lower a non-escaping countdown. Reject aliases and intervening effects."""
from ..frontend.calls import calls, tokens, pairs
import re


def compact(s):
    return "".join(t.text for t in tokens(s))


def countdowns(body):
    ts = list(tokens(body))
    links = pairs(ts)
    sites = {c.index:c for c in calls(body)}
    words = [t.text for t in ts]
    occurrences = {}
    for n, token in enumerate(ts):
        if token.kind == "name":
            occurrences.setdefault(token.text, []).append(n)
    edits = []
    count = 0
    for i, start in sites.items():
        if start.name != "TimerStart" or len(start.args)!=4:
            continue
        timer = compact(start.args[0])
        local = False
        uses = occurrences.get(timer, ())
        if len(uses) == 3 and uses[-1] == i + 2:
            declaration, assignment, _ = uses
            local = (declaration > 0 and words[declaration-1:declaration+2] == ["timer",timer,";"]
                     and words[assignment+1:assignment+6] == ["=","TimerCreate","(",")",";"]
                     and "TimerLastCreated" not in words[assignment+6:i]
                     and all(links[k] < i for k in range(assignment+6,i) if words[k] == "{")
                     and all(links[k] > assignment for k in range(assignment+6,i) if words[k] == "}")
                     and words[assignment-1] in (";", "{", "}"))
        if (timer!="TimerCreate()" and not local) or compact(start.args[2])!="false":
            continue
        if i and ts[i-1].text not in (";", "{", "}"):
            continue
        alias = None
        seq = [start]
        while seq[-1].after < len(ts) and ts[seq[-1].after].text == ";":
            nxt = sites.get(seq[-1].after+1)
            if len(seq)==2 and not nxt:
                j=seq[-1].after+1
                while j<len(ts) and ts[j].text not in (";", "{", "}", "="):
                    j+=1
                rhs=sites.get(j+1)
                if rhs and rhs.name=="TimerWindowLastCreated" and ts[rhs.after].text==";":
                    left=seq[-1].after+1
                    if ts[left].kind!="name" or ts[left+1].text!="[":
                        break
                    end=links[left+1]
                    tail=body[ts[end].end:ts[j].start].strip()
                    if not re.fullmatch(r"(?:\.\w+)*",tail):
                        break
                    index=body[ts[left+1].end:ts[end].start]
                    alias=(rhs,ts[left],index,tail)
                    nxt=sites.get(rhs.after+1)
            if not nxt or nxt.name not in ("TimerWindowCreate", "TimerWindowShow",
                    "TimerWindowSetAnchor", "libNtve_gf_WaitForTimer", "TimerWindowDestroy"):
                break
            seq.append(nxt)
            if nxt.name == "TimerWindowDestroy":
                break
        if len(seq)<4 or seq[1].name!="TimerWindowCreate" or seq[-1].name!="TimerWindowDestroy":
            continue
        wait = seq[-2]
        if wait.name!="libNtve_gf_WaitForTimer" or len(wait.args)!=3 or len(seq[1].args)!=4:
            continue
        if any(compact(c.args[0])!="TimerLastStarted()" for c in (seq[1],wait)):
            continue
        if any(c.name not in ("TimerWindowShow","TimerWindowSetAnchor") for c in seq[2:-2]):
            continue
        if any(not c.args or compact(c.args[0])!="TimerWindowLastCreated()" for c in [*seq[2:-2],seq[-1]]):
            continue
        v = f"lv_umsCountdown{count}"
        if v in body:
            continue
        if local:
            init = sites[assignment+2]
            edits.append((ts[init.index-2].start,ts[init.after].end,""))
        if alias:
            rhs,base,index,tail=alias
            edits.append((base.start,rhs.end,f"UMSD_Bind({v}, {index});\n{base.text}[udIndex[{v}]]{tail} = udWindow[{v}]"))
            for c in sites.values():
                if c.name=="TimerWindowDestroy" and c.start<start.start and c.args and compact(c.args[0])==compact(f"{base.text}[{index}]{tail}"):
                    edits.append((c.start,c.end,f"UMSD_Destroy({c.args[0]})"))
        count += 1
        def edit(c, text):
            edits.append((c.start,c.end,text))
        edit(start, f"int {v} = UMSD_Start({start.args[1]}, {start.args[3]})")
        for c in seq[1:-2]:
            edit(c, "UMSD_"+c.name[11:]+"("+v+", "+", ".join(c.args[1:])+")")
        following = sites.get(seq[-1].after+1)
        capture = ""
        if following and following.args and compact(following.args[0])=="UnitLastCreated()":
            capture = f"unit {v}Unit = UnitLastCreated();\n"
            unit = sites[following.index+2]
            edit(unit,v+"Unit")
        edit(wait, capture+f"UMSD_Limit({v}, {wait.args[1]}, {wait.args[2]});\n"
             +f"while (UMSD_Pending({v})) {{\n Wait(0.05, c_timeGame);\n }}")
        # Remove the semicolon after the generated loop.
        edits.append((ts[wait.after].start,ts[wait.after].end,""))
        edit(seq[-1],f"UMSD_Close({v})")
    for a,b,text in sorted(edits,reverse=True):
        body = body[:a]+text+body[b:]
    return body,count
