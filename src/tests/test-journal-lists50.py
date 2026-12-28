from ums_scenario.fields import generate
source="""struct Menu { int lv_menu; int lv_rows; };
Menu gv_ui;
trigger gt_open;
void InitGlobals(){gv_ui.lv_menu=c_invalidDialogId;gv_ui.lv_rows=c_invalidDialogControlId;}
void CreateMenu(int width,int height){
    DialogCreate(width,height,c_anchorCenter,0,0,true);
    gv_ui.lv_menu=DialogLastCreated();
    DialogSetImageVisible(gv_ui.lv_menu,false);
    DialogControlCreate(gv_ui.lv_menu,c_triggerControlTypeListBox);
    gv_ui.lv_rows=DialogControlLastCreated();
    DialogControlSetSize(gv_ui.lv_rows,PlayerGroupAll(),width,height);
    libNtve_gf_SetDialogItemImage(gv_ui.lv_rows,"bg.dds",PlayerGroupAll());
}
bool gt_open_Func(bool testConds,bool runActions){
    if (!runActions) {return true;}
    Wait(0.2,c_timeGame);
    CreateMenu(300,100);
    DialogSetVisible(gv_ui.lv_menu,PlayerGroupAll(),true);
    return true;
}
void gt_open_Init(){gt_open=TriggerCreate("gt_open_Func");TriggerAddEventMapInit(gt_open);}
void InitTriggers(){gt_open_Init();}
void InitMap(){InitGlobals();InitTriggers();}
void Add(int player,text line){
    DialogControlAddItem(gv_ui.lv_rows,PlayerGroupAll(),line);
    DialogControlSelectItem(gv_ui.lv_rows,PlayerGroupAll(),DialogControlGetItemCount(gv_ui.lv_rows,player));
    DialogControlRemoveItem(gv_ui.lv_rows,PlayerGroupSingle(player),1);
}
"""
def compile_map(script):
    return generate(script,["gv_ui.lv_menu"],["gv_ui.lv_rows"],expanded=True)
code,report=compile_map(source)

from collections import Counter
from ums_scenario.frontend.recovery_ast import index
from ums_scenario.verification.builder_surfaces import verify
from ums_scenario.parser.lexer import tokens, pairs
from ums_scenario.presentation import observe_actions


def inspect(text, report, packed=False):
    stream = list(tokens(text))
    verify(stream, pairs(stream), report.splitlines(), packed_script=packed)


assert "JournalList50\tgv_ui.lv_menu\tgv_ui.lv_rows" in report
assert "Partial\t" not in report and not index(code)["errors"]
inspect(code, report)
packed = observe_actions(source+"\n"+code, {}, Counter(), {})
inspect(packed, report, True)
original = packed.replace("UMSX_AddItem(", "UMSX_DialogControlAddItem(")
inspect(original, report, True)
for callee in ("DialogControlAddItem", "Fake_UMSX_AddItem"):
    broken = original.replace("UMSX_DialogControlAddItem(", callee+"(")
    if callee == "DialogControlAddItem":
        broken += "void Extra(){ UMSX_AddItem(gv_ui.lv_rows,PlayerGroupAll(),null); }"
    try:
        inspect(broken, report, True)
    except ValueError:
        continue
    raise AssertionError(callee)
try:
    inspect(original + "void Extra(){ DialogControlRemoveAllItems(gv_ui.lv_rows, PlayerGroupAll()); }",
            report, True)
except ValueError as exc:
    assert "Unobserved list writer" in str(exc)
else:
    raise AssertionError("Unexpected writer absent from the source report")
for edit in ("TriggerExecute(gt_open,true,false);","gt_open_Func(false,true);",
             "CreateMenu(100,50);","Opaque(gv_ui);","Opaque(gv_ui.lv_rows);",
             "gv_ui.lv_rows=0;","DialogDestroy(gv_ui.lv_menu);",
             "DialogControlSetVisible(gv_ui.lv_rows,PlayerGroupAll(),false);"):
    _, changed = compile_map(source+"void Alter(){"+edit+"}")
    assert "JournalList50" not in changed, edit

