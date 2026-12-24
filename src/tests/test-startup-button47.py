"""Only publish the static button proof when both ownership checks succeed."""
from ums_scenario.fields import generate
from ums_scenario.analysis.globals import ScriptState

source = """
int gv_panel;
int gv_shop;
trigger gt_open;
bool gt_open_Func(bool testConds,bool runActions){
    DialogCreate(300,100,c_anchorCenter,0,0,true);
    gv_panel=DialogLastCreated();
    libNtve_gf_CreateDialogItemButton(gv_panel,100,30,c_anchorCenter,0,0,StringToText(""),StringExternal("Buy"),"Buy.dds");
    gv_shop=DialogControlLastCreated();
    DialogControlSetVisible(DialogControlLastCreated(),PlayerGroupAll(),true);
    return true;
}
void gt_open_Init(){
    gt_open=TriggerCreate("gt_open_Func");
    TriggerAddEventMapInit(gt_open);
}
void InitTriggers(){gt_open_Init();}
void InitMap(){InitTriggers();}
void Purchase(){
    if (EventDialogControl()==gv_shop) {
        DialogControlSetEnabled(gv_shop,PlayerGroupSingle(EventPlayer()),false);
    }
}
"""


def compile_shop(script, external=()):
    return generate(script,[],[],expanded=True,scripts=ScriptState(include_names=set(external)))


code, report=compile_shop(source)
claim="Supported\tControl\tgv_shop\tPrivate startup button"
assert claim in report,report[:1500]
panel="Supported\tDialog\tgv_panel\tPrivate startup window"
assert panel in report
for target in ["gv_panel","DialogLastCreated()"]:
    extra="void Later(){DialogSetTitle("+target+',StringToText("New"));}'
    assert panel not in compile_shop(source+extra)[1]

assert "UMSX_Control(k,gv_shop,true)" in code and "UMSX_Control(k,gv_shop,false)" in code
for bad in [
    'void Later(){trigger local=TriggerCreate("gt_open_Func");}',
    "void Later(){TriggerExecute(gt_open,true,false);}",
    "void Later(){gt_open_Func(false,true);}",
    "void Later(){DialogControlSetSize(gv_shop,PlayerGroupAll(),100,20);}",
    "void Later(){DialogControlSetSize(DialogControlLastCreated(),PlayerGroupAll(),100,20);}",
    "void Later(){Forward(gv_shop);}",
    "void Later(){DialogDestroy(gv_panel);}",
]:
    assert claim not in compile_shop(source+bad)[1],bad
for name in ["gt_open","gt_open_Func","gv_shop","gv_panel"]:
    assert claim not in compile_shop(source,[name])[1],name
for extra in ["TriggerExecute(TriggerGetCurrent(),true,false);","UnknownHelper();","Wait(0,c_timeGame);"]:
    assert claim not in compile_shop(source.replace("return true;",extra+" return true;"))[1]
assert claim not in compile_shop(source.replace("TriggerAddEventMapInit(gt_open);",""))[1]
print("PASS startup button proof requires private ownership, fixed callback, stable recipe and flag-only writes")

from pathlib import Path
import sys
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from check_compiled import verify_startup_ui
from ums_scenario.parser.lexer import tokens, pairs
from ums_scenario.presentation import binding_key


def check_packed(script):
    stream=list(tokens(script))
    verify_startup_ui(stream,pairs(stream),report.splitlines())


check_packed(code)
for field,kind in [("gv_shop","Control"),("gv_panel","Dialog")]:
    key=binding_key(field,kind)
    for broken in [code.replace("UMS_Register"+kind+"(k,"+field+")","Skip()"),
                   code.replace('k="'+key+'"','k="Wrong"'),
                   code.replace("UMSX_UI"+binding_key("gv_panel","Dialog")+"();","Skip();")]:
        try:
            check_packed(broken)
        except ValueError:
            continue
        raise AssertionError(field)
print("PASS packed startup UI rejects missing registration, swapped keys and skipped parent recreation")
