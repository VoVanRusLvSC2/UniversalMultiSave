"""Event references consumed outside the callback must follow replacement IDs."""
from ums_scenario.fields import generate
from ums_scenario.frontend.recovery_ast import index
from ums_scenario.presentation import binding_key

source = """
int gv_choice;
int[3] gv_buttons;
int gv_host;
trigger gt_pick;
void Create(int w){DialogCreate(w,100,c_anchorTop,0,0,false);}
void Build(int i) {
    DialogCreate(70,100,c_anchorTop,0,0,false);
    gv_host=DialogLastCreated();
    DialogControlCreate(DialogLastCreated(),c_triggerControlTypeButton);
    gv_buttons[i]=DialogControlLastCreated();
}
bool Pick(bool test,bool run) {
    gv_choice=EventDialogControl();
    return true;
}
void Read(){
    int choice;
    choice=gv_choice;
    if(choice==gv_buttons[1]){return;}
    else if(choice==gv_buttons[2]){return;}
}
void InitGlobals(){gv_choice=c_invalidDialogControlId;}
void InitMap(){
    gt_pick=TriggerCreate("Pick");
    TriggerAddEventDialogControl(gt_pick,c_playerAny,c_invalidDialogControlId,c_triggerControlEventTypeClick);
}
"""
code,report=generate(source,[],[],expanded=True)
assert "DelayedClick49" in report, report[:670]
assert not index(code)["errors"]

from ums_scenario.verification.delayed_clicks import verify
from ums_scenario.parser.lexer import tokens, pairs
from widget_vm48 import install
import quickjs

def check(body):
    stream=list(tokens(source+body))
    verify([t.text for t in stream],pairs(stream),report.splitlines())

check(code)
for old in ("gv_choice=value;", "value=gv_buttons[1];", "value==gv_buttons[2]"):
    try:
        check(code.replace(old,"false"))
    except ValueError:
        continue
    raise AssertionError(old)
key=binding_key("gv_choice","Control")
vm=quickjs.Context()
vm.eval("const c_invalidDialogControlId=0;let gv_choice=0,gv_buttons=[0,5,6],record=0; const UMS_LoadInt=k=>record,DataTableSetString=()=>{};")
install(vm,code[code.index("int UMSF49_Matches"):code.index("return true;\n}",code.index("bool UMSF49_Choice"))+14])
vm.eval("""
for(let i=0;i<100;i++){
    record=1+UMSF49_MatchesKEY(gv_buttons[1]);
    gv_buttons[1]+=10;
    if(!UMSF49_ChoiceKEY(true)||!UMSF49_ChoiceKEY(false)||gv_choice!==gv_buttons[1]) throw Error("rebind");
}
record=1+UMSF49_MatchesKEY(gv_buttons[2]);
gv_buttons[2]=0;
if(UMSF49_ChoiceKEY(false)) throw Error("missing target");
record=1+UMSF49_MatchesKEY(0);
gv_buttons[2]=77;
if(!UMSF49_ChoiceKEY(false)||gv_choice!==0) throw Error("sentinel");
record=1+UMSF49_MatchesKEY(78);
if(!UMSF49_ChoiceKEY(false)||gv_buttons.includes(gv_choice)) throw Error("outside");
record=0;
if(UMSF49_ChoiceKEY(true)) throw Error("missing");
""".replace("KEY",key))
for extra in ("Use(choice);","choice=gv_buttons[2];","Wait(1.0, c_timeGame);"):
    assert not index(source.replace("choice=gv_choice;","choice=gv_choice;"+extra))["widgets"]["delayedClicks"]
print("PASS delayed clicks, 100 replacements, unknown click, altered branches and corrupt record")

# With only builder-owned controls there is no independent live-owner
# graph. The selected ID still needs to follow the replacement child.
source="""
int gv_choice;
int gv_exit; int gv_second; int gv_secondHost;
int gv_host;
trigger gt_pick;
void Create(int w){DialogCreate(w,100,c_anchorTop,0,0,false);}
void Build() {
    DialogCreate(70,100,c_anchorTop,0,0,false);
    gv_host=DialogLastCreated();
    DialogControlCreate(DialogLastCreated(),c_triggerControlTypeButton);
    gv_exit=DialogControlLastCreated();
}
bool Pick(bool test,bool run) {
    gv_choice=EventDialogControl();
    return true;
}
void Read(){
    int choice;
    choice=gv_choice;
    if(choice==gv_exit){return;}
    else if(choice==gv_second){return;}
}
void Other(){
    DialogCreate(70,100,c_anchorTop,0,0,false);
    gv_secondHost=DialogLastCreated();
    DialogControlCreate(DialogLastCreated(),c_triggerControlTypeButton);
    gv_second=DialogControlLastCreated();
}
void InitGlobals(){gv_choice=c_invalidDialogControlId;}
void InitMap(){
    gt_pick=TriggerCreate("Pick");
    TriggerAddEventDialogControl(gt_pick,c_playerAny,c_invalidDialogControlId,c_triggerControlEventTypeClick);
}
"""
code,report=generate(source,[],[],expanded=True)
assert "LiveOwnerCheck" not in report and "DelayedClick49" in report
for target in ("gv_exit","gv_second"):
    assert "Supported\tControl\t"+target+"\t" in report
check(code)
for old in ("value=gv_exit;", "value==gv_second", "gv_choice=value;"):
    assert old in code
    try:
        check(code.replace(old,"false"))
    except ValueError:
        continue
    raise AssertionError(old)
_,bad=generate(source.replace("choice=gv_choice;","choice=gv_choice;Use(choice);"),[],[],expanded=True)
assert "DelayedClick49" not in bad and "Supported\tControl\tgv_exit\t" not in bad
print("PASS delayed clicks on reconstructed child buttons with no live-owner graph")
