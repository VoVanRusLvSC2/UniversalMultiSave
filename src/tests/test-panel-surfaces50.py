"""Panel surfaces must recover script-visible state without XML property getters."""
import re
import sys
import tempfile
from pathlib import Path
import quickjs
from widget_vm48 import install
from ums_scenario.fields import generate
from ums_scenario.parser.lexer import tokens, pairs
from ums_scenario.templates import galaxy
from ums_scenario.presentation import index_table_names
from ums_scenario.analysis.globals import ScriptState

sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from check_dialog_routes import verify_stock_panels


def verify(code, report):
    stream = list(tokens(code))
    return verify_stock_panels(stream, pairs(stream), report.splitlines())


source = """
struct Overlay {int lv_panel;};
Overlay gv_notice;
int gv_fog;
trigger gt_hook;
trigger gt_start;
void InitGlobals() {
    gv_notice.lv_panel=c_invalidDialogControlId;
    gv_fog=DialogControlHookupStandard(c_triggerControlTypePanel,"HUD/Weather");
}
bool Activate(bool test,bool run) {
    if(!run){return true;}
    DialogControlHookupStandard(c_triggerControlTypePanel,"$Warning");
    gv_notice.lv_panel=DialogControlLastCreated();
    DialogControlFadeTransparency(DialogControlLastCreated(),PlayerGroupAll(),0.0,100.0);
    DialogControlSetVisible(DialogControlLastCreated(),PlayerGroupAll(),true);
    DialogControlSetPosition(DialogControlLastCreated(),PlayerGroupAll(),c_anchorTop,40,60);
    return true;
}
bool Boot(bool test,bool run) {
    if(!run){return true;}
    TriggerExecute(gt_hook,true,false);
    return true;
}
void Register(){
    gt_hook=TriggerCreate("Activate");
    gt_start=TriggerCreate("Boot");
    TriggerAddEventMapInit(gt_start);
}
void InitMap(){InitGlobals();Register();}
void Update(int p) {
    DialogControlSetVisible(gv_fog,PlayerGroupSingle(p),false);
    DialogControlSetVisible(gv_notice.lv_panel,PlayerGroupAll(),false);
    DialogControlFadeTransparency(gv_notice.lv_panel,PlayerGroupSingle(p),0.5,50.0);
}
"""
layout = """<Desc>
<Frame type="Frame" name="GameUI/HUD" file="GameUI">
    <Frame type="Frame" name="Weather"><Visible val="False"/></Frame>
</Frame>
</Desc>"""
def build(src=source, xml=layout, excluded=()):
    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp)/"Base.SC2Data/UI/Layout"
        path.mkdir(parents=True)
        (path/"DescIndex.SC2Layout").write_text('<Desc><Include path="UI/Layout/My.SC2Layout"/></Desc>')
        (path/"My.SC2Layout").write_text(xml)
        state = ScriptState()
        state.include_names.update(excluded)
        return generate(src, [], [], expanded=True, scripts=state, data_folder=Path(tmp))

code, report = build()

route = "PanelSurface50\tControl\t"
assert route + 'gv_notice.lv_panel\t"$Warning"\t-1' in report
assert route + 'gv_fog\t"HUD/Weather"\t0' in report
assert verify(code, report) == verify(index_table_names(code), report) == 1
visible, visible_report = build(xml=layout.replace("False","True"))
assert route + 'gv_fog\t"HUD/Weather"\t1' in visible_report
assert verify(visible, visible_report) == 1
for xml in (layout.replace("False","{Binding}"), layout.replace("<Visible",'<Visible val="True"/><Visible'),
            layout.replace('name="Weather"', 'name="Weather" template="Foreign/Other"'),
            layout.replace("</Desc>",'<Include path="Unknown.SC2Layout"/></Desc>'),
            layout.replace("HUD","Elsewhere"),"<bad"):
    assert route+"gv_fog" not in build(xml=xml)[1]
