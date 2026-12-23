from ums_scenario.fields import generate
source="""struct gs_Squad {
    unit[3] lv_member;
};
gs_Squad[4] gv_team;
trigger gt_Private;
bool gt_Private_Func(bool testConds,bool runActions) {return true;}
void gt_Private_Init() {
    gt_Private=TriggerCreate("gt_Private_Func");
    TriggerAddEventUnitDied(gt_Private,UnitRefFromVariable("gv_team[2].lv_member[1]"));
}
void InitMap(){gt_Private_Init();}
"""
code,report=generate(source,(),(),expanded=True)
import re
import quickjs

path = "gv_team[2].lv_member[1]"
assert "Supported\ttrigger\tgt_Private" in report and path in report
assert "TriggerAddEventUnitDied(" not in code
assert "UnitRefToUnit" in code
for candidate in [
    source.replace(path, "gv_team[4].lv_member[1]"),
    source.replace(path, "gv_team[1].lv_member[3]"),
    source.replace(path, "gv_team[1].lv_member[01]"),
    source.replace(path, "gv_team[1].lv_other[1]"),
    source.replace(path, "gv_team[1].lv_member[-1]"),
    source.replace("unit[3]", "int[3]"),
    source.replace('"'+path+'"', 'name'),
    source.replace("void InitMap(){", "void InitMap(){ TriggerDestroy(gt_Private);"),
    source + "unit UnitRefToUnit(unitref ref){return null;}",
    source + "unitref UnitRefFromVariable(string name){return null;}",
    source.replace('));', ')); TriggerAddEventUnitDied(gt_Private,UnitRefFromVariable("missing"));'),
]:
    bad, review = generate(candidate, (), (), expanded=True)
    assert "Partial\ttrigger\tgt_Private" in review, review
    assert "EventLive" not in bad
print("PASS startup event unit requires typed field, checked indices, native lookup and permanent callback")

vm = quickjs.Context()
vm.eval("""
let gv_team = Array.from({length:4},()=>({lv_member:[null,null,null]}));
let gt_Private={}, bindings={}, state={}, flags={}, current={}, stale=false;
function TriggerGetFunction(){return "gt_Private_Func";}
function UnitRefFromVariable(v){
    if(v!="gv_team[2].lv_member[1]")throw Error("path");
    return v;
}
function UnitRefToUnit(v){return stale?{}:gv_team[2].lv_member[1];}
function UnitIsValid(u){return u.valid;}
function UnitIsAlive(u){return u.alive;}
function UMS_SaveUnit(k,u){bindings[k]=u?u.slot:0;}
function UMS_LoadUnit(k){return current[bindings[k]]||null;}
function UMS_SaveString(k,v){state[k]=v;}
function UMS_LoadString(k){return state[k];}
function UMS_SaveInt(k,v){state[k]=v;}
function UMS_LoadInt(k){return state[k]||0;}
function DataTableSetString(_,k,v){flags[k]=v;}
const IntToString=String;
""")
for action in ("Save","Restore"):
    fn = re.search(r"^void UMS_Auto"+action+r"\(\) \{.*?^\}\n(?=//|\Z)",code,re.M|re.S)[0]
    vm.eval(re.sub(r"\b(int|string) (\w+);",r"let \2;",fn.replace("void ","function ",1)))
vm.eval("""
let row=gv_team[2].lv_member;
for(let n=0;n<100;n++){
    current[7]=row[1]={valid:true,alive:true,slot:7};
    flags={};stale=false;
    UMS_AutoSave();
    current[7]={valid:true,alive:true,slot:7};
    UMS_AutoRestore();
    if(row[1]!==current[7]||Object.keys(flags).length)throw Error("fresh");
    stale=true;UMS_AutoRestore();
    if(!flags["UMS.VerifyError"])throw Error("stale");
    flags={};UMS_AutoSave();
    if(!flags["UMS.Block"])throw Error("bad capture");
    stale=false;flags={};delete current[7];UMS_AutoRestore();
    if(!flags["UMS.VerifyError"])throw Error("missing");
    flags={};row[1]=null;UMS_AutoSave();
    row[1]={valid:true,alive:true};UMS_AutoRestore();
    if(row[1]!==null||Object.keys(flags).length)throw Error("null");
    delete state[Object.keys(state).find(k=>k.endsWith("EventLive"))];
    UMS_AutoRestore();
    if(!flags["UMS.VerifyError"])throw Error("missing marker");
}
""")
print("PASS generated event unit binding x100, fresh handles, absent, stale, null and missing state")

import sys
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from check_unit_events import verify

assert verify(source+code,report)==(1,1)
for broken in (
    source.replace(path,"gv_team[0].lv_member[1]")+code,
    source+code.replace("UnitRefToUnit(","Broken(",1),
    source+code.replace("EventLive","Missing",1),
    source+code+code,
    source+source+code,
    source.replace("TriggerAddEventUnitDied","TriggerAddEventUnitCreated")+code,
):
    try:
        verify(broken,report)
    except ValueError:
        continue
    raise AssertionError("Mismatched event accepted")
print("PASS packed subscription checker rejects replaced registration, missing readback, wrong key and duplicate pass")

from tempfile import TemporaryDirectory
from check_unit_events import game_source
with TemporaryDirectory() as folder:
    root = Path(folder)
    (root/"Base.SC2Data").mkdir()
    (root/"Base.SC2Data/UMSMapSource.galaxy").write_text(source,encoding="utf-8")
    main=root/"MapScript.galaxy"
    main.write_text('include "UMSMapSource"\n'+code,encoding="utf-8")
    assert verify(game_source(root),report)==(1,1)
    main.write_text('// include "UMSMapSource"\n'+code,encoding="utf-8")
    try:
        verify(game_source(root),report)
    except ValueError:
        pass
    else:
        raise AssertionError("Unreferenced source counted as active")
print("PASS packed source wrapper checks include tokens and ignores unreferenced scripts")
