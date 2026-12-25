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
vm.eval("""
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
""")
print("PASS repeated detached child absent before creation and restored x100 without another wait")
