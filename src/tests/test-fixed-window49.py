from ums_scenario.frontend.recovery_ast import index
source="""trigger gt_Init;
int gv_window;
int gv_child;
void NewPanel(){
    DialogCreate(480,240,c_anchorTop,30,40,false);
    DialogSetVisible(DialogLastCreated(),PlayerGroupAll(),false);
}
bool Boot(bool testIt,bool runIt){
    if (!runIt) {return true;}
    NewPanel();
    gv_window=DialogLastCreated();
    return true;
}
void InitTrigger(){
 gt_Init=TriggerCreate("Boot");
 TriggerAddEventMapInit(gt_Init);
}
void InitMap(){InitTrigger();}
void Add(){
    DialogControlCreate(gv_window,c_triggerControlTypeImage);
    gv_child=DialogControlLastCreated();
}
"""
from ums_scenario.fields import generate
code,r=generate(source,(),(),expanded=True)
from ums_scenario.verification.live_owners import verify_live_owners
from ums_scenario.parser.lexer import tokens,pairs
def check(c):
 stream=list(tokens(c))
 verify_live_owners(stream,pairs(stream),r.splitlines())
check(code)
packed=code.replace("DataTableSetString(true,error,", "DataTableSetString(true,UMSX_TableKey(error),")
assert packed!=code
check(packed)
assert "FixedWindow49\tDialog\tgv_window" in r
for src in (source.replace("NewPanel();","Wait(1.0,c_timeGame); NewPanel();"),
            source.replace("TriggerAddEventMapInit(gt_Init);","TriggerAddEventMapInit(gt_Init);TriggerExecute(gt_Init,true,false);"),
            source+"void F(){DialogDestroy(gv_window);}",
            source+"void F(){DialogDestroy(DialogLastCreated());}",
            source+"void F(){Other(gv_window);}"):
    assert "FixedWindow49\t" not in generate(src,(),(),expanded=True)[1]
for bad in (packed.replace("UMSX_TableKey(error)", "UMSX_TableKey(other)", 1),
            packed.replace("UMSX_TableKey(error)", "error", 1),
            code.replace("layoutdialog_", "bad"),code.replace("FixedSurface(k,gv_window","FixedSurface(k,other"),
            code.replace('FixedSurface("A','FixedSurface("B')):
    try:
        check(bad)
    except ValueError:
        continue
    raise AssertionError("unverified surface")
print("PASS startup surface trigger, layout, release and field binding")

from widget_vm48 import install
from ums_scenario.templates import galaxy
import quickjs

vm=quickjs.Context()
install(vm,galaxy("FixedWindow49"))
vm.eval("""
let layout="", x=30,y=40,anchor=1,relative=0,full=false,live=true,valid=true,error;
const libA55E0401_gf_GuiGet=k=>k=="layoutdialog_key"?layout:"0 1 480 240 1 30 40";
const UMS_LoadBool=k=>live,UMSF49_WindowRecord=k=>valid;
const StringWord=(s,n)=>s.split(" ")[n-1],StringToInt=Number;
const DialogIsFullscreen=id=>full,DialogGetRelativeDialog=id=>relative;
const DialogGetOffsetX=id=>x,DialogGetOffsetY=id=>y,DialogGetAnchor=id=>anchor;
function DataTableSetString(_,e,s){error=e}
function test(ok,before=false){
 error="";
 if(UMSF49_FixedSurface("key",1,before)!==ok || error!==(ok?"":before?"UMS.Block":"UMS.VerifyError"))
    throw Error("surface");
}
for(let i=0;i<100;i++){
 layout="0 absolute"; test(true,true);test(true);
 x=0;test(false);x=30;relative=1;test(false);relative=0;
 layout="1 absolute";test(false);full=true;test(true);full=false;
 layout="unknown";test(false,true);
 layout="0 absolute";valid=false;test(false,true);valid=true;
 live=false;test(false,true);live=true;
}
""")
print("PASS absolute and fullscreen window checks x100 with damaged payloads")

borrow = """
void Make(int kind,int parent){
    DialogControlCreate(parent,kind);
}
void Populate(){
    int slot;
    slot=gv_window;
    Make(c_triggerControlTypeImage,slot);
}
"""
def proof(extra):
    text=source+extra
    facts=index(text)["widgets"]
    return facts["fixedBorrows"],facts["windowEffects"]

assert proof(borrow)[0],proof(borrow)
for broken in (borrow.replace("parent,kind);","parent,kind); DialogDestroy(parent);"),
               borrow.replace("slot=gv_window;", "slot=gv_window; Other(slot);"),
               borrow.replace("slot=gv_window;", "slot=gv_window; slot=0;"),
               borrow.replace("int slot;", "").replace("void Populate()", "int slot; void Populate()")):
    assert not proof(broken)[0],proof(broken)
print("PASS startup window local borrow and invalid escape paths")

mixed=borrow+"void Leak(){int x;x=gv_window; Other(x);}"
assert not proof(mixed)[0]
for extra,expected in [(borrow,True),(mixed,False)]:
    generated,report=generate(source+extra,(),(),expanded=True)
    assert ("FixedWindow49\tDialog\tgv_window" in report)==expected,report[:500]
    stream=list(tokens(generated))
    verify_live_owners(stream,pairs(stream),report.splitlines())
print("PASS fixed window survives only fully proven alias chains")

direct=borrow.replace("slot=gv_window;", "").replace("Image,slot","Image,gv_window")
assert proof(direct)[0]
assert not proof(direct+"void Leak(){Other(gv_window);}")[0]
assert not proof(direct.replace("parent,kind);","parent,kind); Other(parent);"))[0]
assert not proof(direct.replace("c_triggerControlTypeImage,gv_window","gv_window,2"))[0]
print("PASS direct constructor borrows, argument orientation and other escapes")
