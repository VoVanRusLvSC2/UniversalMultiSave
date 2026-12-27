"""Equivalent constructor sites keep independent lifetime stamps."""
from pathlib import Path
import sys
import xml.etree.ElementTree as ET

from ums_scenario.analysis.globals import scan_scripts
from ums_scenario.fields import generate
from ums_scenario.frontend.recovery_ast import verify_worker
from ums_scenario.parser.lexer import tokens, pairs
from widget_vm48 import widget_vm, install

sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from check_scalar_widgets import scalar_widgets, verify_scalar_widgets, verify_source_claims

body = """
    DialogCreate(800,100,c_anchorTop,0,0,true);
    gv_panel=DialogLastCreated();
    DialogSetImageVisible(gv_panel,false);
    libNtve_gf_CreateDialogItemImage(gv_panel,800,80,c_anchorTop,0,0,StringToText(""),"bar.dds",c_triggerImageTypeNormal,false,Color(100,100,100),c_triggerBlendModeNormal);
    gv_bar=DialogControlLastCreated();
"""
def sample(other=body):
    return ("int gv_panel;\nint gv_bar;\nvoid Show(){"+body+"Award();}\n"+
            "void Replay(){"+other+"Wait(1.0,1);}\nvoid Drop(){DialogDestroy(gv_panel);}")

source=sample()
def prepare(src):
    files={"menu":src}
    state=scan_scripts(ET.fromstring("<TriggerData/>"),"",files)
    return state,files["menu"]

state,hud=prepare(source)
code,report=generate("",[],[],expanded=True,scripts=state)
verify_worker(code)
rows=report.splitlines()
fields=scalar_widgets(rows)
assert len(fields)==2, state.scalar_widgets
assert "RegisteredWindow49\tDialog\tgv_panel" in report
assert "Supported\tDialog\tgv_panel" in report
assert "gv_panel" not in prepare(sample(body.replace("800","801")))[0].registered_windows
assert "gv_panel" not in prepare(source+"void Leak(){ Unknown(gv_panel); }")[0].registered_windows
stream=list(tokens(code))
verify_scalar_widgets(stream,pairs(stream),fields,rows)
assert hud.count("=UMSL47_Claim(")==4
assert "Award(" not in code and "Wait(" not in code
for changed in [
    body.replace("800","801"),
    body.replace("bar.dds","alt.dds"),
    body.replace("false","true"),
    body.replace("800","Read()"),
    body.replace("gv_bar=","Wait(1.0,1); gv_bar="),
    body.replace("gv_bar=","Pay(); gv_bar="),
    body.replace("gv_bar=DialogControlLastCreated();",""),
]:
    assert not prepare(sample(changed))[0].scalar_widgets, changed
assert not prepare(source.replace("Wait(1.0,1);", "Wait(1.0,1); DialogDestroy(gv_panel);"))[0].scalar_widgets
assert not prepare(source.replace("int gv_bar;", "fixed gv_bar;"))[0].scalar_widgets
for extra in ["gv_panel=other;", "Unknown(gv_bar);", "gv_bar=other;", "gv_panel=DialogLastCreated();"]:
    assert not prepare(source+"void Extra(){"+extra+"}")[0].scalar_widgets, extra
print("PASS repeated builder proof requires all sites, unambiguous ownership and identical arguments")

# An adjacent, independently bound window can separate a static family from
# the later wait and destroy. A transient worker must never gain two owners.
decorated=body+"""
    libNtve_gf_SetDialogItemRotation(gv_bar,180,PlayerGroupAll());
    DialogSetVisible(gv_panel,PlayerGroupAll(),true);
    DialogControlFadeTransparency(gv_bar,PlayerGroupAll(),0.0,100.0);
"""
boundary="""
    DialogCreate(200,100,c_anchorTop,0,0,true);
    gv_next=DialogLastCreated();
"""
def retired(tail=boundary,after="",other=decorated):
    return ("int gv_panel; int gv_bar; int gv_next;\nvoid First(){"+decorated+boundary+
            "}\nvoid Again(){"+other+tail+"Wait(1.0,1);"+after+"DialogDestroy(gv_panel);}")
