"""One native widget may be referenced by an entire player-indexed array."""
import re
import quickjs
from ums_scenario.fields import generate
from ums_scenario.frontend.recovery_ast import index
source="""int[17] gv_buttons;
void Setup() {
    playergroup group;
    int seat;
    DialogControlCreate(1,c_triggerControlTypeButton);
    group=PlayerGroupAll();
    seat=-1;
    while(true) {
        seat=PlayerGroupNextPlayer(group,seat);
        if(seat<0) { break; }
        gv_buttons[seat]=DialogControlLastCreated();
    }
}
void Click() {DialogControlSetEnabled(gv_buttons[EventPlayer()],PlayerGroupSingle(EventPlayer()),false);}
"""
code,report=generate(source,(),(),expanded=True)

assert "SharedUI" in report and "Partial" in report
fade = source + "void Fade(){DialogControlFadeTransparency(gv_buttons[1],PlayerGroupAll(),1.0,75.0);}"
fade_code,fade_report=generate(fade,(),(),expanded=True)
assert "SharedUI" in fade_report and "Partial" in fade_report
assert fade_code.count("UMSX_Control(k,p,true)") == fade_code.count("UMSX_Control(k,p,false)") == 1
assert not index(fade.replace(",75.0",""))["sharedUI"]
assert not index(fade+"void DialogControlFadeTransparency(int a,playergroup g,fixed d,fixed t){}")["sharedUI"]
assert "@" not in code
assert code.count("UMSX_Control(k,p,true)") == 1
assert code.count("UMSX_Control(k,p,false)") == 1
assert "UMS_RegisterControl(k,gv_buttons[i0])" not in code
for old, new in [
    ("seat=-1", "seat=1"), ("PlayerGroupAll()", "PlayerGroupActive()"),
    ("seat<0", "seat<=0"), ("PlayerGroupNextPlayer(group,seat)", "Other(group,seat)"),
    ("gv_buttons[seat]=", "Wait(0,0);gv_buttons[seat]="),
    ("gv_buttons[seat]=", "DialogControlCreate(1,2);gv_buttons[seat]="),
    ("gv_buttons[seat]=", "gv_buttons[1]="),
    ("break;", "continue;"), ("while(true)", "while(flag)"),
    ("DialogControlSetEnabled(", "DialogControlSetPretend("),
]:
    assert not index(source.replace(old, new))["sharedUI"], old
for tail in ("void Drop(){ DialogControlDestroy(gv_buttons[1]); }",
             "void Touch(){ gv_buttons[1]=7; }",
             "void Shadow(){ int[17] gv_buttons; }",
             "void Alias(){ Other(gv_buttons); }",
             "void Alias(){ Other(gv_buttons[2]); }",
             "int DialogControlLastCreated(){return 1;}"):
    assert not index(source+tail)["sharedUI"], tail
print("PASS shared UI requires an isolated group loop and excludes competing writers and shadowing")


def function(body, name):
    start = body.index("UMS_Auto" + name + "(")
    end = body.index("\n}", start)
    # Only the emitted subset in this fixture is evaluated.
    block = body[start:end+2].replace("bool ", "")
    return "function " + re.sub(r"\b(int|string) ", "let ", block)


for dialog in (False, True):
    script = source
    if dialog:
        script = script.replace("DialogControlLastCreated", "DialogLastCreated")
        script = script.replace("DialogControlSetEnabled", "DialogSetVisible")
        script = script.replace("DialogControlCreate(1,c_triggerControlTypeButton)", "DialogCreate(1,2,3,4,5,true)")
    body, audit = generate(script, (), (), expanded=True)
    assert "SharedUI" in audit
    vm = quickjs.Context()
    vm.eval("""
    let gv_buttons=Array(17).fill(-1), bank={}, live={}, calls=[], errors=[], hidden=[];
    const c_invalidDialogControlId=-1, c_invalidDialogId=-1;
    function UMS_RegisterControl(k,id){calls.push(id);}
    function UMS_RegisterDialog(k,id){calls.push(id);}
    function UMS_SaveInt(k,v){bank[k]=v;}
    function UMS_SaveString(k,v){bank[k]=v;}
    function UMS_LoadInt(k){return bank[k]||0;}
    function UMS_LoadString(k){return bank[k]||"";}
    function DataTableValueExists(_,k){return k in live;}
    function DataTableSetBool(_,k,v){live[k]=v;}
    function DataTableValueRemove(_,k){delete live[k];}
    function DataTableSetString(_,k,v){errors.push([k,v]);}
    function PlayerGroupAll(){return 0;}
    function DialogControlSetVisible(id,g,v){hidden.push(id);}
    function DialogSetVisible(id,g,v){hidden.push(id);}
    let flags=[true,false,true], transfers=0;
    function UMSX_Control(k,p,save){
        transfers++;
        if(save) bank[k]=flags.slice();
        else flags=bank[k].slice();
    }
    """)
    for action in ("Refresh","Save","PrepareFields","CheckFields"):
        vm.eval(function(body, action))
    vm.eval("""
        gv_buttons[1]=gv_buttons[3]=gv_buttons[16]=7;
        UMS_AutoRefresh(); UMS_AutoSave();
        for(let i=0;i<100;i++){
            gv_buttons.fill(-1);gv_buttons[2]=70+i;
            flags=[false,true,false];
            if(!UMS_AutoCheckFields(false,true)) throw Error('preflight');
            UMS_AutoPrepareFields(); UMS_AutoRefresh();
            if(!gv_buttons.every((id,n)=>id===([1,3,16].includes(n)?70+i:-1))) throw Error('alias');
        }
    """)
    assert vm.eval("calls.length===101 && calls[100]===169 && errors.length===0")
    assert vm.eval("transfers===0" if dialog else "transfers===101 && flags.join()==='true,false,true'")
    vm.eval("gv_buttons[2]=999;")
    assert not vm.eval("UMS_AutoCheckFields(false,true)")
    vm.eval("gv_buttons.fill(-1);")
    assert not vm.eval("UMS_AutoCheckFields(false,true)")
    vm.eval("UMS_AutoSave(); gv_buttons[2]=55; UMS_AutoPrepareFields();UMS_AutoRefresh()")
    assert vm.eval("gv_buttons.every(id=>id===-1) && hidden[0]===55 && calls[101]===0")
    vm.eval("let slots=Object.keys(bank).find(k=>k.endsWith('Slots47')); bank[slots]=131073;")
    assert not vm.eval("UMS_AutoCheckFields(false,true)")
    vm.eval("delete bank[slots]")
    assert not vm.eval("UMS_AutoCheckFields(false,true)")
print("PASS shared dialog and control aliases x100, changed IDs, sparse seats, hidden future and corrupt masks")

from pathlib import Path
import sys
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tools"))
from check_compiled import verify_shared_ui, tokens, pairs


def check_packed(script):
    stream = list(tokens(script))
    return verify_shared_ui(stream, pairs(stream), report.splitlines())


assert check_packed(code) == 1
assert check_packed(re.sub(r"\b(k|p|mask|i0)\b", r"umsLocal_\1_", code)) == 1
for fragment in ("UMSX_Control(k,p,true);", "UMSX_Control(k,p,false);", "gv_buttons[i0]=p;",
                 "UMS_RegisterControl(k,p);", "mask>=131072", "UMS_SaveInt(k+\"Slots47\",mask+1);"):
    try:
        check_packed(code.replace(fragment, ""))
    except ValueError:
        continue
    raise AssertionError(fragment)
print("PASS packed shared UI rejects missing capture, preflight, registration and replay")
