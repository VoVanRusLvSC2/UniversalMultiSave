"""Exercise emitted preflight and restore with sparse manifest targets."""
import quickjs
from ums_scenario.compiler.static_refs import checkpoint_ref

checks=[]
save=checkpoint_ref("region","area",[2,14],True,checks,'k="ref";')
restore=checkpoint_ref("region","area",[2,14],False,[], "")
vm=quickjs.Context()
vm.eval("""
let k="ref",mask,area,slot,point,issue,reads=0;
const targets={2:{id:2},14:{id:14}};
function RegionFromId(id){return targets[id]??null}
function UMS_SaveInt(_,v){slot=v}
function UMS_LoadInt(){reads++;return slot}
function libA55E0401_gf_GuiGet(key){return key==="PrefArea" && point?"0 0":""}
function UMS_RegionState(key,id,save){
 if(key!=="refArea" || !id)throw Error("bad motion");
 if(save)point=true;
}
function DataTableSetString(_,e,s){issue=e}
function save(){point=false;"""+save+"""}
function check(){reads=0;"""+"\n".join(checks)+"""return true}
function load(){"""+restore+"""}
function expect(x){if(!x)throw Error("region target mismatch")}
for(let n=0;n<100;n++){
 for(const original of [null,targets[2],targets[14]]){
  area=original;save();area=targets[2];
  expect(check() && reads===1);load();expect(area===original);
 }
}
point=false;expect(!check() && issue==="UMS.Block");
point=true;targets[14]=null;expect(!check());
load();expect(issue==="UMS.VerifyError");
slot=4;expect(!check());
slot=0;expect(!check());
""")
print("PASS region alias x100, null, missing point, lost target, invalid index and readback")
