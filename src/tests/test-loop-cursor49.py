"""An editor integer loop may replace the cursor before a previous assignment escapes."""
from ums_scenario.frontend.recovery_ast import index

source="""
int gv_window;
int[3] gv_buttons;
void Build(){
    DialogCreate(500,400,c_anchorCenter,0,0,true);
    gv_window=DialogLastCreated();
    DialogControlCreate(DialogLastCreated(),c_triggerControlTypeButton);
    gv_buttons[2]=DialogControlLastCreated();
    IntLoopBegin(1,5);
    for(;!IntLoopDone();IntLoopStep()){
        DialogControlCreate(DialogLastCreated(),c_triggerControlTypeImage);
    }
    IntLoopEnd();
}
"""

def captured(text):
    tree=index(text)
    assert not tree["errors"]
    rows=tree["widgets"]
    return any(rows["widgetOwners"][i][0]=="gv_buttons[]" for i,*_ in rows["rawControls"])

assert captured(source)
for old,new in (("1,5","5,1"), ("1,5","1,n"), ("IntLoopStep","Other"),
                ("IntLoopEnd","Other"), ("!IntLoopDone","IntLoopDone"),
                ("DialogControlCreate(DialogLastCreated(),c_triggerControlTypeImage)",
                 "Use(DialogControlLastCreated())")):
    assert not captured(source.replace(old,new)),new
assert not captured(source+"void IntLoopBegin(int a,int b){}")

from ums_scenario.compiler.live_owners import split_indexed_children
from ums_scenario.fields import generate

pair=source.replace("    IntLoopBegin", """
    DialogControlCreate(DialogLastCreated(),c_triggerControlTypeButton);
    gv_buttons[1]=DialogControlLastCreated();
    IntLoopBegin""")
def projection(body):
    owners={"gv_buttons[i0]":"gv_window"}
    kinds={"gv_buttons[i0]":"c_triggerControlTypeButton"}
    report=[]
    split_indexed_children(index(pair),owners,kinds,{"gv_window":body},
                          {"gv_window":(body,0,len(pair))},report)
    return report

recipe=pair.split("{",1)[1].split("IntLoopBegin")[0]
assert projection(recipe)
assert not projection(recipe.replace("[1]","[2]"))
assert not projection(recipe.replace("[1]","[0]"))
assert not projection(recipe.replace("[2]","[0]").replace("[1]","[2]").replace("[0]","[1]"))
code,report=generate(pair,(),(),expanded=True)
assert "Supported\tControl\tgv_buttons[i0]" in report
assert "ProjectedChild48\tControl\tgv_buttons[i0]\tgv_window" in report
assert not index(code)["errors"]

from ums_scenario.verification.live_owners import verify_live_owners
from ums_scenario.parser.lexer import tokens, pairs
assert "ProjectedSlots49\tControl\tgv_buttons[i0]\tgv_window\t2,1" in report
def verify(script):
    stream=list(tokens(script+pair))
    verify_live_owners(stream,pairs(stream),report.splitlines())

verify(code)
try:
    verify(code.replace("gv_buttons[2]","gv_buttons[0]"))
except ValueError as exc:
    assert "projection order" in str(exc)
else:
    raise AssertionError("Changed slot accepted")

optional=source.split("IntLoopBegin")[0]+"""
    for(; n>0; n-=1){
        DialogControlCreate(DialogLastCreated(),c_triggerControlTypeImage);
        Use(DialogControlLastCreated());
    }
    DialogControlCreate(DialogLastCreated(),c_triggerControlTypeLabel);
}
"""
assert captured(optional)
for old,new in (("n>0","DialogControlLastCreated()>0"),
                ("n>0","Unknown()>0"),
                ("n-=1){","n-=1){Use(DialogControlLastCreated());"),
                ("DialogControlCreate(DialogLastCreated(),c_triggerControlTypeLabel);",
                 "Use(DialogControlLastCreated());")):
    assert not captured(optional.replace(old,new)),new
