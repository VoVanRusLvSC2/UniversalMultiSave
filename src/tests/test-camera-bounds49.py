"""Per-player camera capture, dynamic arguments, rollback and remapping."""
import re
import quickjs
from ums_scenario.compiler.camera_bounds import observe
from ums_scenario.frontend.recovery_ast import verify_worker
from ums_scenario.templates import galaxy
from ums_scenario.analysis.globals import ScriptState
from ums_scenario.fields import generate

head='include "TriggerLibs/NativeLib"\n'
source=head+'''// CameraSetBounds(Foo(),Bar(),true);
void Show(){CameraSetBounds(Group(), Calculate(), true);}
'''
worker='void W(){CameraSetBounds(Group(),Current(),false);}'
files={'local':'void L(){CameraSetBounds(Group(),Origin(),true);}'}
code,runtime,count=observe(source,worker,files)
assert count==3
assert code.count('Calculate()')==1 and '// CameraSetBounds(' in code
assert 'UMS49_CameraSetBounds' in runtime and 'UMS49_CameraSetBounds' in files['local']
adapter,report=generate(source,[],[],expanded=True,scripts=ScriptState(camera_sites=count))
assert 'CameraBounds49\t3' in report and 'if (!UMS49_CameraIO(false))' in adapter
verify_worker(code+runtime+adapter)
for bad in ['void CameraSetBounds(playergroup g,region r,bool b){}','void Broken({CameraSetBounds()','int ums49CameraLow;']:
    extra={'a':worker,'b':bad}
    assert observe(source,worker,extra)==(source,worker,0)
    assert extra['a']==worker
vm=quickjs.Context()
body=galaxy("CameraBounds49")+"\n"+galaxy("CameraCheckpoint49")
body=re.sub(r'^(?:point|int)\[c_maxPlayers\] (\w+);',r'let \1=Array(c_maxPlayers).fill(0);',body,flags=re.M)
body=re.sub(r'^(?:void|bool) (\w+)\(([^)]*)\)',lambda m:'function '+m[1]+'('+re.sub(r'\b(?:point|bool|playergroup|region) ','',m[2])+')',body,flags=re.M)
body=re.sub(r'^(\s+)(?:int|point|string) ',r'\1let ',body,flags=re.M)
vm.eval("""
const c_maxPlayers=4,Point=(x,y)=>[x,y],PointGetX=a=>a[0],PointGetY=a=>a[1];
const RegionRect=(a,b,c,d)=>[[a,b],[c,d]],RegionEntireMap=()=>RegionRect(0,0,500,500);
const RegionGetBoundsMin=r=>r[0],RegionGetBoundsMax=r=>r[1];
const PlayerGroupSingle=p=>[p],PlayerGroupHasPlayer=(g,p)=>g.includes(p);
let bank={},actual={},errors={},map=[0,1,2,3],writes=0;
const IntToString=String,UMS_GetMappedPlayer=p=>map[p];
function CameraSetBounds(group,r,b){writes++;for(let p of group)actual[p]=[...r[0],...r[1],b]}
function UMS_SaveInt(k,v){bank[k]=v}
const UMS_SavePoint=UMS_SaveInt,UMS_LoadInt=k=>bank[k]||0,UMS_LoadPoint=k=>bank[k]||null;
function DataTableSetString(_,k,v){errors[k]=v}
"""+body)
vm.eval("""
let box=RegionRect(-1,0,50,60);
UMS49_CameraSetBounds([1,2],box,true);
box[1][0]=200;
UMS49_CameraSetBounds([2],RegionRect(0,0,10,10),false);
if(!UMS49_CameraIO(true))throw Error('save');
map=[0,2,1,3];
for(let i=0;i<100;i++){
    UMS49_CameraSetBounds([1,2,3],RegionEntireMap(),false);
    if(!UMS49_CameraRestore(false,true))throw Error('restore');
    if(actual[2].join()!=='-1,0,50,60,true'||actual[1].join()!=='0,0,10,10,false')throw Error('seat');
    if(!errors['UMS.FieldReport']||ums49CameraMode[3]!==0)throw Error('estimate');
}
const before=writes;
delete bank.CamBox492H;
if(UMS49_CameraRestore(false,true)||before!==writes)throw Error('partial write');
""")
print("PASS observed camera bounds, per-seat flags, changed region, remap, rollback x100 and damaged record")

from ums_scenario.verification.camera_bounds import verify
from ums_scenario.parser.lexer import tokens,pairs
from ums_scenario.templates import Lifecycle
life=Lifecycle()
life.capture.append('if (!UMS49_CameraIO(true)) { DataTableSetString(true,"UMS.Block","Invalid camera bounds"); return false; }')
life.bind(18,"UMS49_CameraRestore")
adapter,report=generate(source,[],[],expanded=True,scripts=ScriptState(camera_sites=count),lifecycle=life)
packed=code+runtime+files["local"]+life.render(adapter)
def audit(text):
    stream=list(tokens(text))
    verify(stream,pairs(stream),report.splitlines())
audit(packed)
stream=list(tokens(packed))
links=pairs(stream)
stage=["CameraStage49\t3\tPer-player checkpoint"]
verify(stream,links,stage)
verify(stream,links,stage+report.splitlines())
for rows in ([],stage*2,["CameraStage49\t2"],stage+["CameraBounds49\t2"]):
    try:
        verify(stream,links,rows)
    except ValueError:
        continue
    raise AssertionError(rows)
audit(packed.replace("void UMS49_CameraSetBounds", "int[17] sceneIds;\nvoid UMS49_CameraSetBounds"))
for token in ("UMS49_CameraSetBounds(Group(),Current()", "UMS49_CameraIO(true)", "mode==3", "UMSX_Bind(18,", "UMS49_CameraIO(false)"):
    try:
        audit(packed.replace(token,"Missing"))
    except (ValueError,KeyError):
        continue
    raise AssertionError(token)
print("PASS camera capture, preflight, restore phase and observer count in packed assets")
