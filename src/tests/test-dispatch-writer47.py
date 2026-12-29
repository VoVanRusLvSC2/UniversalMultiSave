from ums_scenario.frontend.recovery_ast import index
from ums_scenario.compiler.dispatch import emit, call, extract

source = """
trigger[8] tasks;
int used;
trigger uxFirst;
trigger second;
void Add(trigger value){used+=1;tasks[used]=value;}
void Begin(){Add(uxFirst); Add(second); Add(null);}
"""
def targets(text):
    return dict(index(text)["state"]["dispatch"]).get("tasks")
assert targets(source)==["second","uxFirst"]
for bad in ["Add(Other());", "Add(tasks[1]);", "Register(Add);", "Add(uxFirst,second);"]:
    assert not targets(source+"void Extra(){"+bad+"}")
assert not targets(source.replace("used+=1;", "value=second;used+=1;"))
table=("tasks",(8,),targets(source))
# The binding decision uses the typed inventory, even with translated
# diagnostics. Keep unrelated entries verbatim, including identical paths.
rows = [("uxFirst", "trigger", []), ("tasks[i0]", "trigger", [("i0", "8")]),
        ("second", "trigger", [])]
diagnostics = ["unrelated", "translated diagnostic", "Partial\ttrigger\ttasks[i0]\tother issue"]
assert extract(rows, source, diagnostics, {}, {1: 1}) == [table]
assert [row[0] for row in rows] == ["uxFirst", "second"]
assert diagnostics[:2] == ["unrelated", "Partial\ttrigger\ttasks[i0]\tother issue"]
assert diagnostics[2].startswith("DispatchArray\t")
code=emit(table)
assert "uxxValue==uxFirst" in code and "uxxId==1" in code
assert "UMS.VerifyError" in call(table,2) and "UMS.Block" in call(table,0)
print("PASS typed trigger-array writer tracks direct targets, rejecting argument mutation and indirect calls")

from ums_scenario.fields import generate
from ums_scenario.templates import Lifecycle
small=source.replace("tasks","gv_tasks").replace("uxFirst","gt_First").replace("second","gt_Second")
a,r=generate(small,[],[],expanded=True,lifecycle=Lifecycle())
assert "DispatchArray\ttrigger\tgv_tasks[i0]\t8 slots, 2 AST targets" in r
assert "UMS_RegisterTrigger(k,gv_tasks[i0])" not in a
assert "UMS_RegisterTrigger(k,gt_First)" in a
assert "UMS_RegisterTrigger(k,gt_Second)" in a
assert "gv_tasks[(uxPos/1)%8]=uxTarget" in a
assert a.count("Invalid trigger table gv_tasks")==3
a,r=generate(small+"void Other(){gv_tasks[2]=TriggerCreate(\"Different\");}",[],[],expanded=True,lifecycle=Lifecycle())
assert "DispatchArray" not in r and "Partial\ttrigger\tgv_tasks" in r
print("PASS small trigger alias arrays preserve membership with separate owner registration")

multi=small.replace("Add(trigger value)", "Add(string label,trigger value,bool enabled)") \
    .replace("Add(gt_First); Add(gt_Second); Add(null);",
             'Add(Name(),gt_First,true); Add("B",gt_Second,false); Add("C",null,true);')
a,r=generate(multi,[],[],expanded=True,lifecycle=Lifecycle())
assert "DispatchArray\ttrigger\tgv_tasks[i0]\t8 slots, 2 AST targets" in r
assert "Name()" not in a and "gv_tasks[(uxPos/1)%8]=uxTarget" in a
for extra in ['Add("x",Choose(),false);','Add("y",gt_First);','Pass(Add);','Add("x",gv_tasks[0],true);']:
    tree=index(multi+"void Extra(){"+extra+"}")
    assert "gv_tasks" not in dict(tree["state"]["dispatch"])
for change in ["value=gt_First;", "Leak(value);"]:
    assert not index(multi.replace("used+=1;",change+"used+=1;"))["state"]["dispatch"]
print("PASS dispatch tables honor the typed argument position across metadata, nulls and multiple calls")