for bad in (
    source.replace("0.0,100.0","0.5,100.0"),
    source.replace("TriggerExecute(gt_hook", "if (test) TriggerExecute(gt_hook"),
    source.replace("TriggerExecute(gt_hook", "Wait(1.0, c_timeGame);TriggerExecute(gt_hook"),
    source.replace("DialogControlHookupStandard(c_triggerControlTypePanel,\"$Warning", "return true; DialogControlHookupStandard(c_triggerControlTypePanel,\"$Warning"),
    source.replace("Register();","Register();Register();"),
    source.replace("TriggerExecute(gt_hook,true,false);",""),
    source.replace("c_anchorTop,40","c_anchorTop,Mutable()"),
    source.replace("gv_notice.lv_panel=Dialog","gv_notice.lv_panel=Other"),
    source.replace("gv_notice.lv_panel=DialogControlLastCreated();",
                   "gv_notice.lv_panel=DialogControlLastCreated();Leak(DialogControlLastCreated());"),
    source+'void Also(){Later(gv_notice);}',
    source+'void Other(){TriggerExecute(gt_hook,true,false);}',
    source+'void Remove(){DialogControlDestroy(gv_notice.lv_panel);}',
    source+'void Other(){DialogControlHookupStandard(c_triggerControlTypePanel,"$warning");}',
    source+'void Clear(){DialogControlDestroyAll(0);}',
):
    assert route+"gv_notice" not in build(src=bad)[1],bad
for name in ("gv_notice","DialogControlSetVisible","Activate","TriggerExecute"):
    assert route+"gv_notice" not in build(excluded=[name])[1],name

def reject(script, rows):
    try:
        verify(script, rows)
    except ValueError:
        return
    raise AssertionError("corrupt panel transfer accepted")

for old, new in [
    ('"HUD/Weather",0,1)', '"HUD/Weather",1,1)'),
    ('"$Warning",-1,2)', '"$Warning",-1,0)'),
    ('UMSX_Control(k,gv_fog,false)', 'UMSX_Control(k,gv_fog,true)'),
    ('UMSX_Control(k,gv_notice.lv_panel,true)', 'UMSX_Control(k,gv_fog,true)'),
    ('UMSX_DialogControlHookupStandard(c_triggerControlTypePanel,"$Warning")', '0'),
    ('flags!=2 && flags!=3', 'false'),
    ('UMSF49_FadeMatches(seat,fade)', 'true'),
]:
    assert old in code,old
    reject(code.replace(old,new),report)
reject(code, report.replace(route+"gv_fog","Hidden"))
reject(code, report.replace("Authored panel visibility","Other"))

from ums_scenario.verification.panel_surfaces import verify_writers

instrumented = source.replace("DialogControlHookupStandard", "UMSX_DialogControlHookupStandard")
for sdk, routed in (("DialogControlSetVisible","UMSX_DialogControlSetVisible"),
                    ("DialogControlFadeTransparency","UMSX_Fade"),
                    ("DialogControlSetPosition","UMSX_DialogControlSetPosition")):
    instrumented = instrumented.replace(sdk,routed)

def verify_calls(src):
    stream = list(tokens(src + code))
    return verify_writers(stream, pairs(stream), report.splitlines())

assert verify_calls(instrumented)==2
for call in ("UMSX_Fade(DialogControlLastCreated", "UMSX_DialogControlSetPosition",
             "UMSX_DialogControlSetVisible(gv_fog", "UMSX_Fade(gv_notice", "UMSX_DialogControlHookupStandard"):
    assert call in instrumented
    try:
        verify_calls(instrumented.replace(call,call.replace("UMSX_",""),1))
    except ValueError:
        pass
    else:
        raise AssertionError(call)

# Exercise the shipping save/restore code with a fake bank and fresh control
# IDs. Never stub the visibility reader with a guessed XML default.
vm = quickjs.Context()
tracked = Path(__file__).resolve().parents[1]/"mod"/"tracked"

def load_functions(module, names):
    text = (tracked/(module+".galaxy")).read_text(encoding="utf-8-sig")
    for name in names.split():
        # Match the definition, even when a forward call appears first.
        start=re.search(r"^\w+ UMSX_"+name+r"\(",text,re.M).start()
        end=text.index("\n}",start)+2
        install(vm,text[start:end].replace("fixed ","int ").replace("playergroup ","int "))

for unit in ("PanelSurface50","StartupPosition48","GraphControl49"):
    install(vm,galaxy(unit))
