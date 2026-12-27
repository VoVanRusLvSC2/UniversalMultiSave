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

from ums_scenario.compiler.displaced import Handoffs
from ums_scenario.presentation import index_table_names

transient="""
void Toast(){
    int dialog;
    dialog=c_invalidDialogId;
    if(true){
        DialogCreate(100,30,c_anchorCenter,0,0,false);
        dialog=DialogLastCreated();
        DialogSetVisible(dialog,PlayerGroupAll(),true);
        Wait(2,c_timeGame);
        DialogDestroy(dialog);
    }
}
"""
reused=recurring+transient
handoffs=Handoffs(reused)
adapter,report=generate(reused,("gv_Menu",),("gv_Yes","gv_No"),expanded=True,handoffs=handoffs)
assert "FamilyHistory50\tDialog\tgv_Menu" in report,report
packed=handoffs.apply()+"\n"+adapter
check(packed)
check(index_table_names(packed))

# A recurring family may observe absence without ever calling the hide shim.
# Restoration still needs every published generation, including older visible peers.
for condition in ("gv_Menu!=c_invalidDialogId", "c_invalidDialogId==gv_Menu"):
    observed = reused.replace("UMSL47_HideDialog(gv_Menu);", "if("+condition+"){return;}")
    observed = observed.replace(galaxy("RetainDialog"), "")
    observed_handoffs = Handoffs(observed)
    observed_adapter, observed_report = generate(
        observed, ("gv_Menu",), ("gv_Yes","gv_No"), expanded=True, handoffs=observed_handoffs)
    assert "PresenceWindow50\tDialog\tgv_Menu" in observed_report, observed_report
    assert "FamilyHistory50\tDialog\tgv_Menu" in observed_report
    observed_script = observed_handoffs.apply()+"\n"+observed_adapter
    stream = list(tokens(observed_script))
    verify(stream,pairs(stream),observed_report.splitlines())
    from ums_scenario.presentation import observed_adapter as instrument_adapter
    observed_packed = observed_handoffs.apply()+"\n"+instrument_adapter(observed_adapter)
    stream = list(tokens(observed_packed))
    verify(stream,pairs(stream),observed_report.splitlines(),packed_script=True)
    stream = list(tokens(observed_packed.replace(condition, "gv_Menu==gv_No")))
    try:
        verify(stream,pairs(stream),observed_report.splitlines(),packed_script=True)
    except ValueError as exc:
        assert "dialog presence tests" in str(exc)
    else:
        raise AssertionError("altered dialog comparison")
    for bad in ("gv_Menu==gv_Yes","Other(gv_Menu)", "gv_Menu!=c_invalidDialogControlId"):
        assert "PresenceWindow50\t" not in make(observed.replace(condition,bad))[1]

for old,new in (("dialog=DialogLastCreated();","dialog=Alias();"),
                ("DialogDestroy(dialog);","dialog=Other();DialogDestroy(dialog);"),
                ("DialogDestroy(dialog);","DialogDestroy(gv_Menu);"),
                ("dialog=DialogLastCreated();","Yield();dialog=DialogLastCreated();")):
    assert old in transient
    assert "RetainedWindow50\t" not in make(recurring+transient.replace(old,new))[1]
for old,new in (("UMSF50_FamilyHistory(1)","true"),("UMSF50_FamilyHistory(2)","true"),
                ("UMSF50_FamilyHistory(3)","true"),("UMSF50_FamilyHistory(0)","true"),
                ("gv_Menu=UMSF50_Publish(","gv_Menu=Missing("),
                ("UMSX_Control(address,id,true)","skip()")):
    assert old in packed
    try:
        check(packed.replace(old,new))
    except ValueError:
        continue
    raise AssertionError(old)
print("PASS retained host and transient sibling, publication and full history verification")

following="""
    DialogCreate(300,120,c_anchorTop,0,10,true);
    gv_Other=DialogLastCreated();
    libNtve_gf_CreateDialogItemLabel(DialogLastCreated(),80,20,c_anchorTop,0,0,StringExternal("a"),Color(100,100,100),false,2.0);
"""
joined="int gv_Other;\n"+recurring.replace("gv_No=DialogControlLastCreated();","gv_No=DialogControlLastCreated();"+following)
assert "RetainedWindow50\t" in make(joined)[1]
for broken in (following.replace("80,20","DialogControlLastCreated(),20"),
               following.replace("gv_Other=","Escape(DialogControlLastCreated());gv_Other="),
               following.replace("DialogCreate(300", "DialogCreate(DialogControlLastCreated()")):
    assert "RetainedWindow50\t" not in make(joined.replace(following,broken))[1]
