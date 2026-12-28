from pathlib import Path
import xml.etree.ElementTree as ET
from ums_scenario.analysis.globals import ScriptState
from ums_scenario.analysis.widget_lifetime import observe_widgets
from ums_scenario.waits import expand_waits

source = """// non-BMP 🚀
int gv_panel;
int gv_choice;
trigger gt_Show;
bool gt_Show_Func(bool testConds, bool runActions) {
    // Actions
    if (!runActions) {return true;}
    DialogCreate(80,60,c_anchorTop,0,0,true);
    gv_panel = DialogLastCreated();
    DialogSetImageVisible(DialogLastCreated(),false);
    DialogSetVisible(DialogLastCreated(),PlayerGroupAll(),true);
    if (gv_choice==1) {
        libNtve_gf_CreateDialogItemImage(DialogLastCreated(),80,60,c_anchorTop,0,0,StringToText(""),"one.dds",c_triggerImageTypeNormal,false,Color(100,100,100),c_triggerBlendModeNormal);
    }
    else if (gv_choice==2) {
        libNtve_gf_CreateDialogItemImage(DialogLastCreated(),60,60,c_anchorTop,0,0,StringToText(""),"two.dds",c_triggerImageTypeNormal,false,Color(100,100,100),c_triggerBlendModeNormal);
    }
    Wait(5.0,c_timeGame);
    DialogSetPosition(DialogLastCreated(),c_anchorTop,10,20);
    DialogControlSetSize(DialogControlLastCreated(),PlayerGroupAll(),40,40);
    Wait(1.0,c_timeGame);
    Wait(7.0,c_timeGame);
    return true;
}
void Start(){gt_Show=TriggerCreate("gt_Show_Func");}
void Close(){DialogDestroy(gv_panel);}
"""
files = {Path("panels.galaxy"): source}
state = ScriptState()
observe_widgets("", files, state)
root = ET.fromstring("<TriggerData><Root/></TriggerData>")
_, runtime, report = expand_waits(root, "", local_files=files, control_locals=state.control_locals)

import re
import quickjs
from ums_scenario.compiler.registered_ui import variant_guard
from ums_scenario.presentation import binding_key

owner="gv_panel"
first,second=children=state.variant_panels[owner]
assert state.scalar_widgets[owner][2]==children
assert all(f"DelayedFactory48\tControl\t{c}\t{owner}" in state.warnings for c in children)
assert state.scalar_widgets[first][0]==state.scalar_widgets[second][0]==owner
import sys
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from check_scalar_widgets import verify_source_claims

rows=state.warnings+[f"WidgetPreflight\tControl\t{c}\t{owner}" for c in children]
fields={binding_key(owner,"Dialog"):("Dialog",owner),
        **{binding_key(c,"Control"):("Control",c) for c in children}}
factories="\n".join(f"void UMSX_Scalar{key}() {{\n{state.scalar_widgets[path][1]}\n}}"
                    for key,(_,path) in fields.items())
verify_source_claims([runtime+factories],fields,rows)
try:
    verify_source_claims([runtime.replace("Image(gv_panel,", "Image(DialogLastCreated(),")+factories],fields,rows)
except ValueError as exc:
    assert "Delayed constructor differs" in str(exc)
else:
    raise AssertionError("Mismatched parent passed verification")