for before, after in (("UMSX_RemoveItem(gv_ui.lv_rows","DialogControlRemoveItem(gv_ui.lv_rows"),
                      ("UMSL47_ForgetControl(gv_ui.lv_rows);",""),
                      ("gv_ui.lv_rows,c_triggerControlTypeListBox,2)", "gv_ui.lv_rows,c_triggerControlTypeListBox,1)"),
                      ("UMSF50_ListCapture(key,child,kind);",""),
                      ("UMSF49_SeatRecord(key,child,parent,kind", "UMSF49_SeatRecord(key,child,child,kind")):
    assert before in packed, before
    try:
        inspect(packed.replace(before,after),report,True)
    except ValueError:
        continue
    raise AssertionError(before)
print("PASS startup list, hidden aliases, repeated builder and corrupt packed phases")

# Exercise independent scalar and structure-member publication routes,
# including defaults inherited from the list constructor.
for using_struct in (True,False):
    for kind in ("ListBox","Pulldown"):
        fixture=source.replace("TypeListBox","Type"+kind)
        if not using_struct:
            fixture=fixture.replace("struct Menu { int lv_menu; int lv_rows; };\nMenu gv_ui;",
                                    "int gv_menu; int gv_rows;").replace("gv_ui.lv_", "gv_")
        fixture="\n".join(line for line in fixture.splitlines() if not any(
            call in line for call in ("SetDialogItemImage","DialogSetImageVisible","DialogSetVisible")))
        emitted,details=generate(fixture,["gv_ui.lv_menu" if using_struct else "gv_menu"],["gv_ui.lv_rows" if using_struct else "gv_rows"],expanded=True)
        assert "JournalList50" in details and "Partial\t" not in details
        inspect(observe_actions(fixture+"\n"+emitted,{},Counter(),{}), details, True)
print("PASS scalar and member list/pulldown constructors without optional styling")

# Run the emitted preparation code, including real constructor and release
# order. Seat payloads run separately against the mod in test-restore23.
import quickjs
from widget_vm48 import install
from ums_scenario.presentation import binding_key

vm=quickjs.Context()
owner=binding_key("gv_ui.lv_menu","Dialog")
for fn in ("UMSX_UI"+owner, "UMSX_Retire"+owner, "UMS_AutoPrepareFields"):
    start=code.index("void "+fn+"(")
    install(vm,code[start:code.index("\n}",start)+2])
vm.eval("""
let live=false,seq=0,current=0,list=0,loads=0,removed=0;
const gv_ui={lv_menu:-1,lv_rows:-1};
const c_invalidDialogId=-1,c_invalidDialogControlId=-1,c_anchorCenter=0,c_triggerControlTypeListBox=51;
const UMS_LoadBool=k=>live,UMS_LoadInt=k=>live?2:1,PlayerGroupAll=()=>1;
const DialogLastCreated=()=>current, DialogControlLastCreated=()=>list;
function DialogCreate(w,h){
    if(current || w!==300 || h!==100) throw Error("duplicate or incorrect factory");
    return current=++seq;
}
function DialogControlCreate(parent,kind){
    if(!current || parent!==current || list) throw Error("wrong list parent");
    return list=++seq;
}
const DialogControlGetDialog=id=>id===list?current:-1;
const DialogSetImageVisible=()=>{},DialogControlSetSize=()=>{},libNtve_gf_SetDialogItemImage=()=>{};
function UMSF48_LiveOwner(k,id,p){
    if(live ? (!current || p!==current || id!==list) : (id!==-1 || p!==-1)) throw Error("owner");
    return true;
}
function UMSX_Control(k,id,save){if(id!==list || !live || save)throw Error("stale list"); loads++;}
function UMS_RegisterControl(k,id){if(id!==0 || !list)throw Error("control unregister");}
function UMSL47_ForgetControl(id){if(id!==list)throw Error("stale journal");list=0;}
function UMS_RegisterDialog(k,id){if(id!==0 || list)throw Error("child must be released first");}
function UMSX_DialogDestroy(id){
    if(!current || id!==current || list)throw Error("invalid retirement");
    current=0;removed++;
}
for(let i=0;i<100;i++){
    live=true;
    UMS_AutoPrepareFields();
    UMS_AutoPrepareFields();
    live=false;
    UMS_AutoPrepareFields();
    UMS_AutoPrepareFields();
}
if(seq!==200 || loads!==200 || removed!==100 || list || current)throw Error("lifetime mismatch");
""")
print("PASS generated parent and child retirement, fresh creation and repeated loads x100")
