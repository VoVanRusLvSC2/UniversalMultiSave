"""Audit phase dependencies and scheduler order in emitted Galaxy."""
from ums_scenario.compiler.loop_cursor import any_of
from ums_scenario.frontend.recovery_ast import panel_stamps
from ums_scenario.parser.lexer import tokens, pairs
from ums_scenario.presentation import binding_key


def verify_parent_bindings(body, owns):
    """Check that the fresh and resumed branches agree on the dialog identity."""
    local = "uwSequenceOwner48"
    if local not in body:
        return
    words = [token.text for token in tokens(body)]
    sites = [i for i, word in enumerate(words) if word == local]
    if not sites:
        return
    if len(owns)!=1 or len(sites)<4 or words[sites[0]-1]!="int":
        raise ValueError("Missing or ambiguous panel owner")
    owner = owns[0]
    for i in sites[1:3]:
        if words[i+1:i+4] != ["=",owner,";"]:
            raise ValueError("Panel initialization and replay disagree")
    for i in sites[3:]:
        if (words[i-1]!="(" or words[i+1]!="," or not words[i-2].endswith(
                ("libNtve_gf_CreateDialogItemImage","libNtve_gf_CreateDialogItemLabel"))):
            raise ValueError("Panel local escaped the proven constructors")
    getter = ["UMSL47_DialogLastCreated", "(", ")"]
    plain = [owner, "=", *getter, ";"]
    key = '"' + binding_key(owner, "Dialog") + '"'
    stamped = [owner, "=", "UMSL47_Claim", "(", key, ",", "false", ",", *getter, ")", ";"]
    if words[sites[2]-len(stamped):sites[2]] == stamped:
        # The resumed branch must claim the same destination before assigning
        # the worker local. A stamp elsewhere in the script cannot authorize it.
        if not any(words[i:i+len(stamped)] == stamped
                   for i in range(sites[0]+1, sites[1]-len(stamped)+1)):
            raise ValueError("Restored panel has no matching claim")
    elif words[sites[2]-len(plain):sites[2]] != plain:
        raise ValueError("Panel local not captured at creation")


def verify_item_bindings(body, owns):
    """Match delayed item reads to the same constructor on both paths."""
    local = "uwSequenceItem50"
    if local not in body:
        return
    stream = list(tokens(body))
    words = [token.text for token in stream]
    sites = [i for i, word in enumerate(words) if word == local]
    if not sites:
        return
    stamps = [i for i, word in enumerate(words) if word == '"UMS47.Sequence."'
              and words[i-4:i] == ["DataTableSetInt","(", "true", ","]]
    if len(owns)!=1 or words[sites[0]-1]!="int" or len(stamps)!=1:
        raise ValueError("Invalid panel control declaration or producer")
    ends = pairs(stream)
    paths = ([], [])
    for i in sites[1:]:
        events = paths[int(i>stamps[0])]
        if words[i+1:i+6] == ["=", "DialogControlLastCreated", "(", ")", ";"]:
            if words[i-2:i] != [")", ";"]:
                raise ValueError("Detached panel control capture")
            start = ends[i-2]
            name = words[start-1]
            if not name.endswith(("libNtve_gf_CreateDialogItemImage","libNtve_gf_CreateDialogItemLabel")):
                raise ValueError("Unknown panel control origin")
            args = words[start+1:i-2]
            if args[0]=="uwSequenceOwner48":
                args[0]=owns[0]
            events.append(("capture", name, args))
        elif words[i-1]=="(" and words[i+1]=="," and events:
            events.append(("use", words[i-2], words[i+1:ends[i-1]]))
        else:
            raise ValueError("Invalid panel control use")
    if len(paths[0])<2 or paths[0]!=paths[1]:
        raise ValueError("Panel control replay disagrees with continuation")


def verify_panels(workers, launches):
    producers = {}
    consumers = {}
    for number, body in workers.items():
        owns, needs = panel_stamps(body)
        verify_parent_bindings(body, owns)
        verify_item_bindings(body, owns)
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
