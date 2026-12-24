"""Verify complete, ordered preset families in the packed game copy."""
from collections import Counter

from ums_scenario.presentation import binding_key


def verify_presets(stream, ends, rows):
    families = {}
    needed = {"UMS_AutoRefresh", "UMS_AutoPrepareFields", "UMSX_Prepare"}
    owned = set()
    for line in rows:
        if not line.startswith("WindowPreset\t"):
            continue
        _, owner, helper, items, links = line.split("\t")
        members = items.split(",")
        if not helper or owner in families or not items or len(set(members)) != len(members) or owned.intersection(members):
            raise ValueError(f"Duplicate or invalid window preset {owner}")
        owned.update(members)
        edges = [] if links == "-" else [tuple(pair.split(">")) for pair in links.split(",")]
        if any(len(pair)!=2 or pair[0]==pair[1] or set(pair)-set(members) for pair in edges):
            raise ValueError(f"Unknown preset sibling {owner}")
        families[owner] = helper, members, edges
        needed.add("UMSX_UI"+binding_key(owner, "Dialog"))
        needed.update("UMSX_Child"+binding_key(c, "Control") for c in members)
    if not families:
        return None

    bodies = {}
    links = Counter()
    last = ""
    for i, t in enumerate(stream[:-4]):
        if t.text in needed and stream[i+1].text=="(" and stream[ends[i+1]+1].text=="{":
            start = ends[i+1]+1
            if t.text in bodies:
                raise ValueError("Duplicate preset function "+t.text)
            bodies[t.text] = [v.text for v in stream[start+1:ends[start]]]
        if t.text in ("{", "}", "DialogControlCreate") or "gf_CreateDialogItem" in t.text:
            last = ""
        if t.text=="=" and stream[i+1].text=="DialogControlLastCreated" and stream[i+2].text=="(":
            left = i-1
            while left>=2 and stream[left-1].text==".":
                left -= 2
            last = "".join(v.text for v in stream[left:i])
        if t.text!="UMSX_DialogControlSetPositionRelative" or stream[i+1].text!="(":
            continue
        parts = []
        j = i+2
        while j<ends[i+1]:
            k = j
            while j<ends[i+1] and stream[j].text!=",":
                j = ends[j]+1 if stream[j].text in ("(", "[") else j+1
            parts.append("".join(v.text for v in stream[k:j]))
            j += 1
        if len(parts)==7 and parts[1]=="PlayerGroupAll()":
            target = last if parts[3]=="DialogControlLastCreated()" else parts[3]
            links[parts[0],target] += 1
    if missing := needed-set(bodies):
        raise ValueError("Missing preset function "+min(missing))

    def ordered(body, sequence, name):
        selected = set(sequence)
        if [v for v in body if v in selected]!=sequence:
            raise ValueError("Wrong preset order "+name)

    ordered(bodies["UMSX_Prepare"], ["UMSX_BeginLayout", "UMS_AutoPrepareFields",
                                      "UMS_AutoRefresh", "UMSX_EndLayout"], "layout")
    refresh = "".join(bodies["UMS_AutoRefresh"])
    total = 0
    for owner, (helper, members, edges) in families.items():
        parent = "UMSX_UI"+binding_key(owner, "Dialog")
        names = ["UMSX_Child"+binding_key(c, "Control") for c in members]
        ordered(bodies["UMS_AutoPrepareFields"], [parent, *names], owner)
        for key, name in zip([owner,*members], [parent,*names]):
            kind = "Dialog" if key==owner else "Control"
            record = binding_key(key, kind)
            body = "".join(bodies[name])
            last_created = "DialogLastCreated" if key==owner else "DialogControlLastCreated"
            if (helper in bodies[name] or key+"="+last_created+"();" not in body
                    or "Widget constructor failed "+record+" " not in body):
                raise ValueError("Invalid preset binding "+key)
            if key!=owner and not any("gf_CreateDialogItem"+s+"("+owner+"," in body
                                       for s in ("Image","Button","CheckBox","Label")):
                raise ValueError("Wrong preset owner "+key)
            if "UMS_Register"+kind+"(" not in refresh or ","+key+");" not in refresh:
                raise ValueError("Missing preset refresh "+key)
        if Counter(edges)-links:
            raise ValueError("Missing preset relative placement "+owner)
        total += len(edges)
    return {"dialogs":len(families), "children":len(owned), "relativeLinks":total}
