"""Verify event dispatch and reference decoding on the packed script."""
from ..presentation import binding_key


def verify(words, ends, rows):
    entries = [r.split("\t") for r in rows if r.startswith("DelayedClick49\t")]
    if not entries and not any(s.startswith("UMSF49_ChoiceA") for s in words):
        return
    functions = {}
    for i, word in enumerate(words[:-2]):
        if word in ("void", "bool", "int") and words[i+2] == "(":
            start = ends[i+2]+1
            if words[start:start+1] == ["{"]:
                functions[words[i+1]] = "".join(words[start:ends[start]+1])
    pending = {name for name in functions if name.startswith("UMSF49_ChoiceA")}
    for _, role, field, handle, writer, reader, local, targets in entries:
        key = binding_key(field,role)
        choice = "UMSF49_Choice"+key
        match = "UMSF49_Matches"+key
        if role!="Control" or choice not in pending or match not in functions:
            raise ValueError(f"Unproven delayed click {field}")
        pending.remove(choice)
        calls = {
            "UMS_AutoSave": f'UMS_SaveInt("{key}",1+{match}({field}));',
            "UMS_AutoCheckFields": f"if(!{choice}(true))",
            "UMSX_Prepare": f"if(!{choice}(false))",
            choice: f"{field}=value;",
        }
        for fn, expr in calls.items():
            body = functions.get(fn,"")
            if body.count(expr)!=1 or (fn=="UMSX_Prepare" and not 0 <= body.find("UMSX_EndLayout();") < body.find(expr)):
                raise ValueError(f"Invalid event choice in {fn} for {field}")
        # Expanded may lift the reader into a wait worker. Require the
        # assignment and every branch in the same emitted function.
        registration = (f"TriggerAddEventDialogControl({handle},c_playerAny,"
                        "c_invalidDialogControlId,c_triggerControlEventTypeClick)")
        if (sum(body.count(registration) for body in functions.values()) != 1
                or sum(body.count(f'{handle}=TriggerCreate("{writer}")') for body in functions.values()) != 1
                or sum(body.count(f"{field}=EventDialogControl();") for body in functions.values()) != 1):
            raise ValueError(f"Unverified click subscription for {field}")
        load = f"{local}={field};"
        consumers = [body for name,body in functions.items() if load in body and
                     (name==reader or name.startswith(("UMSW_Run","UMSX_Action")))]
        if len(consumers)!=1 or consumers[0].count(load)!=1:
            raise ValueError(f"Missing event consumer for {field}")
        for i,target in enumerate(targets.split(",")):
            if consumers[0].split(load)[1].count(f"{local}=={target})")!=1:
                raise ValueError(f"Missing event branch {target}")
            if (functions[match].count(f"if(value=={target}){{bits+={1<<i};}}")!=1 or
                    functions[choice].count(f"if((bits&{1<<i})!=0){{value={target};}}")!=1):
                raise ValueError(f"Changed event target {target}")
    if pending:
        raise ValueError("Missing delayed event evidence")
