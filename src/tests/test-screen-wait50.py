"""Only restored workers may substitute the NativeLib button for LastCreated."""
import quickjs
from ums_scenario.compiler.screen_wait import bind
from ums_scenario.compiler.worker import wait_worker

body = """/* 🟢 */
libNtve_gf_DisplayScreenButton(3,StringExternal("a"),45,50,c_anchorCenter,0,-15,gt_Click);
libNtve_gf_SetScreenButtonBorderImage(3,"a","b",c_triggerImageTypeEndCap);
DialogControlFadeTransparency(DialogControlLastCreated(),PlayerGroupAll(),0.0,100.0);
Wait(0.5,c_timeGame);
DialogControlFadeTransparency(DialogControlLastCreated(),PlayerGroupAll(),0.2,0.0);
return true;
"""
source="trigger gt_Click;bool f(){"+body+"}"
patched,ok=bind(body,source)
assert ok
worker=wait_worker("gt_Go","// Actions\nif (!runActions) {return true;}\n"+body,1,source)[0]
assert "uwScreenResume=true;" in worker and worker.count("UMSW_Park(")==1
for bad in (body.replace('StringExternal("a")','Reward()'),body.replace('Image(3','Image(4'),
            body.replace('0.0,100.0','1.0,100.0'),body.replace('Wait(','Action();Wait('),
            body.replace('0.2,0.0','Speed(),0.0'),body.replace('Button(3','Button(i')):
    assert not bind(bad,source)[1]
for extra in ('void g(){DialogDestroyAll();}', 'void g(){'+body+'}', 'int PlayerGroupAll(){return 0;}'):
    assert not bind(body,source+extra)[1]
vm=quickjs.Context()
vm.eval("""
let id=-1,created=0,stale=0,events=[],error="";
const gt_Click=11,c_anchorCenter=0,c_triggerImageTypeEndCap=2,c_invalidDialogControlId=-1;
const StringExternal=s=>s,PlayerGroupAll=()=>1;
function libNtve_gf_DisplayScreenButton(n,t,w,h,a,x,y,cb){
    if(n!==3||cb!==11||t!=="a")throw Error("bad constructor");
    id=39;created++;
}
function libNtve_gf_SetScreenButtonBorderImage(){}
function libNtve_gf_ScreenButton(n){return n===3?id:-1}
function DialogControlLastCreated(){stale++;return 67}
function DialogControlFadeTransparency(c,p,t,v){events.push([c,t,v])}
function DataTableSetString(_,k,msg){error=msg}
function resume(uwScreenResume){
""" + patched.split("Wait(0.5,c_timeGame);")[1] + """
}
for(let n=0;n<100;n++)resume(true);
if(error||created!==1||stale||events.length!==101||events.some(x=>x[0]!==39))throw Error("wrong target");
resume(false);
if(stale!==1||events.at(-1)[0]!==67)throw Error("live path");
""".replace("events.at(-1)","events[events.length-1]"))
print("PASS screen button fade after 100 resumes, fresh slot, stale register and unsafe recipes")

from ums_scenario.verification.screen_wait import verify
from ums_scenario.parser.lexer import tokens,pairs
def check(text):
    stream=list(tokens(text))
    verify(stream,pairs(stream),["ScreenContinuation50\t1\tgt_Go"])
check(worker)
for bad in (worker.replace("libNtve_gf_ScreenButton(3)","DialogControlLastCreated()",1),
            worker.replace("uwScreenResume=true","uwScreenResume=false"),
            worker.replace("libNtve_gf_ScreenButton(3)","libNtve_gf_ScreenButton(4)",1)):
    try:
        check(bad)
    except ValueError:
        continue
    raise AssertionError("Damaged worker passed")
