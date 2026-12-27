"""Bounded widget loops must retain every original slot and the final iterator."""
import json
from ums_scenario.frontend.recovery_ast import index, _worker_parser, _parser_input
from ums_scenario.analysis.scalar_widgets import scalar_families
source="""
int gv_host;
int[5] gv_buttons;
int gv_tail;
void Build(){
    int i;
    DialogCreate(600,180,c_anchorBottom,0,0,true);
    gv_host=DialogLastCreated();
    i=1;
    for(;i<=4;i+=1){
        libNtve_gf_CreateDialogItemButton(DialogLastCreated(),60,60,c_anchorLeft,i*60,10,StringToText(""),StringToText(""),"");
        gv_buttons[i]=DialogControlLastCreated();
    }
    DialogControlCreate(DialogLastCreated(),c_triggerControlTypeImage);
    gv_tail=DialogControlLastCreated();
}
"""
def plan(text):
    vm,_=_worker_parser()
    return json.loads(vm.get("umsDialogBuilders")(_parser_input(text),True,"[]",True,"[]",False,False,"[]"))
def bind(text):
    return scalar_families(text,index(text),{"gv_host":"Dialog","gv_buttons[]":"Control","gv_tail":"Control"},[])

family=bind(source)
assert family["gv_host"][2]==("gv_buttons[]","gv_tail")
assert family["gv_tail"][0]=="gv_host"
assert "for(;i<=4;i+=1)" in family["gv_host"][1]
from ums_scenario.presentation import binding_key
key=binding_key("gv_buttons[i0]", "Control")
assert f'gv_buttons[i]=UMSL47_Claim("{key}"+"_"+IntToString(i),true,UMSL47_DialogControlLastCreated())' in family["gv_host"][1]
assert "gv_host" not in bind(source.replace("i<=4","i<=5"))
assert "gv_host" not in bind(source.replace("i+=1","i+=2"))
assert "gv_host" not in bind(source.replace("gv_buttons[i]","gv_buttons[1]"))
assert "gv_host" not in bind(source.replace("gv_buttons[i]","Unknown();gv_buttons[i]"))
assert "gv_host" not in bind(source.replace("gv_buttons[i]","i+=1;gv_buttons[i]"))
fixture="const int limit=4;"+source.replace("i<=4","i<=limit")
assert "gv_host" in bind(fixture)
assert "gv_host" not in bind(fixture.replace("const int","int"))
alias=source.replace("int gv_tail;", "int gv_tail; int[5] gv_copy;").replace(
    "gv_buttons[i]=", "gv_copy[i]=DialogControlLastCreated(); gv_buttons[i]=")
assert not plan(alias)["loopFamilies"]

loop=source[source.index("    i=1;"):source.index("    DialogControlCreate")]
multi=source.replace("int gv_host;", "int gv_host; int[5] gv_icons;").replace(loop,loop+loop.replace("gv_buttons","gv_icons"))
def multi_bind(text):
    return scalar_families(text,index(text),{"gv_host":"Dialog","gv_buttons[]":"Control","gv_icons[]":"Control","gv_tail":"Control"},[])
projection=multi_bind(multi)["gv_host"][1]
assert projection.count("for(;i<=4;i+=1)")==2
assert projection.index("gv_buttons[i]=")<projection.index("gv_icons[i]=")<projection.index("gv_tail=")
assert "gv_host" not in multi_bind(multi.replace("gv_icons[i]","gv_buttons[i]"))
uneven=multi.replace("i<=4","i<=3",1).replace("int[5] gv_buttons","int[4] gv_buttons")
assert "gv_host" in multi_bind(uneven)
assert "gv_host" not in multi_bind(uneven.replace("int[5] gv_icons","int[4] gv_icons"))
assert "gv_host" not in multi_bind(multi.replace("int[5] gv_icons","int[4] gv_icons"))
from pathlib import Path
from xml.etree import ElementTree
from ums_scenario.analysis.globals import scan_scripts
from ums_scenario.fields import generate
files={Path("cards.galaxy"):source+"void Close(){DialogDestroy(gv_host);}"}
state=scan_scripts(ElementTree.fromstring("<TriggerData><Root/></TriggerData>"),"",files)
assert "gv_buttons[]" in state.direct_claims, state.direct_claims
code,report=generate("",[],[],expanded=True,scripts=state,index_controls=True)
assert "gv_buttons[i]=UMSL47_Claim" in code
assert "gv_buttons[i]=UMSL47_Claim" in next(iter(files.values()))

from ums_scenario.verification.widget_claims import verify_observed_claims
for body in (code,next(iter(files.values()))):
    claims=[row for row in report.splitlines() if row.startswith("DirectClaim48\tControl\tgv_buttons[")]
    assert verify_observed_claims([body],claims)==1
    try:
        verify_observed_claims([body.replace("IntToString(i)","IntToString(1)")],claims)
    except ValueError:
        pass
    else:
        raise AssertionError("incorrect replay coordinates accepted")