from pathlib import Path
import sys
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from check_dispatch import check
row=next(line for line in r.splitlines() if line.startswith("DispatchArray\t"))
assert check(a,row)=={"slots":8,"targets":2,"cycles":100}
try:
    check(a.replace("uxBits=uxBits|uxBit","uxBits=uxBit"),row)
except ValueError:
    pass
else:
    raise AssertionError("Corrupt packed codec accepted")
print("PASS canonical packed codec round trip x100, alias remapping and missing mask rejection")

from ums_scenario.fields import generate
from ums_scenario.frontend.recovery_ast import index,permanent_triggers
source="""trigger gt_A;
trigger gt_B;
trigger gv_active;
bool ActionA(bool testConds,bool runActions){return true;}
bool ActionB(bool testConds,bool runActions){return true;}
void InitMap(){
 gt_A=TriggerCreate("ActionA");
 gt_B=TriggerCreate("ActionB");
}
void Switch(trigger next){gv_active=next;}
void Start(){
 Switch(gt_A);
 Switch(gt_B);
 Switch(null);
 TriggerExecute(gv_active,true,false);
}
"""
a,r=generate(source,[],[],expanded=True)
row=next(line for line in r.splitlines() if line.startswith("DispatchArray\t"))
assert check(a,row)=={"slots":1,"targets":2,"cycles":100}
assert "UMS_RegisterTrigger(k,gv_active)" not in a
assert "gv_active=uxTarget;" in a
assert "Invalid trigger table gv_active" in a
direct=source.replace("Switch(gt_A);","gv_active=gt_A;").replace("Switch(gt_B);","gv_active=gt_B;").replace("Switch(null);","gv_active=null;").replace("void Switch(trigger next){gv_active=next;}","")
a,r=generate(direct,[],[],expanded=True)
assert check(a,row)=={"slots":1,"targets":2,"cycles":100}
for bad in [
    source+"void Leak(){TriggerDestroy(gv_active);}",
    source+"void Leak(){TriggerDestroy(gt_A);}",
    source+"void Leak(){Switch(Factory());}",
    source+"void Leak(){gv_active=TriggerCreate(\"Extra\");}",
    source+"void Leak(){Opaque(gv_active);}",
    source+"void Leak(trigger gv_active){gv_active=gt_A;}",
    direct+"void Leak(){Opaque(gv_active=gt_A);}",
    direct+"trigger gv_other;void Leak(){gv_other=gt_B;gv_active=gv_other;}",
]:
    code,report=generate(bad,[],[],expanded=True)
    assert "DispatchArray\ttrigger\tgv_active\t" not in report,report
print("PASS direct and helper scalar trigger dispatch x100 with null, owner destruction and alias escape")

from ums_scenario.fields import generate
from ums_scenario.frontend.recovery_ast import index,permanent_triggers
source="""trigger gt_A;
trigger gt_B;
struct gs_Job {
 trigger lv_open;
 trigger lv_close;
 int lv_flag;
};
gs_Job[9] gv_jobs;
bool ActionA(bool testConds,bool runActions){return true;}
bool ActionB(bool testConds,bool runActions){return true;}
void InitMap(){
 gt_A=TriggerCreate("ActionA");
 gt_B=TriggerCreate("ActionB");
}
void Switch(trigger next,int i,trigger last){if(i<9){gv_jobs[i].lv_open=next;gv_jobs[i].lv_close=last;}}
void Start(){
 Switch(gt_A,1,gt_B);
 Switch(gt_B,2,gt_A);
 Switch(null,3,null);
 TriggerExecute(gv_jobs[1].lv_close,true,false);
}
"""
a,r=generate(source,[],[],expanded=True)
rows=[line for line in r.splitlines() if line.startswith("DispatchArray\t")]
assert len(rows)==2,r
for row in rows:
    assert check(a,row)=={"slots":9,"targets":2,"cycles":100}
for leak in [
    "gv_jobs[1]=gv_jobs[0];", "Opaque(gv_jobs[1]);", "TriggerDestroy(gv_jobs[2].lv_open);",
    "Opaque(gv_jobs);", "Opaque(Switch);", "TriggerDestroy(gt_A);"
]:
    code,report=generate(source+"void Extra(){"+leak+"}",[],[],expanded=True)
    assert "DispatchArray" not in report,(leak,report)
print("PASS record trigger slots from distinct parameters x100, whole-record writes and escapes rejected")
