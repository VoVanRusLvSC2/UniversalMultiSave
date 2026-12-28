"""Private caption recovery preserves locale, style, seat visibility and identity."""
from xml.etree import ElementTree as ET

import quickjs
from widget_vm48 import install
from ums_scenario.analysis.globals import scan_scripts
from ums_scenario.compiler.dialogs import project_families
from ums_scenario.compiler.displaced import Handoffs
from ums_scenario.fields import generate
from ums_scenario.frontend.recovery_ast import verify_worker
from ums_scenario.parser.lexer import pairs, tokens
from ums_scenario.verification.live_owners import verify_live_owners


SOURCE = """
int gv_hint;
int gv_other;
void InitGlobals(){gv_hint=c_invalidDialogId;}
void CreateHint(){
    DialogCreate(260,70,c_anchorBottomRight,50,50,true);
    gv_hint=DialogLastCreated();
    libNtve_gf_CreateDialogItemLabel(gv_hint,200,50,c_anchorCenter,0,3,StringExternal("Param/Value/Tip"),ColorWithAlpha(0,0,0,0),false,2.0);
    libNtve_gf_SetDialogItemStyle(DialogControlLastCreated(),"CaptionStyle",PlayerGroupAll());
    DialogSetVisible(gv_hint,PlayerGroupAll(),false);
}
void InitMap(){InitGlobals();CreateHint();}
void Cleanup(){DialogDestroy(gv_other);}
void Show(int p){DialogSetVisible(gv_hint,PlayerGroupSingle(p),true);}
"""

builders, _, private = project_families(SOURCE)
assert private["gv_hint"] == []
body = builders["gv_hint"]
assert "DialogSetVisible" not in body
assert body.index("StringExternal") < body.index("CaptionStyle") < body.index("gv_hint")
for symbol in ("libNtve_gf_SetDialogItemStyle", "gv_hint", "StringExternal"):
    assert "gv_hint" not in project_families(SOURCE, include_names={symbol})[2], symbol
for changed in (
    SOURCE.replace("260,70", "PlayerGroupCount(PlayerGroupActive()),70"),
    SOURCE.replace('"CaptionStyle"', 'ReadStyle()'),
    SOURCE.replace("StringExternal", "ReadCaption"),
    SOURCE.replace("PlayerGroupAll()", "PlayerGroupSingle(2)"),
    SOURCE.replace("DialogControlLastCreated()", "gv_other"),
    SOURCE.replace("    libNtve_gf_SetDialogItemStyle", "    Wait(0.1,c_timeGame); libNtve_gf_SetDialogItemStyle"),
    SOURCE + "void Expose(){Escape(gv_hint);}",
    SOURCE + "void Copy(){int alias=gv_hint;}",
    SOURCE + "void Another(){libNtve_gf_CreateDialogItemLabel(gv_hint,1,1,c_anchorTop,0,0,StringToText(\"\"),Color(0,0,0),false,1.0);}",
    SOURCE + "void libNtve_gf_SetDialogItemStyle(int a,string b,playergroup c){}",
):
    assert "gv_hint" not in project_families(changed)[2], changed

state = scan_scripts(ET.fromstring("<TriggerData/>"), SOURCE, {})
hand = Handoffs(SOURCE)
code, report = generate(SOURCE, [], [], expanded=True, scripts=state, handoffs=hand)
assert "Supported\tDialog\tgv_hint\tPrivate artwork window." in report
packed = hand.apply() + "\n" + code
verify_worker(packed)


def audit(program):
    stream = list(tokens(program))
    verify_live_owners(stream, pairs(stream), report.splitlines())


audit(packed)
for token in ("CaptionStyle", "Param/Value/Tip", "UMSX_DialogDestroy(umsPair"):
    try:
        audit(packed.replace(token, "Changed"))
    except ValueError:
        continue
    raise AssertionError(token)

start = code.index("void UMSX_UI")
factory = code[start:code.index("\n}",start)+2]
vm = quickjs.Context()
install(vm, factory)
vm.eval("""
let gv_hint=-1, seq=0, old=-1, live=0, released=[], styled=0, fail=false, errors=0;
const c_anchorBottomRight=1,c_anchorCenter=2;
function DialogCreate(){return ++seq}
function DialogLastCreated(){return seq}
function StringExternal(k){return 'local-'+k}
function ColorWithAlpha(){return 0}
function PlayerGroupAll(){return 7}
function libNtve_gf_CreateDialogItemLabel(id,w,h,a,x,y,t){
    if(id!==seq||gv_hint!==old||t!=='local-Param/Value/Tip')throw Error('wrong parent or locale');
    if(fail)return 0;
    return live=seq+100;
}
function DialogControlLastCreated(){return live}
function libNtve_gf_SetDialogItemStyle(id,style,group){
    if(fail||id!==seq+100||group!==7||style!=='CaptionStyle'||gv_hint!==old)throw Error('style');
    styled++;
}
function UMSX_DialogDestroy(id){released.push(id)}
function DataTableSetString(_,k,msg){if(k!=='UMS.VerifyError')throw Error(msg);errors++}
for(let n=0;n<100;n++){
    old=gv_hint;
    fail=true;
    """+factory.split("(")[0].split()[1]+"""();
    if(old!==gv_hint||released[n]!==seq||errors!==n+1)throw Error('leak');
    fail=false;
    """+factory.split("(")[0].split()[1]+"""();
    if(gv_hint!==seq||styled!==n+1)throw Error('publication');
}
""")
