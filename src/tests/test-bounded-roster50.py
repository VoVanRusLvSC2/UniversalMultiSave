from ums_scenario.fields import generate
from ums_scenario.parser.lexer import tokens, pairs
from ums_scenario.verification.live_owners import verify_live_owners

source = """trigger gt_Init;
int gv_frame;
int[5] gv_items;
bool Boot(bool testIt,bool runIt){
    int i;
    const int last=3;
    if (!runIt) {return true;}
    DialogCreate(480,240,c_anchorCenter,0,0,true);
    gv_frame=DialogLastCreated();
    i=0;
    for(;i<=last;i+=1){
        libNtve_gf_CreateDialogItemButton(DialogLastCreated(),265,95,c_anchorCenter,0,0,StringToText(""),StringToText(""),"");
        gv_items[i]=DialogControlLastCreated();
    }
    DialogControlCreate(gv_frame,c_triggerControlTypeProgressBar);
    gv_items[4]=DialogControlLastCreated();
    libNtve_gf_SetDialogItemMinimumValue(gv_items[4],0.0,PlayerGroupAll());
    libNtve_gf_SetDialogItemMaximumValue(gv_items[4],100.0,PlayerGroupAll());
    DialogControlSetPosition(gv_items[4],PlayerGroupAll(),c_anchorCenter,0,0);
    DialogControlSetSize(gv_items[4],PlayerGroupAll(),100,30);
    libNtve_gf_SetDialogItemCurrentValue(gv_items[4],12.0,PlayerGroupAll());
    Wait(1.0,c_timeGame);
    return true;
}
void InitTrigger(){
 gt_Init=TriggerCreate("Boot");
 TriggerAddEventMapInit(gt_Init);
}
void InitMap(){InitTrigger();}
"""
code,report = generate(source,(),(),expanded=True)

marker = "FixedBounded50\tDialog\tgv_frame\t"
assert marker in report and "Supported\tDialog\tgv_frame\t" in report
assert "Wait(" not in code.split("void UMSX_UI",1)[1].split("\n}",1)[0]


def check(body, inventory, packed=False):
    stream = list(tokens(body))
    verify_live_owners(stream,pairs(stream),inventory.splitlines(),packed_script=packed)


check(code, report)
for changed, rows, packed in (
    (code.replace("last=3", "last=2"), report, False),
    (code.replace("gv_items[4]=", "gv_items[0]="), report, False),
    (code.replace("i+=1","i+=2"), report, False),
    (code, report.replace(marker,"Removed\tDialog\tgv_frame\t"), False),
    (code, report.replace('"gv_items[i0]",0,3','"gv_items[i0]",0,4'), False),
    (code, report, True),
):
    assert packed or changed!=code or rows!=report
    try:
        check(changed, rows, packed)
    except ValueError:
        continue
    raise AssertionError("Corrupt bounded builder was accepted")

for broken in (
    source.replace("i+=1","i+=2"),
    source.replace("last=3","last=4"),
    source.replace("const int","int"),
    source.replace("gv_items[i]=", "Wait(1.0,c_timeGame);gv_items[i]="),
    source.replace("gv_items[i]=", "i+=1;gv_items[i]="),
    source.replace("gv_items[i]=", "Opaque();gv_items[i]="),
    source.replace("12.0","Opaque()"),
    source.replace("    Wait(", "    DialogControlCreate(gv_frame,c_triggerControlTypeImage);\n    Wait("),
    source.replace("    return true;", "    DialogDestroy(gv_frame); return true;"),
):
    assert source!=broken
    assert marker not in generate(broken,(),(),expanded=True)[1], broken
print("PASS bounded startup roster, mixed slots, first wait, packed order and missing observers")

# Execute the actual preflight blocks, with an additional vacant tail.
# An absent bank entry is zero. It must not be interpreted as a vacant cell.
import quickjs
from ums_scenario.presentation import binding_key
from ums_scenario.verification.bounded_roster import guards

record = next(r for r in report.splitlines() if r.startswith(marker))
key = binding_key("gv_items[i0]", "Control")
with_tail = record.replace('"gv_items[i0]":5','"gv_items[i0]":6')
assert with_tail!=record
vm = quickjs.Context()
vm.eval("""
const c_triggerControlTypeButton=10, c_triggerControlTypeProgressBar=20;
const bank={}, IntToString=String;
let error='';
function UMS_LoadInt(key) { return bank[key] || 0; }
function DataTableSetString(global,key,value) { error=value; }
function check(){let k,i0;error='';
""" + "\n".join(guards(with_tail,report.splitlines())) + """
return true;}
""")
for cell, expected in enumerate([12,12,12,12,22,1]):
    vm.eval(f'bank["{key}_{cell}Raw48"]={expected}')
for cycle in range(100):
    assert vm.eval("check()")
    cell = cycle%6
    address = f"{key}_{cell}"
    saved = vm.eval(f'bank["{address}Raw48"]')
    vm.eval(f'bank["{address}Raw48"]={0 if cycle%2 else 99}')
    assert not vm.eval("check()")
    assert vm.eval("error")=="Startup control mismatch "+address
    vm.eval(f'bank["{address}Raw48"]={saved}')
    assert vm.eval("check()")
broken = code.replace('!=c_triggerControlTypeProgressBar+2','!=c_triggerControlTypeButton+2')
assert broken!=code
try:
    check(broken, report)
except ValueError as exc:
    assert "preflight" in str(exc)
else:
    raise AssertionError("Corrupt preflight accepted")
print("PASS 100 startup inventory corruption and repair cycles including vacant slots")

# Array storage may have a different origin from the loop cursor.
shifted = source.replace("last=3", "last=4").replace("i=0;", "i=1;").replace(
    "gv_items[i]", "gv_items[(i - 1)]")
body, evidence = generate(shifted, (), (), expanded=True)
assert marker in evidence
assert '"gv_items[i0]",0,3,"c_triggerControlTypeButton"' in evidence
check(body, evidence)
for alteration in (
    shifted.replace("(i - 1)", "(i - 2)"),
    shifted.replace("(i - 1)", "(i + 1)"),
    shifted.replace("(i - 1)", "(i * 1)"),
    shifted.replace("(i - 1)", "(i - last)"),
    shifted.replace("i+=1", "i+=2"),
    shifted.replace("gv_items[(i - 1)]", "i+=1; gv_items[(i - 1)]"),
):
    assert marker not in generate(alteration, (), (), expanded=True)[1]
print("PASS shifted publication, underflow, overflow, dynamic offsets and mutated cursors")