assert "CustomWait\t3" in report and "uwPanel47Phase" not in runtime
worker=runtime.split("bool UMSW_Run1() {",1)[1].split("\n}",1)[0]
worker=re.sub(r"^    (int|fixed|bool) (\w+);",r"    let \2=0;",worker,flags=re.M)
ctx=quickjs.Context()
ctx.eval("""
let gv_panel=0,gv_choice=1,gt_Show=1,uwStep=[0,1],uwDeadline=[0,1];
let seq=10, control=0, active=0, panel=0, applied=0, resized=0;
let image="", held={}, bank={}, warnings=[], c_anchorTop=1,c_triggerImageTypeNormal=1,c_triggerBlendModeNormal=0;
function UMS_IsLoading(){return false}
function UMSX_Held(){return false}
function UMSW_Claim(){return active}
function UMSW_Park(){return 1}
function UMSW_Sleep(){return true}
function GameGetMissionTime(){return 1}
function DialogCreate(){return panel=++seq}
function UMSL47_DialogLastCreated(){return panel}
function DialogLastCreated(){return panel}
function DialogControlLastCreated(){return control}
function UMSL47_DialogControlLastCreated(){return control}
function UMSL47_Claim(k,c,id){held[k]=[id,panel];return id}
function UMSL47_Owns(k,c,id){return held[k]?.[0]===id}
const IntToString=String;function DataTableGetBool(){return true}
function UMSL48_OwnsChild(k,c,p){return c>0&&held[k]?.[0]===c&&held[k]?.[1]===p}
function DialogSetImageVisible(){}
function DialogSetVisible(){}
function PlayerGroupAll(){return 1}
function Color(){return 1}
function StringToText(v){return v}
function libNtve_gf_CreateDialogItemImage(p,w,h,a,x,y,t,i){image=i;return control=++seq}
function DialogSetPosition(p){applied=p}
function DialogControlSetSize(c){resized=c}
function UMS_LoadInt(key){return bank[key]}
function DataTableSetString(a,k,msg){warnings.push(msg)}
""")
ctx.eval("let "+first+"=0,"+second+"=0; function run(){"+worker+"}")
for i,name in enumerate([owner,*children]):
    ctx.eval(f"function create{i}(){{"+state.scalar_widgets[name][1]+"}")
ctx.eval('function valid(){let k="panel";'+variant_guard(children)+'return true;}')
for n in range(100):
    choice=1+n%2
    selected=children[choice-1]
    ctx.eval(f"active=0;gv_choice={choice};run()")
    assert ctx.eval("resized===control&&applied===panel")
    ctx.eval(f"active=1;gv_choice={3-choice};create0();create{choice}();")
    ctx.eval("panel=999;control=888;applied=resized=0;uwStep[1]=1;run()")
    assert ctx.eval(f"applied===gv_panel&&resized==={selected}&&panel===999&&control===888")
    assert ctx.eval("image")==("one.dds" if choice==1 else "two.dds")
    ctx.eval("applied=resized=0;uwStep[1]=3;run()")
    assert ctx.eval("applied===0&&resized===0")
for a,b in [(1,1),(1,2),(2,1),(2,2)]:
    for name,value in zip(children,(a,b)):
        ctx.eval(f'bank["{binding_key(name,"Control")}Slot47"]={value}')
    assert ctx.eval("valid()")== (a+b<=3)
print("PASS variant panel x100, alternate branches, late resume and conflicting records")

from ums_scenario.verification.variant_panels import verify
from ums_scenario.parser.lexer import tokens,pairs
from ums_scenario.analysis.variant_panels import retain_variants
from ums_scenario.frontend.recovery_ast import index

def inspect(code):
    stream=list(tokens(code))
    rows=state.warnings+[f"WidgetPreflight\tControl\t{name}\tgv_panel" for name in children]
    verify(stream,pairs(stream),rows)

artifact = runtime+"bool UMS_AutoCheckFields(){"+variant_guard(children)+"return true;}"
inspect(artifact)
for word in ("UMSL48_OwnsChild", "Slot47", "lv_umsVariant50_"+first.split("_")[2]+"=true;"):
    assert word in artifact
    try:
        inspect(artifact.replace(word,""))
    except ValueError:
        continue
    raise AssertionError("Missing validation of "+word)

for bad in (source.replace('"one.dds"', 'DynamicImage()'),
            source.replace("gv_choice==1","Next()"),
            source.replace("PlayerGroupAll(),true","PlayerGroupAll(),Next()"),
            source.replace("Wait(1.0", "Other(); Wait(1.0"),
            source.replace("Wait(7.0", "Use(DialogControlLastCreated()); Wait(7.0"),
            source+"void Leak(){Pass(gv_panel);}"):
    assert retain_variants(bad,index(bad)["widgets"],[])==(bad,{},[])
assert retain_variants(source,index(source)["widgets"],["Use(gv_panel);"])==(source,{},[])
# A second callback with dynamic setup must not erase the proven family,
# whether it is visited before or after it.
other=source.replace("gv_panel","gv_dynamic").replace("gt_Show","gt_Dynamic")
other=other.replace("int gv_choice;","").replace("Start()", "StartDynamic()").replace("Close()", "CloseDynamic()")
other=other.replace("PlayerGroupAll(),true","PlayerGroupAll(),Next()")
for mixed in (source+other,other+source):
    _, families, _=retain_variants(mixed,index(mixed)["widgets"],[])
    assert set(families)=={owner,*children}
print("PASS altered frame, conflicting ownership and dynamic image rejection")
