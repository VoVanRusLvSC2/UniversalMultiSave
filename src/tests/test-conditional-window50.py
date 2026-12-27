from ums_scenario.fields import generate
source="""int gv_Menu;
int gv_Yes;
int gv_No;
trigger gt_Panel;
trigger gt_Choice;
void InitGlobals(){gv_Menu=c_invalidDialogId;gv_Yes=c_invalidDialogControlId;gv_No=c_invalidDialogControlId;}
bool gt_Panel_Func(bool testConds,bool runActions){
    if(testConds){if(PlayerGroupCount(PlayerGroupActive())<3){return false;}}
    if(!runActions){return true;}
    DialogCreate(350,120,c_anchorTop,0,10,true);
    DialogSetTitle(DialogLastCreated(),StringExternal("Title"));
    gv_Menu=DialogLastCreated();
    libNtve_gf_CreateDialogItemButton(DialogLastCreated(),100,50,c_anchorBottom,0,25,StringExternal("a"),StringExternal("b"),"");
    gv_Yes=DialogControlLastCreated();
    libNtve_gf_CreateDialogItemButton(DialogLastCreated(),100,50,c_anchorBottom,100,25,StringExternal("x"),StringExternal("y"),"");
    gv_No=DialogControlLastCreated();
    return true;
}
bool gt_Choice_Func(bool testConds,bool runActions){
    int lv_selected;
    if(!runActions){return true;}
    lv_selected=EventDialogControl();
    if(lv_selected==gv_Yes){DialogSetVisible(gv_Menu,PlayerGroupAll(),false);}
    else if(lv_selected==gv_No){DialogSetVisible(gv_Menu,PlayerGroupAll(),false);}
    return true;
}
void gt_Panel_Init(){gt_Panel=TriggerCreate("gt_Panel_Func");TriggerAddEventMapInit(gt_Panel);}
void gt_Choice_Init(){gt_Choice=TriggerCreate("gt_Choice_Func");TriggerAddEventDialogControl(gt_Choice,c_playerAny,c_invalidDialogControlId,c_triggerControlEventTypeClick);}
void InitTriggers(){gt_Panel_Init();gt_Choice_Init();}
void InitMap(){InitGlobals();InitTriggers();}
"""
def make(s):
    return generate(s,("gv_Menu",),("gv_Yes","gv_No"),expanded=True)
adapter,report=make(source)

from ums_scenario.verification.builder_surfaces import verify
from ums_scenario.parser.lexer import tokens,pairs
from ums_scenario.presentation import binding_key
from ums_scenario.templates import galaxy
from widget_vm48 import install
import quickjs

assert "Supported\tDialog\tgv_Menu\tConditional startup dialog." in report
def check(text):
    stream=list(tokens(text))
    verify(stream,pairs(stream),report.splitlines())

check(adapter)
for old,new in (("EventDialogControl();","EventDialogControl();Escape(lv_selected);"),
                ("EventDialogControl();","EventDialogControl();Wait(1.0,c_timeGame);"),
                ("EventDialogControl();","EventDialogControl();MayYield();"),
                ("gv_No=DialogControlLastCreated();","gv_No=DialogControlLastCreated();Escape(gv_No);"),
                ("gt_Panel_Init();","gt_Panel_Init();TriggerExecute(gt_Panel,true,false);"),
                ("gv_Yes=DialogControlLastCreated();","gv_Yes=DialogControlLastCreated();Wait(0.1,c_timeGame);")):
    assert old in source
    assert "ConditionalWindow50\t" not in make(source.replace(old,new))[1],new
for old,new in (("UMSF50_ConditionalPair(k,gv_Menu,gv_Yes,true)","true"),
                ("UMSX_DialogDestroy(gv_Menu)","noop()"),
                ("gv_No=DialogControlLastCreated();","gv_Yes=DialogControlLastCreated();"),
                ('+"Life")==1','+"Life")==0')):
    assert old in adapter,old
    try:
        check(adapter.replace(old,new))
    except ValueError:
        continue
    raise AssertionError(old)

