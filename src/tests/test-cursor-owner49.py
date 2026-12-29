"""Persist the witnessed parent, including empty slots and fresh engine IDs."""
import quickjs
from ums_scenario.templates import galaxy
from widget_vm48 import install

vm=quickjs.Context()
install(vm,galaxy("CursorOwner49"))
vm.eval("""
let bank=new Map(), owners=new Map(), errors=[], valid=true;
const UMS_LoadString=k=>bank.get(k)||"",UMS_LoadInt=k=>bank.get(k)||0;
const UMS_LoadBool=k=>bank.get(k)===true,UMS_SaveString=(k,v)=>bank.set(k,v);
const DataTableSetString=(_,k,v)=>errors.push([k,v]);
function UMSF49_WindowRecord(k){return valid&&k==="host"}
function DialogControlGetDialog(id){
 if(!owners.has(id))throw Error("Getter on missing control");
 return owners.get(id);
}
function expect(x){if(!x)throw Error("unexpected cursor state")}
for(let n=1;n<=100;n++){
 const key="button_"+n,old=n+100,live=n+500;
 owners.clear();owners.set(old,7);
 bank.set(key+"Raw48",4);bank.set("hostLive",true);
 const run=(id,parent,phase)=>UMSF49_CursorOwner(key,"host",id,parent,phase);
 expect(!run(old,8,0));expect(run(old,7,0));
 owners.clear();
 const saved=bank.get(key+"Owner49");
 expect(run(0,0,1));
 valid=false;expect(!run(0,0,1));valid=true;
 bank.set(key+"Owner49","other:host");expect(!run(0,0,1));
 bank.set(key+"Owner49",key+":other");expect(!run(0,0,1));
 bank.set(key+"Owner49",saved);
 bank.set("hostLive",false);expect(!run(0,0,1));bank.set("hostLive",true);
 owners.set(live,12);expect(run(live,12,2));expect(!run(live,13,2));
 expect(errors.pop()[0]==="UMS.VerifyError");
 bank.set(key+"Raw48",1);expect(!run(0,0,1));
 expect(run(0,0,0)&&run(0,0,1)&&run(0,0,2));expect(!run(live,12,2));
}
""")
print("PASS cursor ownership x100, swapped keys, alternate sessions and vacant controls")

from ums_scenario.verification.cursor_owner import verify
from ums_scenario.presentation import binding_key
from ums_scenario.parser.lexer import tokens,pairs

child="gv_button[i0]"
host="gv_panel"
rows=[f"BuilderControl49\tControl\t{child}\t{host}\tButton\tRaw48\tconstructor",
      f"CursorOwner49\tControl\t{child}\t{host}"]
script=galaxy("CursorOwner49")
for phase,name in enumerate(("UMS_AutoSave","UMS_AutoCheckFields","UMSX_Prepare")):
    args="0,0" if phase==1 else f"{child},{host}"
    stop="return;" if phase==0 else "return false;"
    script+=f'void {name}() {{ k="{binding_key(child,"Control")}"+"_"+IntToString(i0);'
    script+=f'if (!UMSF49_CursorOwner(k,"{binding_key(host,"Dialog")}",{args},{phase})) {{ {stop} }} }}'

def check(source):
    stream=list(tokens(source))
    verify([x.text for x in stream],pairs(stream),rows,{child:host})

check(script)
for a,b in (("i0","i1"),("gv_panel,2","gv_other,2"),("0,0,1","0,0,0"),
            ('if (!UMSF49_CursorOwner', 'k=Other(); if (!UMSF49_CursorOwner'),
            ("==parent","!=parent"),("return false; } }","return true; } }")):
    assert a in script
    try:
        check(script.replace(a,b))
    except ValueError:
        continue
    raise AssertionError(a)
print("PASS packed cursor address, parent, phase, helper and failure gate")
