"""Match each child payload to its own window and pre-mutation check."""
from ..parser.lexer import tokens
from ..presentation import binding_key
from ..templates import galaxy


def verify_child_presence(stream, ends, rows):
    expected = {r.split("\t")[2] for r in rows if r.startswith("ChildRebind\tControl\t")}
    links = {}
    for row in rows:
        if not row.startswith("ChildPresence48\t"):
            continue
        _, kind, child, parent = row.split("\t")
        if kind != "Control" or child in links or not parent:
            raise ValueError(f"Invalid child presence inventory for {child}")
        links[child] = parent
    if links.keys() != expected:
        raise ValueError("Child presence inventory does not match constructor bindings")

    if not expected:
        return
    helper = tuple(t.text for t in tokens(galaxy("ChildPresence48")))
    matches = 0
    functions = {}
    for i, t in enumerate(stream[:-1]):
        if t.text=="UMSF48_CheckChildRecord" and i and stream[i-1].text=="bool":
            if tuple(x.text for x in stream[i-1:i-1+len(helper)]) == helper:
                matches += 1
        if t.text not in ("UMS_AutoSave", "UMS_AutoCheckFields", "UMSX_Prepare") or stream[i+1].text != "(":
            continue
        start = ends[i+1]+1
        if stream[start].text == "{":
            if t.text in functions:
                raise ValueError(f"Duplicate child presence phase {t.text}")
            functions[t.text] = [part.text for part in stream[start+1:ends[start]]]
    if matches != 1:
        raise ValueError("Missing or modified child presence validator")
    save = functions.get("UMS_AutoSave", [])
    if not save or save[0] != "string":
        raise ValueError("Missing child capture body")
    k = save[1]
    capture = "".join(save)
    check = "".join(functions.get("UMS_AutoCheckFields", []))
    prepare = functions.get("UMSX_Prepare", [])
    if not prepare or prepare[0] != "string":
        raise ValueError("Missing child layout readback")
    post = "".join(prepare).partition("UMSX_EndLayout();")[2]
    local = prepare[1]
    for child, parent in links.items():
        key = binding_key(child, "Control")
        owner = binding_key(parent, "Dialog")
        guard = (f'{k}="{key}";if({child}>0&&({parent}<=0||DialogControlGetDialog({child})!={parent}))'
                 f'{{DataTableSetString(true,"UMS.Block","Control parent mismatch "+{k});return;}}'
                 f'if({child}>0){{UMS_SaveInt({k}+"Child",2);}}else{{UMS_SaveInt({k}+"Child",1);}}')
        presence = f'{k}="{owner}";UMS_SaveBool({k}+"Live",{parent}>0);'
        gate = f'if(!UMSF48_CheckChildRecord("{key}","{owner}")){{returnfalse;}}'
        final = (f'{local}="{key}";if(!UMSF48_CheckChildBinding({local},{child},{parent}))'
                 f'{{returnfalse;}}UMSX_CheckStock47({local},{child});')
        if post.count(final)!=1:
            raise ValueError(f"Missing final child binding check for {child}")
        if capture.count(guard)!=1 or capture.count(presence)!=1 or check.count(gate)!=1:
            raise ValueError(f"Incomplete child presence binding for {child} under {parent}")
