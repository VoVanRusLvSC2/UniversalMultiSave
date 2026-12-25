"""Only actions belonging to the reconstructed UI may run a second time."""
from ums_scenario.fields import dialog_templates

ctor = "DialogCreate(350,175,c_anchorCenter,-25,0,true);"
bind = "shop.window = DialogLastCreated();"
button = "DialogControlCreate(shop.window,c_triggerControlTypeButton);"
save = "shop.buy=DialogControlLastCreated();"
def project(code, args="", extra=""):
    return dialog_templates(extra + "void Build(" + args + ") {" + code + "}")

body = ctor + bind + button + save
recipe = project("int x; x=5; Reward(); gold-=100; " + body +
                 'DialogControlSetEnabled(shop.buy,PlayerGroupAll(),true); Pay();')["shop.window"]
assert "Reward" not in recipe and "gold" not in recipe and "Pay" not in recipe
assert button in recipe and "SetEnabled" in recipe
assert not project(body.replace("350","Reward()"))
assert not project(body.replace("350","x"),"int x")
assert not project("int x; x=Reward();"+body.replace("350","x"))
assert not project("int x; x=5; if(true){x=Reward();}"+body.replace("350","x"))
assert not project(body+"if(true){"+ctor+bind+"}")
assert not project(body,extra="int DialogControlCreate(int a,int b){ GiveGold(); return 1; }")
assert not project(body.replace("c_triggerControlTypeButton","Reward()"))
other = project(body+"DialogControlSetEnabled(other,PlayerGroupAll(),true);")["shop.window"]
assert "other" not in other
direct = project("panel="+ctor+"buy=DialogControlCreate(panel,1);DialogControlSetVisible(buy,PlayerGroupAll(),true);")
assert "SetVisible" in direct["panel"]
assert set(project(body+ctor+"next=DialogLastCreated();"))=={"shop.window","next"}
stale = "DialogControlFadeTransparency(DialogControlLastCreated(),PlayerGroupAll(),0.0,100.0);"
result = project(ctor+bind+stale+button+save+stale)["shop.window"]
assert result.count("UMSX_Fade")==1 and "DialogControlFadeTransparency" not in result
loop = "int i;"+ctor+bind+"for(i=0;i<3;i+=1){"+button+"buy[i]=DialogControlLastCreated();}"
recipe = project(loop+"DialogControlSetVisible(buy[2],PlayerGroupAll(),true);")["shop.window"]
assert "buy[i]" in recipe and "buy[2]" in recipe
assert not project(loop.replace("i<3","i<Reward()"))
assert not project(loop.replace("i+=1","i+=0"))
assert not project(loop.replace("buy[i]","buy[Reward()]"))
assert not project(loop.replace("buy[i]","i"))
assert not project(loop.replace("buy[i]","Award();buy[i]"))
print("PASS Recovery projects owned dialog factories, constant loops and explicit control bindings")

from ums_scenario.fields import dialog_projection, generate
from ums_scenario.templates import Lifecycle
src = """int gv_panel; int gv_item;
void Open() {
DialogCreate(100,50,c_anchorCenter,0,0,true);
gv_panel=DialogLastCreated();
libNtve_gf_CreateDialogItemButton(DialogLastCreated(),100,50,c_anchorCenter,0,0,StringToText(""),StringToText("Buy"),"");
gv_item=DialogControlLastCreated();
Reward();
}
"""
parent, child = dialog_projection(src)
assert child["gv_item"][0]=="gv_panel"
assert "Reward" not in child["gv_item"][1] and "DialogLastCreated()" not in child["gv_item"][1]
assert not dialog_projection(src+"void Other(){gv_item=OtherId();}")[1]
assert not dialog_projection(src+"void Events(){TriggerAddEventDialogControl(t,1,gv_item,1);}")[1]
local_width = src.replace("100,50,c_anchorCenter,0,0,String", "x,50,c_anchorCenter,0,0,String").replace("void Open() {","void Open() { int x=100;")
assert dialog_projection(local_width)[1]["gv_item"] == child["gv_item"]
assert not dialog_projection(local_width.replace("int x=100;", "int x=100; x+=1;"))[1]
adapter, report=generate(src,[],[],expanded=True,lifecycle=Lifecycle())
assert "ChildRebind" in report and "Reward" not in adapter
assert 'UMS_SaveInt(k+"Child",2)' in adapter and 'UMS_LoadInt(k+"Child")==1' in adapter
assert "DialogControlGetDialog(gv_item)!=gv_panel" in adapter
assert "DialogControlDestroy(gv_item)" in adapter
print("PASS single-writer child restoration, independent creation, legacy absence and event scope")

import quickjs
vm = quickjs.Context()
lines = [line.strip() for line in adapter.splitlines()
         if "UMSX_Child" in line or 'UMS_SaveInt(k+"Child"' in line]
assert len(lines)==3
vm.eval("""
let gv_panel=7, gv_item=4, c_invalidDialogControlId=0, k='C', presence=0, error='', enabled=true;
let id=4, created=0, saved=false, deleted=0, restored=0, parent=7, c_anchorCenter=0;
function UMS_SaveInt(key,x){presence=x;}
function UMS_LoadInt(key){return presence;}
function StringToText(x){return x;}
function DialogControlLastCreated(){return id;}
function libNtve_gf_CreateDialogItemButton(p){created++; parent=p; id++;}
function DialogControlGetDialog(c){if(c<=0)throw Error('invalid id');return parent;}
let registered=0;
function UMSL47_ForgetControl(c){if(registered===c) throw Error("not detached");}
function UMS_RegisterControl(key,c){if(key!=="C")throw Error("wrong key");registered=c;}
function DialogControlDestroy(c){if(registered===c)throw Error("stale live id");deleted++;}
function DataTableSetString(_,key,value){error=value;}
function UMSX_StockPosition47(id){if(id<=0)throw Error("missing child");}
function UMSX_Control(key,c,save){if(save)saved=enabled;else {enabled=saved;restored++;}}
""" + lines[0].replace("void ", "function ") +
        "function save(){"+lines[1]+"} function load(){"+lines[2]+"}")
assert vm.eval("load(); deleted===0 && created===0")
assert vm.eval("enabled=true;save(); enabled=false;load(); enabled && created===0")
assert vm.eval("gv_item=0;load(); gv_item===5 && created===1 && enabled")
assert vm.eval("for(let i=0;i<100;i++){load();} created===1 && deleted===0")
assert vm.eval("gv_item=0;save();registered=gv_item=6;load();deleted===1 && gv_item===0 && registered===0")
assert vm.eval("registered=gv_item=7;parent=8;load();gv_item===7 && deleted===1 && registered===7")
assert vm.eval("error='';save(); error.includes('parent mismatch') && presence===1")
assert vm.eval("error='';presence=2;let prior=restored;load(); error.includes('parent mismatch') && prior===restored")
print("PASS generated child bank roundtrip x100 with absent, recreated, foreign and legacy handles")

yielding=src.replace(";\n",";\nWait(0.0,c_timeGame);\n").replace("int gv_item;\nWait(0.0,c_timeGame);","int gv_item;")
a,b=dialog_projection(yielding)
assert "gv_item" in b and "Wait(" not in a["gv_panel"] and "Reward" not in a["gv_panel"]
assert not dialog_projection(yielding.replace("Wait(0.0","Wait(1.0"))[0]
assert not dialog_projection(yielding.replace("Wait(0.0","Wait(Duration()"))[0]
assert not dialog_projection("void Wait(fixed n,int mode){Reward();}"+yielding)[0]
print("PASS zero-tick UI projection does not copy waits or bridge dynamic delays")
