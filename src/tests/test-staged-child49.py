"""Only a recorded zero-tick factory can qualify a delayed LastCreated read."""
from ums_scenario.analysis.globals import StagedBindings
from ums_scenario.frontend.recovery_ast import index
from ums_scenario.parser.lexer import tokens, pairs
from ums_scenario.verification.staged_children import staged_children, verify_staged

source = """
int gv_widget;
int gv_window;
bool Build(bool cond,bool act){
    libNtve_gf_CreateDialogItemButton(gv_window,50,24,c_anchorLeft,1,1,StringToText(""),StringToText(""),"");
    Wait(0.0,c_timeGame);
    gv_widget=DialogControlLastCreated();
    Wait(0.0,c_timeGame);
    DialogControlSetEnabled(gv_widget,PlayerGroupAll(),false);
    return true;
}
"""
frames = StagedBindings()
frames[5] = ("gt", (("gv_widget",True),))
frames.record(5, [3], [])
def collect(script, captured):
    facts = index(script)["widgets"]
    return staged_children(facts, {"gv_widget":("gv_window",)}, captured, {"gt":"Build"}, {}, {})

route = collect(source, frames)
assert route=={"gv_widget":("gv_window","gt","5","3","libNtve_gf_CreateDialogItemButton")},route
assert not collect(source, {})
assert not collect(source.replace("gv_widget=Dialog", "Wait(0,c_timeGame);gv_widget=Dialog"),frames)
assert not collect(source.replace("return true;", "Copy(gv_widget);return true;"), frames)
assert not collect(source.replace("gv_window,50", "another,50"), frames)
script = """
bool UMSW_Run5(){
    uwHandoffNew=UMSX_libNtve_gf_CreateDialogItemButton(gv_window,50);
    if(uwPc==3){uwHandoffNew=uwHandoff[uwSlot];uwHandoff[uwSlot]=0;uwHandoffResume=true;uwPc=0;}
    else if(uwPc==0){
        uwSlot=UMSW_Park(5,3,uwDelay,gt);
        uwHandoff[uwSlot]=uwHandoffNew;uwHandoffChild[uwSlot]=true;
    }
    if(uwHandoffResume){gv_widget=uwHandoffNew;uwHandoffResume=false;}
    else{gv_widget=DialogControlLastCreated();}
}
bool UMSW_StageUI5(int i,int step){
    if(step==3){
        uwHandoffChild[i]=true;
        uwHandoff[i]=UMSX_libNtve_gf_CreateDialogItemButton(gv_window,50);
        return uwHandoff[i]>0;
    }
}
"""
rows = ["Supported\tControl\tgv_widget\tBuilder stock control. Staged worker verified.",
        "StagedChild49\tControl\tgv_widget\t"+"\t".join(route["gv_widget"])]
built = [("BuilderControl49","Control","gv_widget","gv_window","c_triggerControlTypeButton","Child","constructor")]
def verify(text,evidence):
    stream = list(tokens(text))
    verify_staged([t.text for t in stream],pairs(stream),evidence,built)

verify(script,rows)
projected = script.replace("gv_window,50","gv_window,width",1).replace("gv_window,50","gv_window,uwDataint1[i]").replace(
    "uwHandoffChild[uwSlot]=true;", "uwHandoffChild[uwSlot]=true;uwDataint1[uwSlot]=width;")
verify(projected,rows)
try:
    verify(projected.replace("=width;","=height;"),rows)
except ValueError:
    pass
else:
    raise AssertionError("different saved constructor operand")
for old,new in (("5,3,uwDelay","5,2,uwDelay"),("gv_window,50","other,50"),
                ("gv_widget=uwHandoffNew","other=uwHandoffNew"),("step==3","step==1"),
                ("uwHandoffChild[i]=true","uwHandoffChild[i]=false"),("uwHandoff[uwSlot]=0","")):
    try:
        verify(script.replace(old,new),rows)
    except ValueError:
        continue
    raise AssertionError(old)
try:
    verify(script,rows[:1])
except ValueError:
    print("PASS staged builder requires an exact replay destination and worker step")
