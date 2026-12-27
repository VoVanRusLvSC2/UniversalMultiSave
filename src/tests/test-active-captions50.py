"""An all-player style and one localized value per active seat share one control."""
import sys
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from check_compiled import verify_shared_ui, tokens, pairs
from ums_scenario.fields import generate
from ums_scenario.frontend.recovery_ast import index

label = """
    DialogControlCreate(DialogLastCreated(), c_triggerControlTypeLabel);
    libNtve_gf_SetDialogItemStyle(DialogControlLastCreated(), "Heading", PlayerGroupAll());
    DialogControlSetPosition(DialogControlLastCreated(), PlayerGroupAll(), c_anchorRight, 4, -10);
    DialogControlSetSize(DialogControlLastCreated(), PlayerGroupAll(), 85, 23);
    group=PlayerGroupActive();
    i=-1;
    while(true) {
        i=PlayerGroupNextPlayer(group,i);
        if(i<0){break;}
        gv_title[i]=DialogControlLastCreated();
        libNtve_gf_SetDialogItemText(DialogControlLastCreated(),IntToText(gv_score[i]),PlayerGroupSingle(i));
    }
"""
source = """
trigger gt_Init;
int gv_box;
int gv_anchor;
int gv_end;
int[17] gv_score;
int[17] gv_title;
int[17] gv_other;
bool Boot(bool testIt,bool runIt){
    playergroup group;
    int i;
    if(!runIt){return true;}
    DialogCreate(800,600,c_anchorCenter,0,0,true);
    gv_box=DialogLastCreated();
    libNtve_gf_CreateDialogItemLabel(DialogLastCreated(),100,24,c_anchorTop,0,0,StringToText(""),Color(100,100,100),false,1.0);
    gv_anchor=DialogControlLastCreated();
""" + label + label.replace("gv_title","gv_other").replace("-10","-35") + """
    libNtve_gf_CreateDialogItemButton(DialogLastCreated(),50,50,c_anchorCenter,0,0,StringToText(""),StringExternal("T"),"");
    gv_end=DialogControlLastCreated();
    return true;
}
void InitTrigger(){
 gt_Init=TriggerCreate("Boot");
 TriggerAddEventMapInit(gt_Init);
}
void InitGlobals(){}
void InitMap(){InitGlobals();InitTrigger();}
"""

code, report = generate(source,(),(),expanded=True)

from ums_scenario.templates import galaxy
from widget_vm48 import install
import quickjs

def verify(script,info):
    stream=list(tokens(source+script))
    return verify_shared_ui(stream,pairs(stream),info.splitlines())

assert verify(code,report)==2
assert code.count('"Heading"')==2
assert report.count('ActiveCaption50\tControl')==2
assert not index(code)["errors"]
for before,after in [('mask=UMSF50_CaptionMask','mask=Wrong'),('mask!=UMSF50_CaptionMask','mask!=Wrong'),
                     ('target=UMS_GetMappedPlayer','target=Wrong')]:
    assert before in code
    try:
        verify(code.replace(before,after),report)
    except ValueError:
        continue
    raise AssertionError(before)
for mutation in (source+'void Leak(){Escape(gv_title[2]);}',
                 source.replace('IntToText(gv_score[i])','Other(i)'),
                 source.replace('PlayerGroupSingle(i)','PlayerGroupSingle(2)'),
                 source.replace('PlayerGroupActive()','PlayerGroupAll()'),
                 source.replace('TriggerAddEventMapInit(gt_Init);','')):
    assert 'ActiveCaption50' not in generate(mutation,(),(),expanded=True)[1]

vm=quickjs.Context()
install(vm,galaxy("ActiveCaption50"))
vm.eval("""
let mapping=[0,3,1,2], UMS_GetMappedPlayer=i=>mapping[i];
for(let step=0;step<100;step++){
    if(UMSF50_CaptionMask(22,7,17)!==26)throw Error('wrong remap');
    if(UMSF50_CaptionMask(0,0,17)!==0)throw Error('absence');
}
mapping[2]=0;
if(UMSF50_CaptionMask(22,7,17)!==24)throw Error('departure');
if(UMSF50_CaptionMask(2,7,17)!==-1)throw Error('missing seat');
mapping[2]=3;
if(UMSF50_CaptionMask(22,7,17)!==-1)throw Error('collision');
""")
print("PASS active caption factories, packed routes, 100 seat remaps, departure and corruption")

# A startup event may hand off to a non-subscribed callback through a
# conditional. Reject back edges, second callers and escaping handles.
indirect = source.replace("trigger gt_Init;", "trigger gt_Init; trigger gt_Start;").replace(
    "void InitTrigger(){", """
bool Start(bool testIt,bool runIt) {
    if(runIt){TriggerExecute(gt_Init,true,false);}
    return true;
}
void InitTrigger(){""").replace("TriggerAddEventMapInit(gt_Init);",
    'gt_Start=TriggerCreate("Start");TriggerAddEventMapInit(gt_Start);')
wrapped, inventory=generate(indirect,(),(),expanded=True)
assert inventory.count("ActiveCaption50\tControl")==2
for old,new in (("if(runIt)","while(runIt)"),
                ("if(runIt)","TriggerExecute(gt_Init,true,false);if(runIt)"),
                ("if(runIt)","Escape(gt_Init);if(runIt)"),
                ("if(runIt)","Start(false,false);if(runIt)"),
                ("if(runIt)","TriggerExecute(gt_Start,true,false);if(runIt)")):
    assert "ActiveCaption50" not in generate(indirect.replace(old,new),(),(),expanded=True)[1],new
print("PASS single startup dispatch, loops, aliases, recursive callbacks and duplicate listeners")

retained=galaxy("RetainDialog")+indirect+"void Close(){UMSL47_HideDialog(gv_box);}"
assert "ActiveCaption50" in generate(retained,(),(),expanded=True)[1]
assert "ActiveCaption50" not in generate(retained.replace("handleId>0","handleId>2"),(),(),expanded=True)[1]
print("PASS exact retained wrapper, altered helper rejected")

# A non-UI call can invalidate the implicit parent cursor. The independent
# sibling following it still needs its own guarded allocation on a cold load.
mixed = "int gv_late;\n" + source.replace("    gv_end=DialogControlLastCreated();", """
    gv_end=DialogControlLastCreated();
    Opaque();
    libNtve_gf_CreateDialogItemButton(DialogLastCreated(),50,50,c_anchorCenter,0,0,StringToText(""),StringExternal("T"),"");
    gv_late=DialogControlLastCreated();""")
mixed_code, mixed_report = generate(mixed,(),(),expanded=True)
assert "ActiveCaption50" in mixed_report
assert "CursorGuard49\tControl\tgv_late\tgv_box" in mixed_report
assert mixed_code.count('"Heading"')==2
