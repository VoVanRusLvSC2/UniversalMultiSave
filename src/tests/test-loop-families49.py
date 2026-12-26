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
