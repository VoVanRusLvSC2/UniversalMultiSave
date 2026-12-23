"""Audit phase dependencies and scheduler order in emitted Galaxy."""
from ums_scenario.compiler.loop_cursor import any_of
from ums_scenario.frontend.recovery_ast import panel_stamps
from ums_scenario.parser.lexer import tokens


def verify_panels(workers, launches):
    producers = {}
    consumers = {}
    for number, body in workers.items():
        owns, needs = panel_stamps(body)
        if owns:
            producers[number] = owns
        for key in needs:
            consumers.setdefault(key, []).append(number)
    missing = consumers.keys() - {key for keys in producers.values() for key in keys}
    if missing:
        raise ValueError(f"Missing panel owners: {[(k, consumers[k]) for k in sorted(missing)]}")
    if not producers:
        return
    if len(launches) != 1:
        raise ValueError("Expected one panel scheduler")
    launch = "".join(t.text for t in tokens(launches[0]))
    condition = any_of(f"uwOwner[i]=={owner}" for owner in producers).replace(" ", "")
    dispatch = "{TriggerExecute(uwTrigger[i],false,false);}"
    first = f"if(uwPending[i]&&({condition}))" + dispatch
    second = f"if(uwPending[i]&&!({condition}))" + dispatch
    if launch.count(dispatch) != 2 or first not in launch or second not in launch or (
        launch.index(first) >= launch.index(second) or
        "i+=1;}i=1;while(i<=" not in launch[launch.index(first):launch.index(second)]
    ):
        raise ValueError(f"Invalid panel dispatch order for owners {list(producers)}")