key=binding_key("gv_Menu","Dialog")
start=adapter.index("void UMSX_Retire"+key)
retire=adapter[start:adapter.index("\n}",start)+2]
vm=quickjs.Context()
install(vm,galaxy("ConditionalChild50"))
install(vm,retire)
vm.eval("""
let gv_Menu=-1,gv_Yes=-1,gv_No=-1,error="",destroyed=0;
const c_invalidDialogId=-1,c_invalidDialogControlId=-1;
const bank=new Map(),table=new Map(),handles=new Map();
const DataTableSetString=(_,k,v)=>error=k,libA55E0401_gf_GuiGet=k=>bank.get(k)||"";
const UMS_LoadBool=k=>bank.get("B"+k)==="1";
const UMS_RegisterControl=(k,v)=>table.set(k,v),UMS_RegisterDialog=UMS_RegisterControl;
const UMSL47_ForgetControl=id=>handles.delete(id),DialogControlGetDialog=id=>handles.get(id);
function UMSX_DialogDestroy(id){if(id!==gv_Menu||handles.size)throw Error("premature retirement");destroyed++}
function expect(x){if(!x)throw Error("bad family "+error)}
for(let i=0;i<100;i++){
    gv_Menu=5+i;gv_Yes=500+i;gv_No=700+i;
    handles.set(gv_Yes,gv_Menu);handles.set(gv_No,gv_Menu);
    bank.set("BkLive","1");bank.set("IkLife","2");bank.set("IcChild","2");
    expect(UMSF50_ConditionalPair("k",gv_Menu,gv_Yes,true)&&UMSF50_ConditionalChild("k","c"));
    bank.delete("IcChild");expect(!UMSF50_ConditionalChild("k","c"));
    bank.set("IcChild","1");expect(!UMSF50_ConditionalChild("k","c"));
    bank.set("BkLive","0");bank.set("IkLife","1");
    expect(UMSF50_ConditionalChild("k","c"));
    expect(!UMSF50_ConditionalPair("k",gv_Menu,gv_Yes,false));
    handles.set(gv_No,10000);error="";
    UMSX_Retire@key();
    expect(error==="UMS.VerifyError"&&handles.size===2&&destroyed===i);
    handles.set(gv_No,gv_Menu);error="";
    UMSX_Retire@key();
    expect(!error&&destroyed===i+1&&gv_Menu===-1&&gv_Yes===-1&&gv_No===-1);
    expect(UMSF50_ConditionalPair("k",gv_Menu,gv_No,false));
}
""".replace("@key",key))
print("PASS optional startup family, event borrows, owner checks, 100 retirement cycles and mutations")

# Recurring windows reuse the same release procedure. Their historical
# instances remain separate from this proof of current-family ownership.
recurring=galaxy("RetainDialog")+"\n"+source.replace(
    "TriggerAddEventMapInit(gt_Panel);","TriggerAddEventTimePeriodic(gt_Panel,3.0,c_timeGame);"
)+"\nvoid Reset(){UMSL47_HideDialog(gv_Menu);}"
adapter,report=make(recurring)
assert "RetainedWindow50\tDialog\tgv_Menu" in report
assert "Partial\tDialog\tgv_Menu\tRetained dialog." in report
assert retire in adapter
check(adapter)
for old,new in (
    ("UMSL47_HideDialog(gv_Menu);","DialogDestroy(gv_Menu);"),
    ("gv_No=DialogControlLastCreated();", "gv_No=DialogControlLastCreated();Escape(gv_No);"),
    ("gv_No=DialogControlLastCreated();", "gv_No=DialogControlLastCreated();Escape(DialogControlLastCreated());"),
    ("gv_Menu=DialogLastCreated();","gv_Menu=DialogLastCreated();Wait(0.1,c_timeGame);"),
    ("lv_selected=EventDialogControl();","lv_selected=EventDialogControl();Wait(1.0,c_timeGame);"),
    ("gv_Menu=c_invalidDialogId;",""),
    ("DialogSetVisible(handleId","Other(handleId"),
):
    assert old in recurring and "RetainedWindow50\t" not in make(recurring.replace(old,new))[1],new
assert "RetainedWindow50\t" in make(recurring.replace(
    "return true;\n}\nvoid gt_Panel_Init","Wait(1.0,c_timeGame);return true;\n}\nvoid gt_Panel_Init"))[1]
print("PASS retained family cleanup and conservative historical coverage")
