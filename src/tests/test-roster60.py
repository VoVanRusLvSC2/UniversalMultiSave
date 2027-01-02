"""Conditional stock buttons must use the same parent and slot in every phase."""
from ums_scenario.verification.roster import stock_buttons
from ums_scenario.parser.lexer import tokens, pairs
from ums_scenario.presentation import binding_key, index_table_names
from ums_scenario.templates import galaxy

path = "buttons[i0]"
key = binding_key("menu", "Dialog")
field = binding_key(path, "Control")
rows = ["StockPosition\tControl\t"+path]
for kind, name in (("Control", path), ("Dialog", "menu")):
    rows += [f"Supported\t{kind}\t{name}\tChecked.",
             f"Roster60\t{kind}\t{name}\tmenu\tbuttons\t1\t3\t5\tBuild"]

def loop(body):
    return f'i0=0;while(i0<5){{k="{field}"+"_"+IntToString(i0);{body}i0+=1;}}'

source = index_table_names(galaxy("RosterCheck60"))
for phase, fn in enumerate(("UMS_AutoSave", "UMS_AutoCheckFields", "UMSX_Prepare")):
    drain = "UMSX_EndLayout();" if phase == 2 else ""
    stop = "return false;" if phase else "return;"
    check = f'if(!UMSF60_Cell(k,{path},"{key}",menu,i0>=1&&i0<=3,{phase})){{{stop}}}'
    source += f'\nbool {fn}(){{{drain}{loop(check)}}}'
source += "\nvoid UMS_AutoPrepareFields(){"+loop(f"if({path}>0){{UMSX_Control(k,{path},false);}}")+"}"

def verify(text, report):
    stream = list(tokens(text))
    return stock_buttons(stream, pairs(stream), report)

assert verify(source, rows) == {path}
cases = [(source, rows[:j]+rows[j+1:]) for j in range(len(rows))]
for old, new in (("UMSX_EndLayout();", ""), ("i0<=3,2", "i0<=4,2"), ("i0<5", "i0<4"),
                 ("UMSX_StockPosition47(id);", ""), ("UMSX_CheckStock47(key,id);", ""),
                 (key, "other"), ("i0>=1", "i0>=0"), ("UMSX_Control(k,buttons[i0],false);","")):
    assert old in source
    cases.append((source.replace(old, new, 1), rows))
for text, report in cases:
    try:
        verify(text, report)
    except ValueError:
        continue
    raise AssertionError("Invalid group accepted")
print("PASS conditional button windows, vacant slots, owner, samples and readback")
