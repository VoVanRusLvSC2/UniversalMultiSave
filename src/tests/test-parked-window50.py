from ums_scenario.fields import generate
from ums_scenario.compiler.displaced import Handoffs
from ums_scenario.waits import wait_worker
from ums_scenario.compiler.frames import frame_io
from ums_scenario.parser.lexer import tokens, pairs
from ums_scenario.verification.builder_surfaces import verify

body = """// Actions
if (!runActions) {return true;}
Wait(0.1,c_timeGame);
DialogCreate(350,120,c_anchorTop,0,10,true);
Wait(0.0,c_timeGame);
gv_Menu=DialogLastCreated();
Wait(0.0,c_timeGame);
return true;"""
source = """int gv_Menu;
trigger gt_Panel;
void InitGlobals(){gv_Menu=c_invalidDialogId;}
bool gt_Panel_Func(bool testConds,bool runActions){
""" + body + """
}
void Hide(){DialogSetVisible(gv_Menu,PlayerGroupAll(),false);}
void gt_Panel_Init(){gt_Panel=TriggerCreate("gt_Panel_Func");TriggerAddEventMapInit(gt_Panel);}
void InitTriggers(){gt_Panel_Init();}
void InitMap(){InitGlobals();InitTriggers();}
"""
staging = {}
worker,count,fields = wait_worker("gt_Panel",body,1,source,staging=staging)
runtime = frame_io({1:("gt_Panel",worker,count,fields)},[],staging=staging)
def make(script=source, workers=runtime):
    return generate(script,("gv_Menu",),(),expanded=True,handoffs=Handoffs(script,workers))

adapter,report = make()

assert "Supported\tDialog\tgv_Menu\tParked startup window." in report

def check(text, rows=report, packed=True):
    stream = list(tokens(text))
    verify(stream, pairs(stream), rows.splitlines(), packed_script=packed)

check(adapter, packed=False)
full = adapter + runtime
check(full)
for before, after in (
    ("UMSW_Park(1,2,", "UMSW_Park(1,3,"),
    ("uwHandoffChild[uwSlot]=false", "uwHandoffChild[uwSlot]=true"),
    ("uwHandoff[i]=DialogCreate(350", "uwHandoff[i]=DialogCreate(351"),
    ("UMSX_DialogDestroy(gv_Menu);", ""),
    ('UMS_SaveInt(k+"Life",1)', 'UMS_SaveInt(k+"Life",2)'),
    ("gv_Menu!=c_invalidDialogId", "gv_Menu>0"),
):
    assert before in full, before
    try:
        check(full.replace(before, after))
    except ValueError:
        continue
    raise AssertionError(before)

for variant in (
    source + "void Reset(){InitGlobals();}",
    source + "void Take(){int alias=gv_Menu;}",
    source + "void Destroy(){DialogDestroyAll();}",
    source + "void Attach(){DialogControlCreate(gv_Menu,c_triggerControlTypeLabel);}",
    source.replace("Wait(0.0", "Wait(0.5"),
    source.replace("TriggerAddEventMapInit(gt_Panel);", ""),
    source.replace("350,", "351,"),
):
    assert "ParkedWindow50\t" not in make(variant)[1]
assert "ParkedWindow50\t" not in make(workers=runtime+worker)[1]
# A plan can decline an ambiguous owner. Existing claims in an archive
# must still fail if a second definition of that worker appears.
try:
    check(full + worker)
except ValueError:
    pass
else:
    raise AssertionError("duplicate parked worker passed packed verification")

# Execute generated preparation and retirement with a strict handle registry.
import re
import quickjs
from ums_scenario.presentation import binding_key
from ums_scenario.templates import galaxy

key = binding_key("gv_Menu","Dialog")
vm = quickjs.Context()
vm.eval("""
let k='key', live=false, life='1', gv_Menu=-1, c_invalidDialogId=-1;
let c_anchorTop=1, seq=0, dialogs=new Set(), registered=0, errors=0;
function UMS_LoadBool(){return live;}
function UMS_LoadInt(){return Number(life);}
function libA55E0401_gf_GuiGet(){return life;}
function DataTableSetString(){errors++;}
function DialogCreate(){dialogs.add(++seq);return seq;}
function DialogLastCreated(){return seq;}
function UMS_RegisterDialog(k,id){registered=id;}
function UMSX_DialogDestroy(id){if(!dialogs.delete(id))throw Error("stale handle");}
function DialogSetVisible(){throw Error("leaked owner");}
""")
for name in ("UMSX_UI"+key, "UMSX_Retire"+key):
    fn = re.search("void "+name+r"\(\) \{.*?\n\}", adapter, re.S)[0]
    vm.eval(fn.replace("void ", "function "))
vm.eval(galaxy("ParkedLife50").replace("bool UMSF50_ParkedLife(string key)",
        "function UMSF50_ParkedLife(key)").replace("string life=", "let life="))
prepare = next(line for line in adapter.splitlines() if "else if" in line and "UMSX_Retire"+key in line)
vm.eval("function prepare(){if(UMSF50_ParkedLife(k)){"+prepare+"}}")
for _ in range(100):
    vm.eval("live=true;life='2';prepare();registered=gv_Menu;prepare();")
    assert vm.eval("dialogs.size===1 && registered===gv_Menu && gv_Menu===seq")
    vm.eval("live=false;life='1';prepare();prepare();")
    assert vm.eval("dialogs.size===0 && registered===0 && gv_Menu===-1 && errors===0")
vm.eval("life='2';prepare();life='';prepare();live=true;life='1';prepare();")
assert vm.eval("errors===3 && dialogs.size===0 && seq===100")
