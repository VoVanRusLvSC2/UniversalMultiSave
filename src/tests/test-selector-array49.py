"""Alias cells must keep their owner across fresh IDs and reject ambiguous sources."""
import re
import quickjs

from ums_scenario.compiler.ui_candidates import Candidate, Origin
from ums_scenario.compiler.selector_arrays import render
from ums_scenario.frontend.recovery_ast import index
from ums_scenario.presentation import binding_key

source = """
int[2][2][2] gv_choices;
int gv_first;
int gv_second;
bool Handler(bool conditions,bool actions){
    int i;
    gv_choices[0][0][0]=gv_first;
    gv_choices[1][1][1]=gv_second;
    gv_choices[i][1][0]=c_invalidDialogControlId;
    if(EventDialogControl()==gv_choices[EventPlayer()][1][i]){return true;}
    return false;
}
"""
def evidence(code):
    return index(code)["widgets"]["selectorArrays"]

assert evidence(source)==[["gv_choices[][][]",["gv_first","gv_second"],[
    ["Handler","gv_choices[EventPlayer()][1][i]"]]]], evidence(source)
for extra in ("Leak(gv_choices[0]);","gv_choices[0][1][0]=Make();",
              "Copy(gv_choices[0][0][1]);","gv_choices[1][1][1]+=1;"):
    assert not evidence(source.replace("return false;",extra+"return false;")),extra

path="gv_choices[i0][i1][i2]"
body=render(path,(("i0","2"),("i1","2"),("i2","2")),("gv_first","gv_second"))
assert not index(source+body)["errors"]
js=re.sub(r"^bool (\w+)\(([^)]*)\)",lambda m:
          "function "+m[1]+"("+re.sub(r"\b(?:string|int) ","",m[2])+")",body,flags=re.M)
js=re.sub(r"^(\s+)(?:string|int) ",r"\1let ",js,flags=re.M)
vm=quickjs.Context()
vm.eval("""
let gv_first=11,gv_second=12,c_invalidDialogControlId=-1;
let gv_choices=Array.from({length:2},()=>Array.from({length:2},()=>[0,-1]));
let bank=new Map(),errors=[];
function UMS_SaveInt(k,v){bank.set(k,v)}
function UMS_LoadInt(k){return bank.get(k)||0}
function DataTableSetString(_,k,v){errors.push([k,v])}
function IntToString(i){return String(i)}
function check(value){if (!value)throw Error("selector mismatch")}
"""+js)
key=binding_key(path,"Control")
first=binding_key("gv_first","Control")
second=binding_key("gv_second","Control")
vm.eval("""
let run=UMSF49_Selector@key;
bank.set("@aChild",2);bank.set("@bChild",2);
for(let i=0;i<100;i++){
    gv_choices[0][0][0]=gv_first;gv_choices[1][1][1]=gv_second;
    check(run(0));
    gv_choices[0][0][0]=gv_second;gv_choices[1][1][1]=0;
    check(run(1));
    gv_first+=10;gv_second+=10;
    check(run(2));
    check(gv_choices[0][0][0]===gv_first && gv_choices[1][1][1]===gv_second);
    check(gv_choices[0][1][1]===-1 && gv_choices[0][1][0]===0);
}
check(!errors.length);
bank.set("@aChild",1);check(!run(1));
bank.set("@aChild",2);bank.delete("@key_0_0_0");check(!run(1));
gv_first=gv_second;check(!run(0));
gv_choices[0][0][0]=9999;check(!run(0));
""".replace("@key",key).replace("@a",first).replace("@b",second))
print("PASS selector arrays x100 fresh IDs, invalid/zero cells, absent owner, missing bank and ambiguous handles")


from ums_scenario.verification.selector_arrays import verify_selectors
from ums_scenario.parser.lexer import tokens, pairs

rows = [f"SelectorArray49\tControl\t{path}\tgv_first,gv_second\t2,2,2",
        f"Supported\tControl\t{path}\tClick selector.",
        f"SelectorClick49\tControl\t{path}\tgt\tHandler\tgv_choices[EventPlayer()][1][i]\t1"]
built = [(0,0,t,0,"c_triggerControlTypeButton","Child","") for t in ("gv_first","gv_second")]
packed = body+"""
void UMS_AutoSave(){if(!UMSF49_Selector@key(0)){return;}}
bool UMS_AutoCheckFields(){if(!UMSF49_Selector@key(1)){return false;}}
bool UMSX_Prepare(){UMSX_EndLayout();if(!UMSF49_Selector@key(2)){return false;}}
""".replace("@key",key)

def verify(script):
    stream = list(tokens(script))
    verify_selectors([t.text for t in stream],pairs(stream),rows,built)

verify(packed)
for a,b in (("UMSX_EndLayout();",""),("UMSX_EndLayout();","UMSX_EndLayout;"),
            ("void UMS_AutoSave()", "void UMS_AutoSave(){} void UMS_AutoSave()"),
            ("slot==3","slot==9"),("return false;", "return true;"),("gv_first","gv_second"),("i2<2","i2<1"),
            ("Selector"+key+"(2)","Selector"+key+"(1)")):
    try:
        verify(packed.replace(a,b))
    except ValueError:
        continue
    raise AssertionError(a)
print("PASS packed selector requires exact owner, bounds and post-layout phase")

from types import SimpleNamespace
from ums_scenario.compiler.selector_arrays import bind_windows
from ums_scenario.analysis.ui_graph import UIGraph

def admit(owners=("button",), order=("art","button"), stage=7, foreign=(), local=False, lifetime=True, released=False):
    graph=UIGraph()
    graph.selectors["selection[i0]"]=((),owners)
    graph.built={"art":("image","window","Child"),"button":("button","window","Child")}
    report=[Candidate(Origin.BUILDER, "window", "Builder evidence"),
            "StagedChild49\tControl\tart\twindow\tworker\t1\t3\tDialogControlCreate",
            f"StagedChild49\tControl\tbutton\twindow\tworker\t1\t{stage}\tbutton"]
    candidates={"window":(["art","button"],[("button","selection[]")])}
    lines=[]
    if released:
        report.append("BuilderControl49\tControl\tart\twindow\timage\tChild\tDialogControlDestroy")
    if lifetime and local:
        report.append("DialogLifetime\tDialog\twindow\tPrivate constructor, 2 children, explicit absence")
    bind_windows({} if local else candidates,graph,{"window":"create"},{"window"} if local else set(),{"art":(),"button":()},
                 [(k,"Control",()) for k in order], SimpleNamespace(include_names=set(foreign)),report,lines,{"window":["art","button"]} if local else {})
    return graph.private_windows

assert admit()=={"window":("art","button")}
assert not admit(owners=("other",))
assert not admit(stage=2)
assert not admit(order=("button","art"))
assert not admit(foreign=("DialogControlDestroy",))
print("PASS ordered selector window requires closed ownership, stage order and matching factories")

assert admit(local=True)=={"window":("art","button")}
assert not admit(local=True,lifetime=False)
assert not admit(local=True,released=True)
assert not admit(local=True,stage=2)
assert not admit(local=True,order=("button","art"))
print("PASS ordered private children require lifetime and matching stage order")
