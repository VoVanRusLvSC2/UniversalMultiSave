"""Only reopen an unambiguous per-player profile after a resumed sleep."""
from ums_scenario.waits import wait_worker

body = """
    // Variable Declarations
    int seat;
    // Variable Initialization
    seat=2;
    // Actions
    if (!runActions) {return true;}
    BankLoad("player", seat);
    Wait(0.0, c_timeGame);
    if ((BankValueGetAsInt(BankLastCreated(), "slots", "taken") == 1)) {
        Award();
    }
    return true;
"""


def worker(text):
    source = "trigger gt_shop; bool gt_shop_Func(bool testConds,bool runActions) {" + text + "}"
    return wait_worker("gt_shop", text, 7, source)[0]


out = worker(body)
reopen = 'if (uwPc==1) { BankLoad("player",seat); }'
assert out.count(reopen) == 1 and out.count("BankLoad(") == 2
assert out.index("seat=uwData") < out.index("UMSW_Sleep") < out.index(reopen) < out.index("seat=2")
assert out.count("Award();") == 1
for change, replacement in [
    ('"player"', 'ProfileName()'),
    (', seat);', ', CurrentSeat());'),
    ('Wait(', 'Other();\n    Wait('),
    ('if ((', 'Other();\n    if (('),
    ('BankValueGetAsInt', 'CustomRead'),
    ('BankLastCreated()', 'OtherProfile()'),
    ('"slots"', 'DynamicSection()'),
    (' == 1', ' == ChangeProfile()'),
]:
    assert "if (uwPc==1) { BankLoad(" not in worker(body.replace(change, replacement)), change
print("PASS resume profile after sleep with saved player, excluding ambiguous and side-effecting calls")

import re
import quickjs

# Run the emitted worker with an unrelated bank left open by the loader.
script = re.sub(r"\b(?:bool|int|fixed) ", "var ", out).replace("var UMSW_Run7(", "function UMSW_Run7(")
vm = quickjs.Context()
vm.eval("""
let opened, awards, loads, alive, target;
let uwStep=[0,1], uwDeadline=[0,0], uwDataint1=[0,0];
function UMS_IsLoading(){return false;}
function UMSX_Held(){return false;}
function UMSW_Claim(){return 1;}
function GameGetMissionTime(){return 10;}
function UMSW_Sleep(){return alive;}
function BankLoad(key,seat){loads++; opened=key+seat;}
function BankLastCreated(){return opened;}
function BankValueGetAsInt(bank){return +(bank===target);}
function Award(){awards++;}
""" + script)
vm.eval("""
for(let i=0;i<100;i++){
    let seat=1+i%3;
    uwDataint1[1]=seat;
    opened="other";
    target=i%2 ? "player"+seat : "other";
    awards=loads=0;
    alive=i%5!==0;
    UMSW_Run7();
    if(loads!==+alive || awards!==(alive ? i%2 : 0)) throw Error("profile "+i);
}
""")
print("PASS 100 profile resumptions including a foreign bank and expired generations")

panel = """
int gv_panel;
int gv_label;
trigger gt_shop;
void InitGlobals(){
    gv_panel=c_invalidDialogId;
    gv_label=c_invalidDialogControlId;
}
void InitMap(){InitGlobals();}
void gt_shop_Init(){
    gt_shop=TriggerCreate("gt_shop_Func");
    TriggerAddEventMapInit(gt_shop);
}
"""
actions = body.replace('BankLoad(', """
    DialogCreate(320,210,c_anchorCenter,0,0,true);
    Wait(0.0, c_timeGame);
    gv_panel = DialogLastCreated();
    libNtve_gf_CreateDialogItemLabel(gv_panel,100,50,c_anchorTopLeft,10,10,StringExternal("caption"),Color(100,100,100),false,0.0);
    Wait(0.0, c_timeGame);
    gv_label = DialogControlLastCreated();
    BankLoad(""").replace('Award();',
    'libNtve_gf_SetDialogItemText(DialogControlLastCreated(),StringExternal("taken"),gv_players[seat]);')


def label_worker(prefix, text):
    source = prefix + "bool gt_shop_Func(bool testConds,bool runActions) {" + text + "}"
    return wait_worker("gt_shop", text, 7, source)[0]


bound = label_worker(panel, actions)
assert "if (uwProfileResume) { libNtve_gf_SetDialogItemText(gv_label," in bound
assert "else { libNtve_gf_SetDialogItemText(DialogControlLastCreated()" in bound
for mutation in ("TriggerAddEventMapInit(gt_shop);", "gv_label=0;", "TriggerExecute(gt_shop,true,false);"):
    assert "uwProfileResume" not in label_worker(panel+"void Change(){"+mutation+"}", actions)
for extra in ("NewControl();", "DialogControlCreate(gv_panel,c_triggerControlTypeButton);"):
    assert "uwProfileResume" not in label_worker(panel, actions.replace("BankLoad(", extra+"\n    BankLoad("))
print("PASS restored profile label requires a private target, single registration and no intervening constructor")

from ums_scenario.analysis.globals import ScriptState
from ums_scenario.fields import generate

def build_profile(extra="", drop_edge=False):
    prefix = panel.replace("void InitMap(){InitGlobals();}",
        "void InitTriggers(){gt_shop_Init();}\nvoid InitMap(){InitGlobals(); InitTriggers();}")
    body = actions.replace('BankLoad(',extra+'BankLoad(')
    source = prefix+"bool gt_shop_Func(bool testConds,bool runActions) {"+body+"}"
    state = ScriptState()
    worker = wait_worker("gt_shop",body,7,source,staging={},staged_bindings=state.staged_bindings)[0]
    if drop_edge:
        trigger, edges = state.staged_bindings[7]
        assert edges[-1] == ("gv_label", "profile")
        state.staged_bindings[7] = trigger,edges[:-1]
    generated, rows = generate(source,(),(),expanded=True,transformed=worker,scripts=state)
    return generated, rows, worker

code, report, emitted = build_profile()
assert "Staged private startup label" in report and "Private startup window" in report
assert "BankLoad(" not in code and "BankValueGetAsInt(" not in code
assert "Staged private startup" not in build_profile(drop_edge=True)[1]
for unsafe in ("gv_label=0;\n    ", "CustomAction();\n    ", 'BankLoad("another",seat);\n    '):
    assert "Staged private startup" not in build_profile(unsafe)[1]
print("PASS profile labels require the resume edge, no external resets, no replay of the profile loop")

from pathlib import Path
import sys
from ums_scenario.analysis.actions import route_observers
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from check_compiled import verify_startup_ui, tokens, pairs

def check_worker(script):
    stream=list(tokens(script))
    verify_startup_ui(stream,pairs(stream),report.splitlines())

packed = route_observers(emitted)+"\n"+route_observers(code)
check_worker(packed)
for original, change in (
    ("uwProfileResume=true;", "uwProfileResume=false;"),
    ("SetDialogItemText(gv_label,", "SetDialogItemText(gv_panel,"),
    ("if (uwProfileResume)", "if (false)"),
    ('BankLoad("player",seat)', 'Other("player",seat)'),
):
    assert original in packed
    try:
        check_worker(packed.replace(original, change))
    except ValueError as exc:
        assert "profile label" in str(exc), exc
    else:
        raise AssertionError(change)
print("PASS packed profile branch, target, bank and resume flag checked independently")