load_functions("ControlProperties","UIFlags ApplyFlags FadePayload")
load_functions("DialogControls","DialogControlSetVisible")
load_functions("Registry","FadeValue MarkFade Fade FadeIO")
load_functions("TechnologyAndScenes","State")
load_functions("Banks","Control")
vm.eval("""
let bank={}, table={}, ui={}, clock=0, uxHeld=false, uxUnknown=0, uxReplayed=0, uxSkipped=0;
const c_triggerControlTypePanel=6, c_maxPlayers=4, c_playerTypeUser=1, c_playerStatusActive=1;
const libA55E0401_gv_ums_src=0, libA55E0401_gv_ums_sec=0;
const IntToString=String, PlayerType=p=>p<=2?1:0, PlayerStatus=p=>1, UMS_GetMappedPlayer=p=>3-p;
const UMS_SaveInt=(k,v)=>bank["I"+k]=v, UMS_LoadInt=k=>bank["I"+k]??0;
const UMS_SaveBool=(k,v)=>bank["B"+k]=v, UMS_LoadBool=k=>bank["B"+k]??false;
const UMS_SaveReal=(k,v)=>bank["F"+k]=v, UMS_LoadReal=k=>bank["F"+k]??0;
const UMSX_BankKeyExists=(a,b,k)=>k in bank;
const DataTableSetString=(b,k,v)=>table[k]=v, DataTableSetBool=DataTableSetString, DataTableSetFixed=DataTableSetBool;
const DataTableGetString=(b,k)=>table[k]??"",DataTableGetFixed=(b,k)=>table[k]??0,DataTableGetBool=(b,k)=>!!table[k];
const DataTableValueExists=(b,k)=>k in table,DataTableValueRemove=(b,k)=>delete table[k];
const DialogControlGetType=id=>6, UMSX_StandardControl=id=>false, GameGetMissionTime=()=>clock;
const PlayerGroupSingle=p=>p, PlayerGroupHasPlayer=(g,p)=>p===g;
const DialogControlSetVisible=(id,p,v)=>ui[id+"-"+p]=v;
const DialogControlFadeTransparency=(id,p,d,v)=>ui[id+"-"+p+"F"]=[d,v];
function UMSX_Appearance(){}
function UMSX_Layout(k,id,p,save){if(save)UMS_SaveInt(k+"full",2)}
function UMSX_DeferLayout(){}
function UMSX_SeatFlags(){}
function UMSX_ControlPayload(){return true}
function check(v,label){if(!v)throw Error(label+" "+JSON.stringify(table))}
for(let mode of [-1,0,1]){
    bank={};table={};ui={};clock=0;
    const valid=(id,phase)=>UMSF50_PanelSurface("Q",id,"HUD/MyPanel",mode,phase);
    table["UMS.xml.9"]="HUD/MyPanel";
    if(mode===-1){
        UMSX_DialogControlSetVisible(9,1,true);
        UMSX_DialogControlSetVisible(9,2,false);
        for(let p=1;p<=2;p++){
            UMSX_Fade(9,p,0,100);
            UMSX_Fade(9,p,4,0);
        }
        clock=1;
    }else{
        UMSX_DialogControlSetVisible(9,2,mode===0);
    }
    const original=mode!==0;
    check(valid(9,0),"capture");
    UMS_SaveBool("QLive",true);
    UMSX_Control("Q",9,true);
    check(valid(0,1),"preflight");
    check(UMS_LoadInt("Qu1Flags")===(original?3:2),"initial value");
    for(let n=0;n<100;n++){
        const id=n===0?9:100+n;
        table={"UMS.xml.9":"old path"};
        table["UMS.xml."+id]="HUD/MyPanel";
        UMSX_DialogControlSetVisible(id,2,!original);
        UMSX_DialogControlSetVisible(id,1,original);
        clock+=2;
        if(mode===-1) UMSX_Fade(id,1,3,20);
        check(valid(0,1),"reload");
        UMSX_Control("Q",id,false);
        check(valid(id,2),"verify");
        check(ui[id+"-2"]===original && ui[id+"-1"]===!original,"swapped seats");
        if(mode===-1){
            check(ui[id+"-1F"][0]===3 && ui[id+"-1F"][1]===0,"resume");
            clock+=1;
            check(UMSX_FadeValue("UMS.fade."+id+".1")===50,"continues");
        }
        UMSX_DialogControlSetVisible(id,2,!original);
        check(!valid(id,2),"future write");
        table["UMS.xml."+id]="Other";
        check(!valid(id,2),"path mismatch");
    }
    const missing=["IQSurface50","IQu1Flags","IQu2Type","IQSeats48","BQLive"];
    if(mode===-1)missing.push("FQu1now","FQu2F","IQPanel48");
    for(let k of missing){
        const prev=bank[k];delete bank[k];
        check(!valid(0,1) && table["UMS.Block"],"corruption "+k);
        bank[k]=prev;
    }
}
""")
print("Checked XML defaults, script initialization, two remapped seats, fades and 300 rollbacks")
