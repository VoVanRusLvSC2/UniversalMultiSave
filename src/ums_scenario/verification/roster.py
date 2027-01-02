"""Verify stock geometry delegated to conditional startup button groups."""
from collections import Counter
from ..parser.lexer import tokens
from ..presentation import binding_key, index_table_names
from ..templates import galaxy
from .packed_tokens import compact_script, matching_positions, phase_bodies


def stock_buttons(stream, ends, rows):
    entries = [r.split("\t") for r in rows if r.startswith("Roster60\t")]
    calls = sum(stream[i].text == "UMSF60_Cell" for i in matching_positions(stream, "UMSF60_Cell"))
    if not entries and not calls:
        return set()
    groups = {}
    counts = Counter(rows)
    for _, kind, path, owner, buttons, lo, hi, width, handler in entries:
        fields = {"Dialog": owner, "Control": buttons+"[i0]"}
        if (fields.get(kind) != path or not handler or
                not all(s.isdecimal() for s in (lo, hi, width)) or
                not 0 <= int(lo) <= int(hi) < int(width) or
                sum(r.startswith(f"Supported\t{kind}\t{path}\t") for r in rows) != 1):
            raise ValueError("Invalid button group member "+path)
        group = groups.setdefault((owner, buttons, lo, hi, width, handler), set())
        if kind in group:
            raise ValueError("Duplicate button group member "+path)
        group.add(kind)
    if calls != 1 + 3*len(groups) or not groups:
        raise ValueError("Unexpected number of button group operations")
    src = galaxy("RosterCheck60")
    packed = compact_script(stream)
    if sum(packed.count(candidate) for candidate in {
            compact_script(tokens(src)), compact_script(tokens(index_table_names(src)))}) != 1:
        raise ValueError("Missing or altered button group helper")
    phases = phase_bodies(stream, ends, ("UMSX_Prepare", "UMS_AutoPrepareFields"))
    checked = set()
    for (owner, buttons, lo, hi, width, _), members in groups.items():
        path = buttons+"[i0]"
        if len(members) != 2 or path in checked or counts[f"StockPosition\tControl\t{path}"] != 1:
            raise ValueError("Missing or duplicate button group ownership "+path)
        field = binding_key(path, "Control")
        key = binding_key(owner, "Dialog")
        begin = f'i0=0;while(i0<{width}){{k="{field}"+"_"+IntToString(i0);'
        finish = "i0+=1;}"
        for phase, name in enumerate(("UMS_AutoSave", "UMS_AutoCheckFields", "UMSX_Prepare")):
            stop = "returnfalse;" if phase else "return;"
            call = f'if(!UMSF60_Cell(k,{path},"{key}",{owner},i0>={lo}&&i0<={hi},{phase})){{{stop}}}'
            body = phases.get(name, "")
            if (body.count(begin+call+finish) != 1 or
                    (phase == 2 and not 0 <= body.find("UMSX_EndLayout(") < body.index(begin+call))):
                raise ValueError(f"Incorrect button group binding {path} in {name}")
        restore = f"if({path}>0){{UMSX_Control(k,{path},false);}}"
        if phases.get("UMS_AutoPrepareFields", "").count(begin+restore+finish) != 1:
            raise ValueError("Incorrect button group restore "+path)
        checked.add(path)
    return checked