# The editor increments the local once after the last constructed cell.
# An independent child repair has no frame from the original builder.
tail="DialogControlCreate(DialogLastCreated(),c_triggerControlTypeImage);"
art='libNtve_gf_CreateDialogItemImage(DialogLastCreated(),75,75,c_anchorLeft,(25+((i-1)*(75+(150/limit)))),0,StringToText(""),"frame.dds",c_triggerImageTypeNormal,false,Color(100,100,100),c_triggerBlendModeNormal);'
trailing=fixture.replace(tail,art)
child=bind(trailing)["gv_tail"][1]
assert "(25 + ((5 - 1) * (75 + (150 / 4))))" in child,child
assert "DialogLastCreated()" not in child and "gv_host" in child
assert "gv_tail" not in bind(trailing.replace(art,"i+=1;"+art))
assert "gv_tail" not in bind(trailing.replace("150/limit","150/(i-5)"))
assert "gv_tail" not in bind(trailing.replace("150/limit","150/0"))
assert "gv_tail" not in bind(trailing.replace("150/limit","150/Unknown()"))
print("PASS post-loop constructor uses checked final integer coordinates without a caller frame")

import sys
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from check_scalar_widgets import verify_widget_preflight, scalar_widgets
from ums_scenario.parser.lexer import tokens,pairs
def audit(script):
    stream=list(tokens(script))
    rows=report.splitlines()
    return verify_widget_preflight(stream,pairs(stream),rows,scalar_widgets(rows))
assert audit(code)==3
for before,after in [("i0>=1 && i0<5","i0>=0 && i0<5"),
                     ("i0<1 || i0>=5","i0<0 || i0>=5"),
                     ("CreateDialogItemButton(gv_host,", "CreateDialogItemButton(gv_foreign,"),
                     ("gv_buttons[i0]=UMSL47_Claim","gv_buttons[0]=UMSL47_Claim")]:
    assert before in code
    try:
        audit(code.replace(before,after))
    except ValueError:
        continue
    raise AssertionError(before)
print("PASS indexed repair requires exact child claim, scalar owner, bounds and absence guards")

from widget_vm48 import widget_vm, install
vm=widget_vm(code)
vm.eval("""
let gv_host=0,gv_tail=0,gv_buttons=Array(5).fill(0),coords=new Map();
const c_anchorBottom=1,c_anchorLeft=2,c_triggerControlTypeImage=3;
function DialogControlCreate(parent){return libNtve_gf_CreateDialogItemImage(parent)}
function libNtve_gf_CreateDialogItemButton(parent,w,h,anchor,x,y){
    const id=DialogControlCreate(parent);
    coords.set(id,x);
    return id;
}
""")
hud=next(iter(files.values()))
install(vm,hud[:hud.index("int gv_host;")])
install(vm,Path("ums_scenario/galaxy/ObservedWidget.galaxy").read_text(encoding="utf-8-sig"))
install(vm,code[code.index("void UMSX_Scalar"):code.index("void UMSL47_ForgetControl")])
install(vm,code[code.index("void UMS_AutoSave"):code.index("void UMS_AutoRestore")])
install(vm,code[code.index("void UMS_AutoPrepareFields"):code.index("void UMS_BindScenario")])
vm.eval("UMSX_Scalar"+binding_key("gv_host","Dialog")+"();")
vm.eval("""
UMS_AutoSave();
for(let cycle=0;cycle<100;cycle++){
    let i=1+cycle%4;
    const before=gv_buttons.slice(), tail=gv_tail;
    UMSL47_DialogControlDestroy(gv_buttons[i]);
    UMS_AutoPrepareFields();
    UMS_AutoPrepareFields();
    if(gv_buttons[i]===before[i]||gv_tail!==tail||gv_buttons[0]!==0)throw Error("wrong repair");
    if(engine.size!==1||pictures.size!==5||errors.length)throw Error(JSON.stringify(errors));
    for(let j=1;j<=4;j++){
        if(coords.get(gv_buttons[j])!==60*j||pictures.get(gv_buttons[j])!==gv_host)throw Error("bad coordinate");
        if(i!==j&&gv_buttons[j]!==before[j])throw Error("unrelated sibling changed");
    }
}
UMSL47_DialogDestroy(gv_host);
UMS_AutoPrepareFields();
if(engine.size!==1||pictures.size!==5||errors.length)throw Error("parent recreation");
""")
print("PASS 100 independent slot repairs preserve sibling IDs, coordinates and parent regeneration")

from ums_scenario.verification.registered_controls import verify as check_registered
def typed(script):
    stream=list(tokens(script))
    check_registered(stream,pairs(stream),report.splitlines())

assert "RegisteredControl49\tControl\tgv_buttons[i0]" in report,report
typed(code)
for test in ("UMSF49_Registered(k,0,0,", "UMSF49_Registered(k,gv_buttons[i0],gv_host,"):
    assert test in code
    try:
        typed(code.replace(test,"Missing("))
    except ValueError:
        continue
    raise AssertionError(test)
print("PASS typed seat preflight and layout readback remain mandatory in loop families")
