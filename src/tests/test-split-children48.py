"""A builder must not leave the dynamic tail child alive without a handle."""
from widget_vm48 import widget_vm, install, install_slot_checks
from ums_scenario.fields import generate
from ums_scenario.presentation import binding_key
from ums_scenario.parser.lexer import tokens, pairs
from ums_scenario.verification.live_owners import verify_live_owners


source="""int gv_win;
int[9] gv_item;
void Build(int i){
    DialogCreate(200,20,c_anchorCenter,0,0,false);
    gv_win=DialogLastCreated();
    libNtve_gf_CreateDialogItemLabel(DialogLastCreated(),100,20,c_anchorCenter,0,0,StringToText("Shop"),Color(100,100,100),false,0.0);
    gv_item[i]=DialogControlLastCreated();
}"""
owner=binding_key("gv_win","Dialog")
code,report=generate(source,[],[],expanded=True)
assert "SplitChild48" in report and "LiveControl48" in report
assert "Supported\tControl\tgv_item[i0]" in report
assert "BuilderControl49\tControl\tgv_item[i0]\tgv_win\tc_triggerControlTypeLabel\tRaw48" in report
assert "libNtve_gf_CreateDialogItemLabel" not in code
assert "Shop" not in code
stream=list(tokens(code))
assert verify_live_owners(stream,pairs(stream),report.splitlines())==1

vm=widget_vm("int umsl47DialogEpoch;\nbool UMSL47_DialogSurface")
install_slot_checks(vm)
from widget_vm48 import install_dialog_registry
install_dialog_registry(vm,builder=True)
vm.eval("""
let gv_win=0,gv_item=Array(9).fill(0),textById=new Map(),created=0;
const c_invalidDialogControlId=0,c_triggerControlTypeLabel=3;
function DialogControlGetType(id){if(!pictures.has(id))throw Error("stale handle");return 3}
function UMS_RegisterControl(key,id){UMSX_Key(key,0,id)}
function UMSX_StockLayout47(id,fixed){
 if(!fixed || pictures.get(id)!==gv_win)throw Error("unexpected split layout");
 UMSX_StockPosition47(id);
}
function UMSX_CheckStockLayout47(key,id,fixed){
 if(!fixed || pictures.get(id)!==gv_win || reverse.get(key)!==id)throw Error("unexpected split readback");
}
function UMS_LoadString(k){return bank.get(k)}
function DialogSetVisible(){}
function UMSX_DialogControlCreate(panel,type){
 if(!engine.has(panel)||type!==3)throw Error("invalid factory");
 created++;pictures.set(++seq,panel);return seq
}
function UMSX_Control(key,id,save){
 if(pictures.get(id)!==gv_win)throw Error("foreign child");
 if(save){bank.set(key,textById.get(id));bank.set(key+"Seats48",1);}else textById.set(id,bank.get(key));
}
function check(v){if(!v)throw Error("split child")}
""")
for fn in ("UMSX_UI"+owner,"UMSF48_LiveOwner","UMSF48_SaveRaw","UMSF48_CheckRaw",
           "UMSF48_PrepareRaw","UMS_AutoSave","UMS_AutoPrepareFields","UMS_AutoCheckFields"):
    start=code.index(" "+fn+"(")
    install(vm,code[code.rfind("\n",0,start)+1:code.index("\n}",start)+2])
vm.eval("""
const key="%sLive";
for(let run=0;run<100;run++){
    gv_win=DialogCreate();
    for(let i of [1,5]){
        gv_item[i]=UMSX_DialogControlCreate(gv_win,3);
        reverse.set("control"+i,gv_item[i]);
        textById.set(gv_item[i],i===5?"":"label "+run);
    }
    bank.clear();UMS_AutoSave();captureWindows();
    DialogDestroy(gv_win);gv_win=0;gv_item.fill(0);reverse.clear();textById.clear();
    bank.set(key,false);check(!UMS_AutoCheckFields(false,true));
    check(errors.pop()[0]==="UMS.Block" && engine.size===0);
    bank.set(key,true);check(UMS_AutoCheckFields(false,true));
    const before=created;
    UMS_AutoPrepareFields();UMS_AutoPrepareFields();
    check(engine.size===1 && pictures.size===2 && created===before+2);
    check(textById.get(gv_item[1])==="label "+run && textById.get(gv_item[5])==="");
    gv_item[3]=UMSX_DialogControlCreate(gv_win,3);
    UMS_AutoPrepareFields();
    check(pictures.size===2 && !gv_item[3] && errors.length===0);
    DialogDestroy(gv_win);gv_item.fill(0);
}
"""%owner)
print("PASS indexed child x100, fresh parent, empty label, missing owner, future slot and repeated restore")