repaired,edited=prepare(retired())
assert {"gv_panel","gv_bar"} <= set(repaired.scalar_widgets),repaired.scalar_widgets
projection=repaired.scalar_widgets["gv_panel"]
assert all(name not in str(projection) for name in ("Wait(","DialogDestroy(","gv_next"))
for unsafe in [retired(""),retired(boundary.replace("gv_next","gv_panel")),
               retired(after='Unknown(gv_panel);'),retired(after='Unknown(DialogControlLastCreated());'),
               retired(boundary.replace('gv_next','gv_bar')),
               retired(other=decorated.replace("180","90")),
               retired(other=decorated.replace("180","Rotate()"))]:
    assert "gv_panel" not in prepare(unsafe)[0].scalar_widgets
print("PASS identical windows before a new dialog and later retirement exclude worker actions")

def run_retired(state,hud):
    script,report=generate("",[],[],expanded=True,scripts=state)
    verify_worker(script)
    vm=widget_vm(script)
    vm.eval("""
let gv_panel=0,gv_bar=0,gv_next=0,waits=0,angles=[];
const c_anchorTop=1;
function DialogSetImageVisible(){}
function DialogSetVisible(){}
function PlayerGroupAll(){return 1}
function libNtve_gf_SetDialogItemRotation(id,value){angles.push([id,value])}
function DialogControlFadeTransparency(){}
function UMSX_Fade(){}
function Wait(){waits++}
""")
    install(vm,hud[:hud.index("int gv_panel;")]+hud[hud.index("void First"):])
    install(vm,Path("ums_scenario/galaxy/ObservedWidget.galaxy").read_text(encoding="utf-8-sig"))
    install(vm,script[script.index("void UMSX_Scalar"):script.index("void UMSL47_ForgetControl")])
    install(vm,script[script.index("void UMS_AutoSave"):script.index("void UMS_AutoRestore")])
    install(vm,script[script.index("void UMS_AutoPrepareFields"):script.index("void UMS_BindScenario")])
    vm.eval("""
First();
const neighbor=gv_next;
UMS_AutoSave();
for(let i=0;i<100;i++){
 UMSL47_DialogDestroy(gv_panel);
 UMS_AutoPrepareFields();UMS_AutoPrepareFields();
 if(engine.size!==2||!engine.has(neighbor)||gv_next!==neighbor||waits!==0)throw Error("worker replay");
 if(pictures.size!==1||pictures.get(gv_bar)!==gv_panel||errors.length)throw Error(JSON.stringify(errors));
 if(angles.length!==i+2||angles[i+1][0]!==gv_bar||angles[i+1][1]!==180)throw Error("wrong rotation");
}
""")
run_retired(repaired,edited)
print("PASS 100 retired panel repairs preserve the neighboring window and rotation without waits")

vm=widget_vm(code)
vm.eval("""
let gv_panel=0,gv_bar=0,waits=0;
const c_anchorTop=1;
function DialogSetImageVisible(){}
function Award(){grants++}
function Wait(){waits++}
""")
install(vm,hud[:hud.index("int gv_panel;")]+hud[hud.index("void Show"):])
install(vm,Path("ums_scenario/galaxy/ObservedWidget.galaxy").read_text(encoding="utf-8-sig"))
install(vm,code[code.index("void UMSX_Scalar"):code.index("void UMSL47_ForgetControl")])
install(vm,code[code.index("void UMS_AutoSave"):code.index("void UMS_AutoRestore")])
install(vm,code[code.index("void UMS_AutoPrepareFields"):code.index("void UMS_BindScenario")])
vm.eval("""
Show();
UMS_AutoSave();
for(let i=0;i<100;i++){
 if(i%2===0){Drop(); Replay(); if(i%4===0)Drop();}
 else UMSL47_DialogControlDestroy(gv_bar);
 UMS_AutoPrepareFields();UMS_AutoPrepareFields();
 if(engine.size!==1||pictures.size!==1||grants!==1||waits!==Math.floor(i/2)+1)
    throw Error("duplicated execution");
 if(pictures.get(gv_bar)!==gv_panel||errors.length)throw Error(JSON.stringify(errors));
}
""")
print("PASS repeated builder restore x100 including replacement generations and independent child loss")

# A separate child may arrive after an arbitrary delay in either worker.
late=body[body.index("libNtve"):].replace("gv_bar","gv_badge")
def with_badge(second):
    return ("int gv_badge;\n"+source+
            "\nvoid Early(){"+late+"}\nvoid Late(){Wait(1.0,1);"+second+"}")