print("PASS adjacent windows require independent dialog and control cursor barriers")

loop="while (false) {"+following+"}"
conditional=joined.replace(following,loop)
assert "RetainedWindow50\t" in make(conditional)[1]
for bad in ("Escape(DialogControlLastCreated());", "Escape(DialogLastCreated());",
            "gv_Other=DialogLastCreated();"):
    assert "RetainedWindow50\t" not in make(conditional.replace(loop,loop+bad))[1],bad
foreign=conditional+"\nvoid ResetOther(){External(gv_No);}"
assert "RetainedWindow50\t" not in make(foreign)[1]
print("PASS zero-trip cursor fallthrough and foreign member references")

from ums_scenario.frontend.recovery_ast import index
mixed="soundlink gv_intro;\n"+reused
handoffs=Handoffs(mixed)
adapter,report=generate(mixed,("gv_Menu",),("gv_Yes","gv_No"),expanded=True,handoffs=handoffs)
assert "soundlink umsEmptySound;" in adapter and "UMSF50_FamilyHistory(2)" in adapter
assert adapter.index("soundlink umsEmptySound;") < adapter.index("UMSF50_FamilyHistory(2)")
assert not index(handoffs.apply()+"\n"+adapter)["errors"]
print("PASS mixed soundlink and retained family declarations")

# The first checkbox is published via the window variable. The next
# independent window uses an explicit parent as well.
checkbox=joined.replace('libNtve_gf_CreateDialogItemButton(DialogLastCreated(),100,50,c_anchorBottom,0,25,StringExternal("a"),StringExternal("b"),"");',
    'libNtve_gf_CreateDialogItemCheckBox(gv_Menu,100,50,c_anchorBottom,0,25,StringExternal("a"),false);')
checkbox=checkbox.replace("ItemLabel(DialogLastCreated(),80","ItemLabel(gv_Other,80")
checkbox=checkbox.replace("if(lv_selected==gv_Yes){DialogSetVisible(gv_Menu,PlayerGroupAll(),false);}", "")
checkbox=checkbox.replace("else if(lv_selected==gv_No)", "if(lv_selected==gv_No)")
checkbox="trigger gt_Toggle;\n"+checkbox.replace("void InitTriggers(){", """
bool OnToggle(bool a,bool b){
    if(EventDialogControl()==gv_Yes){return true;}
    return false;
}
void InitTriggers(){
    gt_Toggle=TriggerCreate("OnToggle");
    TriggerAddEventDialogControl(gt_Toggle,c_playerAny,c_invalidDialogControlId,c_triggerControlEventTypeChecked);
""")
handoffs=Handoffs(checkbox)
adapter,report=generate(checkbox,("gv_Menu",),("gv_Yes","gv_No"),expanded=True,handoffs=handoffs)
assert "FamilyHistory50\tDialog\tgv_Menu" in report,report
assert "c_triggerControlTypeCheckBox" in adapter
check(handoffs.apply()+"\n"+adapter)
for changed in (checkbox.replace("ItemLabel(gv_Other,80","ItemLabel(gv_Menu,80"),
                checkbox.replace("ItemCheckBox(gv_Menu","ItemCheckBox(gv_Other")):
    assert "RetainedWindow50\t" not in make(changed)[1]
print("PASS retained checkbox history, explicit owner, foreign window rejection")

# Packing instruments the NativeLib call, but must preserve its arguments.
from ums_scenario.presentation import observed_adapter
instrumented=observed_adapter(adapter)
assert "UMSX_libNtve_gf_CreateDialogItemCheckBox(" in instrumented
try:
    check(handoffs.apply()+"\n"+instrumented.replace("UMSX_libNtve_gf_CreateDialogItemCheckBox(", "libNtve_gf_CreateDialogItemCheckBox("))
except ValueError as exc:
    assert "Changed retained constructor" in str(exc)
else:
    raise AssertionError("missing checkbox observer")
check(handoffs.apply()+"\n"+instrumented)
try:
    check(handoffs.apply()+"\n"+instrumented.replace("CreateDialogItemCheckBox(gv_Menu,100","CreateDialogItemCheckBox(gv_Menu,200"))
except ValueError as exc:
    assert "Changed retained constructor" in str(exc)
else:
    raise AssertionError("altered checkbox dimensions")
