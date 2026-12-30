"""A cached NativeLib button must not outlive an earlier checkpoint."""
import re
from collections import Counter

import quickjs

import xml.etree.ElementTree as ET
from ums_scenario.waits import expand_waits
from ums_scenario.frontend.recovery_ast import permanent_triggers
source="""trigger gt_Click;
trigger gt_Go;
bool gt_Click_Func(bool testConds,bool runActions) {
    return true;
}
bool gt_Go_Func(bool testConds,bool runActions) {
    // Actions
    if (!runActions) {return true;}
    Wait(4.0,c_timeGame);
    libNtve_gf_DisplayScreenButton(3,StringExternal("a"),45,50,c_anchorCenter,0,-15,gt_Click);
    libNtve_gf_SetScreenButtonBorderImage(3,"a","b",c_triggerImageTypeEndCap);
    DialogControlFadeTransparency(DialogControlLastCreated(),PlayerGroupAll(),0.0,100.0);
    Wait(0.5,c_timeGame);
    DialogControlFadeTransparency(DialogControlLastCreated(),PlayerGroupAll(),0.2,0.0);
    return true;
}
void gt_Click_Init(){gt_Click=TriggerCreate("gt_Click_Func");}
void gt_Go_Init(){gt_Go=TriggerCreate("gt_Go_Func");}
void InitTriggers(){gt_Click_Init();gt_Go_Init();}
void InitMap(){InitTriggers();}
"""
slots=set()
base,runtime,report=expand_waits(ET.fromstring('<T><Root><Item Type="Trigger" Id="A"/><Item Type="Trigger" Id="B"/></Root><Element Type="Trigger" Id="A"/><Element Type="Trigger" Id="B"/></T>'),source,screen_callbacks=slots)
from ums_scenario.verification.screen_wait import verify
from ums_scenario.parser.lexer import tokens,pairs
def check(text,rows=report.splitlines()):
    stream=list(tokens(text))
    verify(stream,pairs(stream),rows)
check(runtime)

def packed_check(text, rows):
    stream = list(tokens(text))
    verify(stream, pairs(stream), rows, packed=True)

binding = """
void registerSlot() {
    UMS_RegisterTrigger(k,gt_Click);
    if (TriggerGetFunction(gt_Click)!="gt_Click_Func") {return;}
    if (TriggerGetFunction(gt_Click)!="gt_Click_Func") {return;}
}
"""
evidence = report.splitlines() + ["Supported\ttrigger\tgt_Click\tstartup"]
package = source + binding + runtime
packed_check(package, evidence)
for damaged, records in (
    (package.replace("UMS_RegisterTrigger", "Other"), evidence),
    (package.replace("TriggerGetFunction", "Other", 1), evidence),
    (package.replace("gt_Click=TriggerCreate", "other=TriggerCreate"), evidence),
    (package, evidence[:-1]),
    (package, [r for r in evidence if not r.startswith("ScreenSlot50")]),
):
    try:
        packed_check(damaged, records)
    except ValueError:
        continue
    raise AssertionError("Damaged callback registration accepted")
from ums_scenario.presentation import observe_actions

assert slots=={"gt_Click"}
assert "gt_Click" not in permanent_triggers(source)
assert permanent_triggers(source,screen_callbacks=slots)["gt_Click"]==["gt_Click_Func",[]]
assert not permanent_triggers(source+"void Drop(){TriggerDestroy(gt_Click);}",screen_callbacks=slots).get("gt_Click")
packed = observe_actions(runtime,{},Counter(),{})
check(packed)
for a,b in (("UMSW_Screen50(0)", "UMSW_Screen50(2)"),
            ("UMSW_Screen50(1)", "UMSW_Screen50(0)"),
            ("UMSW_Screen50(2)", "UMSW_Screen50(1)"),
            ("uwScreenResume=uwEpoch>0", "uwScreenResume=false"),
            ("HideScreenButton(false,3)", "HideScreenButton(false,1)"),
            ("gt_Click);", "gt_Other);"),
            ("UMSX_FadeIO(", "Ignore(")):
    assert a in packed
    try:
        check(packed.replace(a,b,1))
    except ValueError:
        continue
    raise AssertionError(a)

from ums_scenario.compiler.screen_wait import bind
actions=source.split("// Actions")[1].split("\n}")[0]
for bad in ("TriggerDestroy(gt_Click);", "libNtve_gf_HideScreenButton(false,3);",
            "Pass(libNtve_gf_ScreenButton(3));", "DialogControlDestroy(EventDialogControl());"):
    plans={}
    bind(actions,source+"void Other(){"+bad+"}",plans,2)
    assert not plans, bad

