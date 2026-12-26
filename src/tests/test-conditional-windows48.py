"""Conditional UI projections never re-evaluate the original choice."""
from pathlib import Path
import sys
import xml.etree.ElementTree as ET

from ums_scenario.analysis.globals import scan_scripts
from ums_scenario.fields import generate
from ums_scenario.frontend.recovery_ast import verify_worker
from ums_scenario.parser.lexer import tokens, pairs
from widget_vm48 import widget_vm, install

sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from check_scalar_widgets import scalar_widgets, verify_scalar_widgets

source="""struct Menu { int lv_window; int[3] lv_buttons; int lv_list; };
Menu gv_ui;
void Build() {
    if (ChooseMode()) {
        DialogCreate(200,100,c_anchorCenter,0,0,true);
        gv_ui.lv_window=DialogLastCreated();
        DialogSetVisible(DialogLastCreated(),PlayerGroupAll(),true);
        libNtve_gf_CreateDialogItemButton(gv_ui.lv_window,20,20,c_anchorTopLeft,0,5,StringToText(""),StringToText("L"),"");
        gv_ui.lv_buttons[1]=DialogControlLastCreated();
        libNtve_gf_CreateDialogItemButton(gv_ui.lv_window,20,20,c_anchorTopLeft,30,5,StringToText(""),StringToText("R"),"");
        gv_ui.lv_buttons[2]=DialogControlLastCreated();
        DialogControlCreate(DialogLastCreated(),c_triggerControlTypePulldown);
        DialogControlSetPosition(DialogControlLastCreated(),PlayerGroupAll(),c_anchorTopLeft,5,50);
        DialogControlSetSize(DialogControlLastCreated(),PlayerGroupAll(),140,40);
        gv_ui.lv_list=DialogControlLastCreated();
        DialogControlAddItem(DialogControlLastCreated(),PlayerGroupAll(),StringToText("A"));
        DialogControlAddItem(DialogControlLastCreated(),PlayerGroupAll(),StringToText("B"));
        DialogControlSelectItem(DialogControlLastCreated(),PlayerGroupAll(),1);
    }
    GrantReward();
}
void Drop(){DialogDestroy(gv_ui.lv_window);}
"""

def prepare(src):
    files={"menu":src}
    state=scan_scripts(ET.fromstring("<TriggerData/>"),"",files)
    return state,files["menu"]

state,hud=prepare(source)
code,report=generate("",[],[],expanded=True,scripts=state)
verify_worker(code)
rows=report.splitlines()
fields=scalar_widgets(rows)
assert len(fields)==4, report
stream=list(tokens(code))
verify_scalar_widgets(stream,pairs(stream),fields,rows)
for op in ("ChooseMode(", "GrantReward(", "DialogControlAddItem(", "DialogControlSelectItem("):
    assert op not in code and op in hud
for bad in [
    source.replace('30,5','ReadOffset(),5'),
    source.replace('30,5','gv_live,5'),
    source.replace('30,5','30,5,1'),
    source.replace('        gv_ui.lv_buttons[2]', '        Wait(1.0,1);\n        gv_ui.lv_buttons[2]'),
    source.replace('        gv_ui.lv_buttons[2]=DialogControlLastCreated();',''),
    source.replace('lv_buttons[2]','lv_buttons[1]'),
    source.replace('        DialogControlCreate','        GrantReward();\n        DialogControlCreate'),
    source.replace('        DialogControlSelectItem','        GrantReward();\n        DialogControlSelectItem'),
    source+'void DialogControlCreate(){}',
    source+'void Other(){Unknown(gv_ui.lv_window);}',
    source.replace('if (ChooseMode())', 'while (ChooseMode())'),
]:
    assert not prepare(bad)[0].scalar_widgets, bad
assert prepare(source.replace("if (ChooseMode()) {","if (ChooseMode()) {} else {"))[0].scalar_widgets
print("PASS conditional family requires complete declared slots, stable arguments and isolated UI-only construction")

# The first list is populated before a second list and a final button.
# Keep both factories without re-appending rows or replaying the choice.
start=source.index("        DialogControlCreate")
stop=source.index("\n    }",start)
first=source[start:stop]
last=source[source.index("        libNtve_gf_CreateDialogItemButton"):source.index("        libNtve_gf_CreateDialogItemButton",source.index("        libNtve_gf_CreateDialogItemButton")+1)]
multi=source.replace("int lv_list;", "int lv_list; int lv_other; int lv_tail;").replace(
    first,first+"\n"+first.replace("lv_list","lv_other")+"\n"+last.replace("lv_buttons[1]","lv_tail"))
both,original=prepare(multi)
expanded,details=generate("",[],[],expanded=True,scripts=both)
members=scalar_widgets(details.splitlines())
assert len(members)==6,details[:900]
verify_worker(expanded)
items=list(tokens(expanded))
verify_scalar_widgets(items,pairs(items),members,details.splitlines())
for op in ("DialogControlAddItem(", "DialogControlSelectItem(", "ChooseMode(", "GrantReward("):
    assert op in original and op not in expanded