for bad in (late.replace("800","777"),late.replace("800","Read()"),
            late.replace("gv_panel","other"),"int gv_badge;"+late):
    assert "gv_badge" not in prepare(with_badge(bad))[0].scalar_widgets

state,hud=prepare(with_badge(late))
code,report=generate("",[],[],expanded=True,scripts=state)
rows=report.splitlines()
fields=scalar_widgets(rows)
assert len(fields)==3, state.scalar_widgets.keys()
assert sum(row.startswith("RepeatedClaims48\t") for row in rows)==3
verify_source_claims([hud,code],fields,rows)
for target in ("gv_panel","gv_bar","gv_badge"):
    for damaged in (hud.replace(target+"=UMSL47_Claim(",target+"=Missing(",1),hud+"\n"+hud):
        try:
            verify_source_claims([damaged,code],fields,rows)
        except ValueError as exc:
            assert "original claims" in str(exc),exc
        else:
            raise AssertionError(target)
print("PASS missing and duplicated original claims cannot hide behind replay factories")
stream=list(tokens(code))
verify_scalar_widgets(stream,pairs(stream),fields,rows)
def exercise_badge(code,hud,repeat):
    vm=widget_vm(code)
    vm.eval("""
    let gv_badge=0,gv_panel=0,gv_bar=0,waits=0;
    const c_anchorTop=1;
    function DialogSetImageVisible(){}
    function Award(){grants++}
    function Wait(){waits++}
    """)
    install(vm,hud[:hud.index("int gv_badge;")]+hud[hud.index("void Show"):])
    install(vm,Path("ums_scenario/galaxy/ObservedWidget.galaxy").read_text(encoding="utf-8-sig"))
    install(vm,code[code.index("void UMSX_Scalar"):code.index("void UMSL47_ForgetControl")])
    install(vm,code[code.index("void UMS_AutoSave"):code.index("void UMS_AutoRestore")])
    install(vm,code[code.index("void UMS_AutoPrepareFields"):code.index("void UMS_BindScenario")])
    scenario = """
    Show();
    UMS_AutoSave();
    Early();
    UMS_AutoPrepareFields();
    if(pictures.size!==1||pictures.has(gv_badge))throw Error("future badge");
    Late();
    UMS_AutoSave();
    for(let i=0;i<100;i++){
     Drop();
     UMS_AutoPrepareFields();UMS_AutoPrepareFields();
     if(engine.size!==1||pictures.size!==2||grants!==1||waits!==1||
        pictures.get(gv_badge)!==gv_panel||errors.length)throw Error(JSON.stringify(errors));
    }
    """
    if not repeat:
        scenario = scenario.replace("Late();","Early();").replace("waits!==1","waits!==0")
    vm.eval(scenario)
    print("PASS repeated detached child absent before creation and restored x100 without another wait")

exercise_badge(code,hud,True)
single = with_badge("")
state,hud = prepare(single)
code,report = generate("",[],[],expanded=True,scripts=state)
rows = report.splitlines()
fields = scalar_widgets(rows)
assert len(fields) == 3 and "DelayedFactory48\tControl\tgv_badge\tgv_panel" in report, report
assert "RepeatedClaims48\tControl\tgv_badge" not in report
verify_source_claims([hud,code],fields,rows)
stream = list(tokens(code))
verify_scalar_widgets(stream,pairs(stream),fields,rows)
# The independent factory replaces a former direct-only claim. Re-run
# the prior writer check too, so no migration can drop or redirect the slot.
from ums_scenario.verification.widget_claims import verify_observed_claims
previous = ["DirectClaim48\tControl\tgv_badge\tConstructor result with generation check"]
verify_observed_claims([hud], previous)
try:
    verify_observed_claims([hud.replace("gv_badge=UMSL47_Claim(", "gv_bar=UMSL47_Claim(")], previous)
except ValueError:
    pass
else:
    raise AssertionError("A different child acquired the original badge slot")
exercise_badge(code,hud,False)
for extra in ("Unknown(gv_badge);","gv_badge=other;"):
    assert "gv_badge" not in prepare(single+"void Escape(){"+extra+"}")[0].scalar_widgets
