"""Exercise generated overlay IO with interleaved handlers and reused handles."""
from ums_scenario.compiler.overlay import emit_overlays, lower_overlay
from ums_scenario.templates import galaxy
from widget_vm48 import widget_vm, install

identity = galaxy("WidgetIdentity")
declarations = "int i; int x; int[5] lights;"
actions = """
DialogCreate(500, 300, c_anchorCenter, 0, 0, false);
DialogSetImageVisible(DialogLastCreated(), false);
DialogSetVisible(DialogLastCreated(), PlayerGroupAll(), true);
x -= 5;
Wait(1.0, c_timeGame);
while ((i > 0)) {
    libNtve_gf_CreateDialogItemImage(DialogLastCreated(), 60, 32, c_anchorCenter, x, 0, StringToText(""), "glow@t.dds", c_triggerImageTypeNormal, true, Color(1,2,3), c_triggerBlendModeNormal);
    lights[i] = DialogControlLastCreated();
    i -= 1;
    x -= 30;
}
i = 1;
if (lights[i] != c_invalidDialogControlId) {
    DialogControlFadeTransparency(lights[i], PlayerGroupAll(), 1.0, 95.0);
}
Wait(2.0, c_timeGame);
return true;
"""
edited, _, plan = lower_overlay(actions, declarations, 7, identity)
assert plan and "lights[" not in edited and "LastCreated" not in edited
assert "UMSW48_NewOverlay(7)" in edited
for unsafe in (actions+"Pass(lights[i]);", actions+"lights[1]=0;",
               actions.replace("x, 0,", "RandomInt(0,5), 0,"),
               actions.replace("i -= 1", "i -= 2"), "Wait(1.0,c_timeGame);"+actions,
               actions.replace("glow@t.dds\"", 'glow@t.dds" + dyn'),
               actions.replace("Wait(1.0", "Other(); Wait(1.0")):
    assert lower_overlay(unsafe, declarations, 7, identity)==(unsafe, declarations, None)
assert not lower_overlay(actions, declarations, 7, "")[2]
assert not lower_overlay(actions, declarations, 7, identity, "lights[1]=other;")[2]
assert lower_overlay(actions, declarations, 7, identity, "lights[1]=c_invalidDialogControlId;")[2]
code = emit_overlays({7:(plan,"int1")})
assert "glow@t.dds" in code
vm = widget_vm("int umsl47DialogEpoch;\nbool UMSL47_DialogSurface")
install(vm, identity)
install(vm, code.replace("string UMSW48_Key", "void UMSW48_Key"))
install(vm, "void draw(int uwOverlay48,int i,int x){"+edited[edited.index("while"):edited.index("Wait(2.0")]+"}")
vm.eval("""
const c_invalidDialogControlId=0,libA55E0401_gv_ums_src=0,libA55E0401_gv_ums_sec=0;
const PlayerGroupAll=()=>1, DialogSetVisible=()=>{}, DialogSetImageVisible=()=>{};
const UMSX_BankKeyExists=(_,s,k)=>bank.has(k.slice(1));
let coords=new Map(), alpha=new Map();
function UMSX_libNtve_gf_CreateDialogItemImage(parent,w,h,a,x){
 let id=libNtve_gf_CreateDialogItemImage(parent); coords.set(id,x); return id;
}
function DialogControlFadeTransparency(id,p,t,v){alpha.set(id,v)}
function UMSX_Control(k,id,save){
 if(!pictures.has(id))throw Error("stale");
 if(save)bank.set(k+"fade",alpha.get(id));else alpha.set(id,bank.get(k+"fade"));
}
function check(v){if(!v)throw Error("overlay regression")}
let a=UMSW48_NewOverlay(7), b=UMSW48_NewOverlay(7), unrelated=DialogCreate();
draw(b,2,30);
check(UMSW48_SaveOverlays() && UMSW48_CheckOverlays());
bank.set("ref",b);
check(UMSW48_ValidOverlayRef("ref",7) && !UMSW48_ValidOverlayRef("ref",8));
check(!UMSW48_ValidOverlayRef("missing",7));
bank.delete("OV48_2_1x");
check(!UMSW48_CheckOverlays());
bank.set("OV48_2_1x",0);
check(UMSW48_CheckOverlays());
for(let r=0;r<100;r++){
 draw(a,3,-4);
 const future=UMSW48_NewOverlay(7);
 draw(future,1,1);
 const old=UMSW48_OverlayItem(b,1);
 const recycled=UMSW48_Panel(UMSW48_Key(future));
 UMSL47_DialogDestroy(recycled);
 engine.add(recycled);UMSL47_RegisterDialog(recycled);
 check(UMSW48_LoadOverlays());
 check(engine.has(recycled) && engine.has(unrelated));
 check(!pictures.has(old) && pictures.size===2);
 check(UMSW48_OverlayItem(a,1)===0);
 const current=UMSW48_OverlayItem(b,1);
 check(alpha.get(current)===95 && coords.get(current)===0);
 check(pictures.get(current)===UMSW48_Panel(UMSW48_Key(b)));
 check(coords.get(UMSW48_OverlayItem(b,2))===30);
}
draw(a,3,-4);
check(coords.get(UMSW48_OverlayItem(a,1))===-64);
check(UMSW48_OverlayItem(a,1)!==UMSW48_OverlayItem(b,1));
UMSL47_DialogControlDestroy(UMSW48_OverlayItem(a,1));
check(!UMSW48_SaveOverlays());
""")
print("PASS wait overlay identity, reverse resume, safe release, missing records and 100 reloads")

