from ums_scenario.fields import dialog_families
from ums_scenario.compiler.dialogs import guarded_recipe
from ums_scenario.frontend.recovery_ast import index

source = """
int gv_panel;
int gv_label;
void Show(int cost){
    int width;
    int x=-25;
    width=274;
    if (cost<0) { return; }
    Wait(1.0, c_timeGame);
    DialogCreate(640,480,c_anchorCenter,0,0,false);
    gv_panel=DialogLastCreated();
    libNtve_gf_CreateDialogItemLabel(gv_panel,width,19,c_anchorTopLeft,x,124,StringToText("width, x"),Color(100,100,100),false,0.0);
    Wait(0.0,c_timeGame);
    gv_label=DialogControlLastCreated();
    Reward();
}
"""
def child(code):
    return dialog_families(code)[1].get("gv_label")
parent, body=child(source)
assert parent=="gv_panel" and "gv_panel, 274, 19, c_anchorTopLeft, -25, 124" in body,body
assert "Reward" not in body and "Wait" not in body and '"width, x"' in body
assert not index("void Replay(){"+guarded_recipe(body,"Label")+"}")["errors"]
for write in ["width+=5;", "width=200;", "if(cost>0){ width=1; }",
              "while(cost>0){width=1;break;}", "if(cost>0){x+=1;}"]:
    assert not child(source.replace("Reward();",write)),write
for expression in ["(63 + (91 * 1))", "274 - 10", "-(100 + 50)"]:
    projected=child(source.replace("width=274","width="+expression))[1]
    assert expression in projected and not index("void Replay(){"+projected+"}")["errors"]
derived=source.replace("int width;", "int offset=2 + 3; int width;").replace("width=274","width=offset * 8")
assert "(2 + 3) * 8" in child(derived)[1]
assert not child(derived.replace("Reward();", "offset+=5;"))
assert not child(derived.replace("int offset=2 + 3;", "int offset;").replace("Reward();", "offset=4;"))
chain="int a0=1; " + " ".join(f"int a{i}=a{i-1}+a{i-1};" for i in range(1,12))
assert not child(source.replace("int width;",chain+" int width;").replace("width=274","width=a11"))
for rhs in ["cost", "GetWidth()", "cost+100", "c_width", "gv_panel", "3 / 0",
            "1 + GetWidth()", "2.0 * 100", "(100 - (cost * 0))"]:
    assert not child(source.replace("width=274","width="+rhs)),rhs
assert not child(source.replace("width=274;","").replace("Reward();","width=274;"))
print("PASS child constructor specializes dominating local integers without replaying rewards, mutable values or waits")

import quickjs
from ums_scenario.fields import generate
from ums_scenario.templates import Lifecycle

adapter,report=generate(derived,[],[],expanded=True,lifecycle=Lifecycle())
create,load=[line.strip() for line in adapter.splitlines() if "UMSX_Child" in line]
assert "Standard enabled and visible flags checked per player" in report
assert "ChildRebind" in report
vm=quickjs.Context()
vm.eval("""
let k="test", gv_panel=13, gv_label=0, c_anchorTopLeft=2;
let created=0, restored=0, error="", args=[], reject=false;
function UMS_LoadInt(key){return 2;}
function StringToText(t){return t;}
function Color(r,g,b){return [r,g,b];}
function libNtve_gf_CreateDialogItemLabel(...values){
    if(reject)return 0;
    args=values;
    return ++created;
}
function DialogControlLastCreated(){if(reject)throw Error("stale handle");return created;}
function DialogControlGetDialog(id){return args[0];}
function DataTableSetString(_,key,message){error=message;}
function UMSX_Control(key,id,save){if(id!==created || save)throw Error("wrong widget");restored++;}
"""+create.replace("void ","function ")+"function replay(){"+load+"}")
for turn in range(100):
    vm.eval("gv_label=0; gv_panel++; replay(); replay();")
    assert vm.eval("args[0]===gv_panel && args[1]===40 && args[4]===-25 && args[6]==='width, x'")
    assert vm.eval("created")==turn+1 and vm.eval("restored")==2*(turn+1)
assert vm.eval("error===''")
assert vm.eval("gv_label=0;reject=true;replay();error!=='' && created===100 && restored===200")
print("PASS projected label replay x100 follows recreated parents, evaluates offsets and rejects stale IDs")

positioned = derived[:derived.index("    libNtve")] + """
    DialogControlCreate(gv_panel,c_triggerControlTypeImage);
    Wait(0.0,c_timeGame);
    DialogControlSetPosition(DialogControlLastCreated(),PlayerGroupAll(),c_anchorTopLeft,x,width);
    gv_label=DialogControlLastCreated();
    Reward();
}
"""
rebuild=child(positioned)[1]
assert "Wait" not in rebuild and "Reward" not in rebuild and "width" not in rebuild
assert "DialogControlSetPosition(DialogControlLastCreated(), PlayerGroupAll(), c_anchorTopLeft, -25, (2 + 3) * 8)" in rebuild
assert not child(positioned.replace("0.0,c_timeGame", "2.0,c_timeGame"))
assert not child(positioned.replace("gv_label=DialogControl", "Wait(0.0,c_timeGame);gv_label=DialogControl"))
assert not child(positioned.replace("x,width", "x,cost"))
assert not child(positioned.replace("x,width", "x,Reward()"))
assert not child(positioned.replace("PlayerGroupAll()", "PlayerGroupSingle(cost)"))
assert not child(positioned+"void PlayerGroupAll(){Reward();}")
print("PASS immutable placement replay across pending UI gap with no duplicated wait or handler")

multiple=positioned.replace("Wait(0.0,c_timeGame);","").replace("x,width","1,2").replace(
    "gv_label=DialogControl", "DialogControlSetVisible(DialogControlLastCreated(),PlayerGroupAll(),true); gv_label=DialogControl")
assert "DialogControlSetVisible" in child(multiple)[1]