# The runtime now journals writeout configuration. Both variants must
# produce exactly the same allocation-only code exercised above. Neither
# may replay a constructor or claim an exact character cursor.
for duration in ("0.0", "1.5"):
    animated, details = generate(source.replace("false,0.0", "true," + duration), [], [], expanded=True)
    def allocation(script):
        start = script.index("int UMSF48_PrepareRaw(")
        return script[start:script.index("\n}",start)+2]
    assert allocation(animated) == allocation(code)
    assert "UMSF49_Built(k,0,0,c_triggerControlTypeLabel,true,true)" not in animated
    assert "gv_item[i0]=UMSF48_PrepareRaw" in animated
    assert "SplitChild48" in details and "Animated text may restart" in details
    assert "Partial\tControl\tgv_item[i0]" in details
print("PASS indexed writeout uses identical split repair and reports approximate playback")

for program in (source+"int gv_copy;void Copy(){gv_copy=gv_item[1];}",
                source.replace("gv_item[i]=", "i=DialogControlLastCreated();gv_item[i]=")):
    _,report=generate(program,[],[],expanded=True)
    assert "SplitChild48" not in report
print("PASS no split for escaped handles or repeated handoffs")

call="UMSX_UI"+owner+"();"
for altered in [code.replace(call,""),code.replace(call,call+call),
                code.replace("UMSF49_Built(k,0,0,c_triggerControlTypeLabel,true,true)", "true"),
                code.replace("UMSF49_Built(k,gv_item[i0]", "UMSF49_Built(k,gv_item[0]"),
                code.replace('true,"'+owner+'")','true,"foreign")')]:
    assert altered!=code
    stream=list(tokens(altered))
    try:
        verify_live_owners(stream,pairs(stream),generate(source,[],[],expanded=True)[1].splitlines())
    except ValueError:
        continue
    raise AssertionError("invalid parent factory accepted")
print("PASS packed owner must run once before its children and match the saved dialog key")

# Keep all earlier anonymous artwork. Only the certified final allocation
# and its journalled setters are moved out of the parent constructor.
art='libNtve_gf_CreateDialogItemLabel(DialogLastCreated(),10,20,c_anchorCenter,0,0,StringToText("Title"),Color(100,100,100),false,0.0);'
decorated=source.replace("gv_win=DialogLastCreated();","gv_win=DialogLastCreated();"+art)
decorated=decorated.replace("gv_item[i]=", "DialogControlSetVisible(DialogControlLastCreated(), PlayerGroupAll(), false);gv_item[i]=")
rebuilt,manifest=generate(decorated,[],[],expanded=True)
assert "SplitChild48" in manifest and "Title" in rebuilt and "Shop" not in rebuilt
assert rebuilt.count("libNtve_gf_CreateDialogItemLabel(")==1
print("PASS preserved static artwork and removed only the certified dangling child")

# Two child allocations happen in another function and share a window.
# An astral character and a comment before creation must not shift the
# proof relative to the generated builder span.
siblings = """// 🪐
int gv_win;
int[9] gv_item;
int[9] gv_close;
void Setup(){
    /* 🪐 */ DialogCreate(200,20,c_anchorCenter,0,0,false);
    gv_win=DialogLastCreated();
}
void Build(int i){
    libNtve_gf_CreateDialogItemLabel(gv_win,10,10,c_anchorCenter,0,0,StringToText(""),Color(100,100,100),false,0.0);
    gv_item[i]=DialogControlLastCreated();
    libNtve_gf_CreateDialogItemButton(gv_win,10,10,c_anchorCenter,0,0,StringToText(""),StringToText("Close"),"");
    gv_close[i]=DialogControlLastCreated();
}
"""
reconstructed,rows=generate(siblings,[],[],expanded=True)
assert rows.count("SplitChild48")==2,rows
assert reconstructed.count(call)==1
stream=list(tokens(reconstructed))
assert verify_live_owners(stream,pairs(stream),rows.splitlines())==2
print("PASS one owner for two separate child sites, UTF-16 and comment offsets")