else:
    raise AssertionError("missing staged evidence")

image = source.replace(source.splitlines()[4], "    DialogControlCreate(gv_window,c_triggerControlTypeImage);")
position = "DialogControlSetPosition(DialogControlLastCreated(),PlayerGroupAll(),c_anchorTop,x,y);"
image = image.replace("gv_widget=Dialog",position+"gv_widget=Dialog")
images = collect(image,frames)
assert images["gv_widget"][-1]=="DialogControlCreate",images
for bad in (image.replace("x,y","Other(),y"),image.replace("Image","Button"),
            image.replace("PlayerGroupAll()","PlayerGroupSingle(1)")):
    assert not collect(bad,frames)
built=[("BuilderControl49","Control","gv_widget","gv_window","c_triggerControlTypeImage","Child","constructor")]
rows[1]="StagedChild49\tControl\tgv_widget\t"+"\t".join(images["gv_widget"])
worker=script.replace("libNtve_gf_CreateDialogItemButton(gv_window,50)","DialogControlCreate(gv_window,c_triggerControlTypeImage)")
assert collect(image.replace(position,""),frames)==images
default_rows=rows+["StagedDefault49\tControl\tgv_widget\tgv_window"]
verify(worker,default_rows)
for bad in (rows, default_rows+default_rows[-1:], rows+["StagedDefault49\tControl\tgv_widget\tother"]):
    try:
        verify(worker,bad)
    except ValueError:
        continue
    raise AssertionError(bad)
worker=worker.replace("gv_widget=uwHandoffNew","UMSX_"+position.replace("DialogControlLastCreated()","uwHandoffNew")+"gv_widget=uwHandoffNew")
worker=worker.replace("gv_widget=DialogControlLastCreated","UMSX_"+position+"gv_widget=DialogControlLastCreated")
rows.append("StagedPosition49\tControl\tgv_widget\tc_anchorTop\tx\ty")
verify(worker,rows)
for bad in (worker.replace("x,y","x,z",1),worker.replace("x,y","x,z"),worker.replace("TypeImage","TypeLabel"),
            worker.replace("UMSX_"+position,"")):
    try:
        verify(bad,rows)
    except ValueError:
        continue
    raise AssertionError("altered staged placement")

old = image.replace(position, position.replace("DialogControlLastCreated()", "gv_widget"))
assert collect(old,frames)==images
assert not collect(old.replace("Position(gv_widget","Position(other"),frames)
prior_rows=default_rows+["PriorPosition49\tControl\tgv_widget\tc_anchorTop\tx\ty"]
prior=worker.replace("Position(uwHandoffNew,", "Position(gv_widget,").replace(
    "Position(DialogControlLastCreated(),", "Position(gv_widget,")
verify(prior,prior_rows)
for changed,proof in ((worker,prior_rows),(prior,default_rows),(prior,prior_rows+prior_rows[-1:]),
                      (prior.replace("Position(gv_widget","Position(other",1),prior_rows)):
    try:
        verify(changed,proof)
    except ValueError:
        continue
    raise AssertionError("incorrect previous control handoff")
print("PASS previous-handle placement verified independently on both worker paths")

from ums_scenario.compiler.dialogs import project_families
recipe = old.replace("DialogControlCreate(gv_window", """
    DialogCreate(200,100,c_anchorTop,0,0,false);
    gv_window=DialogLastCreated();
    DialogControlCreate(gv_window""").replace("c_anchorTop,x,y","c_anchorTop,2,3")
windows, children, _ = project_families(recipe)
assert "gv_widget" in children, (windows, children)
assert "DialogControlSetPosition" not in windows["gv_window"]
assert "DialogControlSetPosition" not in children["gv_widget"][1]
for bad in (recipe.replace("Position(gv_widget","Position(other"),
            recipe.replace("c_anchorTop,2,3","c_anchorTop,Other(),3"),
            recipe.replace("Wait(0.0","Wait(1.0")):
    assert "gv_widget" not in project_families(bad)[1]
print("PASS UI factories never replay the earlier handle's setter")