print("PASS multiple populated lists retain following controls without replaying rows")
def exercise(code,hud,multiple):
    vm=widget_vm(code)
    vm.eval("const multiple="+str(multiple).lower())
    vm.eval("""
    let gv_ui={lv_window:0,lv_buttons:[0,0,0],lv_list:0,lv_other:0,lv_tail:0},checks=0,mode=true;
    const c_triggerControlTypePulldown=8,PlayerGroupAll=()=>1;
    const libNtve_gf_CreateDialogItemButton=libNtve_gf_CreateDialogItemImage;
    const DialogControlCreate=libNtve_gf_CreateDialogItemImage;
    function ChooseMode(){checks++;return mode}
    function GrantReward(){grants++}
    function DialogSetVisible(){}
    function DialogControlSetPosition(){}
    function DialogControlSetSize(){}
    const rowsById=new Map(), selections=new Map();
    const c_maxPlayers=2,c_playerTypeUser=1,c_playerStatusActive=1;
    const PlayerType=()=>1,PlayerStatus=()=>1,PlayerGroupHasPlayer=()=>true;
    const libA55E0401_gv_ums_src=0,libA55E0401_gv_ums_sec=0;
    const UMS_SaveText=UMS_SaveString,UMS_LoadText=k=>bank.get(k);
    function DataTableSetText(_,k,v){table.set(k,v)}
    function DataTableGetText(_,k){return table.get(k)}
    function UMSX_BankKeyExists(_,sec,k){return bank.has(k.replace(/^(NameT|I)/,""))}
    function UMSX_Mismatch(k,p,name,a,b){if(a!==b)throw Error(name)}
    function DialogControlGetItemCount(id){return rowsById.get(id)?.length||0}
    function DialogControlRemoveAllItems(id){rowsById.set(id,[])}
    function DialogControlGetSelectedItem(id){return selections.get(id)||0}
    function DialogControlClearSelectedItem(id){selections.delete(id)}
    function DialogControlAddItem(id,g,s){rowsById.set(id,[...(rowsById.get(id)||[]),s])}
    function DialogControlSelectItem(id,g,n){selections.set(id,n)}
    const payload=UMSL_Widget;
    UMSL_Widget=function(k,id,parent,control,save){
     payload(k,id,parent,control,save);
     if(!control||!(id===gv_ui.lv_list||id===gv_ui.lv_other))return;
     UMSX_ListRows(k,id,1,1,save);
    };
    """)
    # Run the actual label observer and list replay against simulated native rows.
    controls=Path("mod/tracked/DialogControls.galaxy").read_text(encoding="utf-8-sig")
    banks=Path("mod/tracked/Banks.galaxy").read_text(encoding="utf-8-sig")
    helpers=controls[:controls.index("void UMSX_RemoveItem")]+banks[banks.index("bool UMSX_ListValid"):banks.index("void UMSX_Control(")]
    install(vm,helpers.replace("string UMSX_ListKey","int UMSX_ListKey")
            .replace("playergroup ","int ").replace("text value","int value"))
    install(vm,hud[:hud.index("struct Menu")]+hud[hud.index("void Build"):].replace("DialogControlAddItem(","UMSX_AddItem("))
    install(vm,Path("ums_scenario/galaxy/ObservedWidget.galaxy").read_text(encoding="utf-8-sig"))
    install(vm,code[code.index("void UMSX_Scalar"):code.index("void UMSL47_ForgetControl")])
    install(vm,code[code.index("void UMS_AutoSave"):code.index("void UMS_AutoRestore")])
    install(vm,code[code.index("void UMS_AutoPrepareFields"):code.index("void UMS_BindScenario")])
    vm.eval("""
    UMS_AutoSave();Build();UMS_AutoPrepareFields();
    if(engine.size||pictures.size)throw Error("future panel");
    Build();
    UMSX_AddItem(gv_ui.lv_list,1,"C");
    DialogControlSelectItem(gv_ui.lv_list,1,3);
    UMS_AutoSave();mode=false;
    for(let i=0;i<100;i++){
     if(i%2===0)Drop();
     else UMSL47_DialogControlDestroy(gv_ui.lv_buttons[2]);
     UMS_AutoPrepareFields();UMS_AutoPrepareFields();
     if(engine.size!==1||pictures.size!==(multiple?5:3)||checks!==2||grants!==2)throw Error("repeated action");
     for(let id of [...gv_ui.lv_buttons.slice(1),gv_ui.lv_list]){
      if(pictures.get(id)!==gv_ui.lv_window)throw Error("wrong owner");
     }
     if(rowsById.get(gv_ui.lv_list).join()!=="A,B,C"||selections.get(gv_ui.lv_list)!==3)throw Error("list drift");
     if(multiple){
      if(pictures.get(gv_ui.lv_tail)!==gv_ui.lv_window||pictures.get(gv_ui.lv_other)!==gv_ui.lv_window)throw Error("lost sibling");
      if(rowsById.get(gv_ui.lv_other).join()!=="A,B"||selections.get(gv_ui.lv_other)!==1)throw Error("sibling row drift");
     }
     if(errors.length)throw Error(JSON.stringify(errors));
    }
    """)
    print("PASS conditional restore x100 with list codec, absent branch, parent or child loss and no repeated choice or reward")

exercise(code,hud,False)
exercise(expanded,original,True)