# Execute the emitted slot helper against a NativeLib stub that reuses its
# cached handle and leaves the implicit cursor at an unrelated control.
program=runtime.split("bool uwScreenPublished50;")[1].split("\n}")[0]+"\n}"
program=program.replace("bool UMSW_Screen50(int mode)", "function UMSW_Screen50(mode)")
program=re.sub(r"(?m)^(    )(int|string) ",r"\1let ",program)
vm=quickjs.Context()
vm.eval("""
let bank={}, fade={}, writes=0, shown=false, id=-1, callback=null;
let gt_Click=123, uwScreenPublished50=false, error="";
const c_anchorCenter=0, c_triggerImageTypeEndCap=2, c_maxPlayers=3;
const c_triggerControlTypeButton=8, c_playerTypeUser=1, c_playerStatusActive=1;
const StringExternal=x=>x, IntToString=String;
const UMS_LoadInt=k=>bank[k]||0, UMS_SaveInt=(k,v)=>bank[k]=v;
const PlayerType=p=>1,PlayerStatus=p=>1, PlayerGroupSingle=p=>p;
const UMS_GetMappedPlayer=p=>3-p;
function libNtve_gf_ScreenButton(slot){return slot===3?id:-1}
function libNtve_gf_ScreenButtonDialog(slot){return slot===3?19:0}
function libNtve_gf_DisplayScreenButton(slot,label,w,h,anchor,x,y,cb){
    if(slot!==3||label!=="a"||cb!==gt_Click)throw Error("wrong recipe");
    if(id===-1) id=42;
    callback=cb;shown=true;writes++;
}
function libNtve_gf_HideScreenButton(v,slot){shown=v;writes++}
function libNtve_gf_SetScreenButtonBorderImage(){}
const DialogControlGetType=i=>i===id?8:0,DialogControlGetDialog=i=>i===id?19:0;
const DataTableSetString=(g,k,v)=>{error=v};
const DataTableValueExists=()=>true;
const UMS_LoadBool=k=>!!bank[k];
const UMSX_FadePayload=(key,running)=>Boolean(bank[key+"F"])===(bank[key]!==undefined);
function UMSX_FadeIO(key,k,i,p,save) {
    if(save){bank[key+"F"]=true;bank[key]=fade[p];}else fade[p]=bank[key];
}
"""+program+"""
const run=UMSW_Screen50;
if(!run(1))throw Error("initial");
const empty={...bank};
id=27;shown=true;uwScreenPublished50=true;fade={1:0,2:100};
if(!run(1))throw Error("save");
const full={...bank};
for(let i=0;i<100;i++){
    bank={...empty};
    if(!run(0)||!run(2)||shown||uwScreenPublished50)throw Error("hidden");
    bank={};if(!run(1)||bank["UW.Screen50.state"]!==1)throw Error("cached future handle");
    bank={...full};gt_Click=900+i;fade={};if(i%2===0)id=-1;
    if(!run(0)||!run(2)||!shown||!uwScreenPublished50||callback!==gt_Click||
       fade[1]!==100||fade[2]!==0)throw Error("restore");
}
if(error)throw Error(error);
bank={...full};delete bank["UW.Screen50.1"];delete bank["UW.Screen50.1F"];
if(run(0))throw Error("accepted missing marker and target");
const before=writes;
for(const field of ["slot","seal","state","seats","fades","1","2","2F"]){
    bank={...full};delete bank["UW.Screen50."+field];
    if(run(0)||writes!==before)throw Error("accepted damaged "+field);
}
""")
print("PASS screen button lifecycle, stale handle, current callback, swapped seats and corruption x100")

# A failed final dispatch must not leave the map claiming a screen callback.
from unittest.mock import patch
from ums_scenario.native import core

pending = {"existing"}
original_runtime = core.frame_runtime
routes = {"known": ("Existing", None)}


def duplicate_worker(ast, workers, fields):
    assert fields["finalize"] and any(slot[4] for group in fields["receipts"] for slot in group.slots())
    assert not workers
    owner = fields["bodies"][0].handles()[0][0]
    extra = f"bool UMSW_Run{owner}() {{ return true; }}"
    return original_runtime(ast, workers, dict(fields, callbacks=[*fields["callbacks"], extra]))


def bad_receipt(mode):
    def reject(ast, workers, fields):
        if mode == "duplicates":
            return original_runtime(ast, workers, dict(fields, receipts=fields["receipts"] * 2))
        if mode == "missing":
            return original_runtime(ast, [], dict(fields, bodies=[]))
        group, = fields["bodies"]
        workers, children = group.take()
        assert not children
        try:
            group.take()
        except ValueError as exc:
            assert "already consumed" in str(exc)
        else:
            raise AssertionError("frame bodies consumed twice")
        fields = dict(fields, bodies=[])
        owner, handle, body, steps, widths = workers[0]
        if mode == "handle":
            handle += "_other"
        else:
            widths = [*widths, ("int", 999)]
        return original_runtime(ast, [(owner, handle, body, steps, widths), *workers[1:]], fields)
    return reject


for replacement, expected in [
    (duplicate_worker, "duplicate wait worker"),
    (bad_receipt("duplicates"), "stale or duplicate worker receipt"),
    (bad_receipt("missing"), "missing worker for receipt"),
    (bad_receipt("handle"), "stale or duplicate worker receipt"),
    (bad_receipt("width"), "stale or duplicate worker receipt"),
]:
    staged = {}
    with patch.object(core, "frame_runtime", side_effect=replacement):
        try:
            expand_waits(ET.fromstring('<T><Root><Item Type="Trigger" Id="A"/><Item Type="Trigger" Id="B"/></Root>'
                                      '<Element Type="Trigger" Id="A"/><Element Type="Trigger" Id="B"/></T>'),
                         source, screen_callbacks=pending, worker_triggers=routes, staged_bindings=staged)
        except ValueError as exc:
            assert expected in str(exc), exc
        else:
            raise AssertionError("dispatch unexpectedly passed")
    assert pending == {"existing"} and not staged
    assert routes == {"known": ("Existing", None)}
print("PASS native final dispatch rejects duplicate worker, missing or stale receipt before publishing UI evidence")