from ums_scenario.compiler.frames import frame_io
from ums_scenario.waits import wait_worker
from ums_scenario.verification.widget_factory import verify_overlays
from ums_scenario.parser.lexer import tokens, pairs

plans = {}
body = "int i;\nint x;\nint[5] lights;\n// Actions\nif (!runActions) {return true;}\n"+actions
worker, steps, counts = wait_worker("gt_Glow", body, 1, identity, overlays=plans)
assert 1 in plans and steps==2
runtime = frame_io({1:("gt_Glow", worker, steps, counts)}, 0, overlays=plans)
rows = ["Overlay48\t1\t"+plans[1][1]]
stream = list(tokens(runtime))
assert verify_overlays(stream, pairs(stream), rows)==1
for source in (runtime.replace("UMSW48_NewOverlay(1)", "UMSW48_NewOverlay(2)"),
               runtime.replace("UMSX_Control(row,id,false)", "UMSX_Control(row,id,true)")):
    stream = list(tokens(source))
    try:
        verify_overlays(stream, pairs(stream), rows)
    except ValueError:
        continue
    raise AssertionError("altered wait overlay passed validation")
print("PASS overlay frame generation and packed transfer integrity")

# Execute the actual fade journal against a deterministic clock. UMSX_Control
# is reduced to its one-seat fade path so we can inspect native calls directly.
from pathlib import Path
import re
registry = Path("mod/tracked/Registry.galaxy").read_text("utf8")
start = registry.index("fixed UMSX_FadeValue")
end = registry.index("\n}", registry.index("void UMSX_FadeIO")) + 2
fade = re.sub(r"\b(fixed|playergroup) ", "int ", registry[start:end])
install(vm, fade)
vm.eval("""
let clock=10,uxHeld=false,uxReplayed=0,uxSkipped=0,c_maxPlayers=2,commands=[];
const DataTableGetFixed=DataTableGetInt,DataTableSetFixed=DataTableSetInt;
const UMS_SaveReal=(k,v)=>bank.set("real"+k,v),UMS_LoadReal=k=>bank.get("real"+k)||0;
const PlayerGroupSingle=p=>p, PlayerGroupHasPlayer=()=>true, GameGetMissionTime=()=>clock;
DialogControlFadeTransparency=(id,pg,time,target)=>commands.push([id,time,target]);
UMSX_Control=(k,id,save)=>UMSX_FadeIO(k,"UMS.fade."+id+".1",id,1,save);
check(UMSW48_LoadOverlays());
const active=UMSW48_OverlayItem(b,1);
UMSX_Fade(active,1,4,80);
clock+=1;
uxHeld=true;
UMSW48_PauseOverlays(false,true);
check(JSON.stringify(commands.pop())===JSON.stringify([active,0,20]));
check(UMSW48_SaveOverlays());
clock+=30;
check(UMSW48_LoadOverlays());
const updated=UMSW48_OverlayItem(b,1);
check(updated!==active && JSON.stringify(commands.pop())===JSON.stringify([updated,0,20]));
uxHeld=false;
UMSW48_ResumeOverlays(false,true);
check(JSON.stringify(commands.pop())===JSON.stringify([updated,3,80]));
clock+=3;
check(UMSX_FadeValue("UMS.fade."+updated+".1")===80);
""")
print("PASS overlay freeze and thaw restore current transparency and remaining time")

from ums_scenario.compiler.overlay import prepare_ui
report = []
image = "libNtve_gf_CreateDialogItemImage(DialogLastCreated());"
prepare_ui({
    1: ("", "void A(){"+image+"UMSW_Park();}"),
    2: ("", "void B(){UMSW_Park();DialogCreate();"+image+"}"),
    3: ("", "void C(){UMSW_Park();"+image+"}"),
}, {}, {}, report)
assert len(report)==1 and report[0].startswith("OverlayReview48\t3\t")

# Re-run the review on instrumented calls as found in the packed script.
wrapped = "UMSX_libNtve_gf_CreateDialogItemImage"
history = []
prepare_ui({
    4: ("", "void D(){UMSW_Park();"+wrapped+"(DialogLastCreated());}"),
    5: ("", "void E(){UMSW_Park();"+wrapped+"(UMSL47_DialogLastCreated ( ));}"),
    6: ("", "void F(){UMSW_Park();"+wrapped+"(Other(DialogLastCreated()));}"),
    7: ("", "void G(){UMSW_Park();Foreign_"+wrapped+"(DialogLastCreated());}"),
}, {}, {}, history)
assert [row.split("\t")[1] for row in history] == ["4", "5"], history
