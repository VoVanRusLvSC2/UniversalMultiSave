"""Follow the dialog parameter through author wrappers without replaying them."""
from ums_scenario.frontend.recovery_ast import index

source="""
int gv_parent;
int gv_tool;
void First(int style, int panel, fixed w) {
    DialogControlCreate(panel, style);
    if ((style>0) && (panel!=DialogControlLastCreated())) {
        DialogControlSetSize(DialogControlLastCreated(),PlayerGroupAll(),FixedToInt(w),24);
    } else {
        DialogControlSetPosition(DialogControlLastCreated(),PlayerGroupAll(),c_anchorTop,0,10);
    }
    libNtve_gf_SetDialogItemImageType2(DialogControlLastCreated(),false,PlayerGroupAll());
}
void Second(int owner,int style) { First(style,owner,42.0); }
void Make() {
    Second(gv_parent,c_triggerControlTypeImage);
    libNtve_gf_SetDialogItemImage(DialogControlLastCreated(),"test.dds",PlayerGroupAll());
    gv_tool=DialogControlLastCreated();
}
"""


def evidence(text):
    tree=index(text)
    assert not tree["errors"]
    return tree["widgets"]


facts=evidence(source)
assert ["gv_tool","Control","gv_parent"] in facts["widgetOwners"],facts["widgetOwners"]
assert any(s[0]=="gv_tool" for s in facts["registrations"])
assert not any(s[0]=="gv_tool" for s in facts["recipes"])
for change in [
    "Wait(0.5,c_timeGame);",
    "DialogControlCreate(panel,style);",
    "DialogControlDestroy(DialogControlLastCreated());",
    "if (style>0) { TriggerExecute(Get(),true,true); }",
    "if (style>0) { return; }",
    "Second(panel,style);",
    "CheckUserScript();",
]:
    changed=source.replace("    libNtve_gf_SetDialogItemImageType2","    "+change+"\n    libNtve_gf_SetDialogItemImageType2")
    assert not evidence(changed)["registrations"],change
for changed in [
    source.replace("First(style,owner,42.0)","First(style,Other(),42.0)"),
    source.replace("First(style,owner,42.0)","Second(owner,style)"),
    source.replace("panel, style);","panel, style); Wait(0.1,c_timeReal);"),
    source.replace("int style, int panel","int style, int panel, int Wait"),
    source.replace("    gv_tool=","    Wait(0.1,c_timeReal); gv_tool="),
    source+"void F(int Second) {}",
    source+"int FixedToInt(fixed x) { return Other(); }",
    source+"void DialogControlCreate(int x,int y) { Other(); }"
]:
    assert not evidence(changed)["registrations"],changed
print("PASS AST control ownership follows reordered helper parameters, excludes yielding setters, recursion, shadowing and extra creation")

from pathlib import Path
from ums_scenario.analysis.globals import ScriptState
from ums_scenario.analysis.widget_lifetime import helper_diagnostics, observe_widgets

path=Path("Extra.galaxy")
program="// \U0001f7e2\U0001f7e2\n"+source+"void Remove(){DialogControlDestroy(gv_tool);}"
tree=index(program)
line=lambda token: program.count("\n",0,program.index(token))+1
report=helper_diagnostics(path,program,tree)
assert report.splitlines()==[f"ControlHelperBinding\t{path}\tMake\tgv_tool\tSecond\targ 1\tgv_parent"
                            f"\tcall line {line('Second(gv_parent')}\tbinding line {line('gv_tool=')}"],report
files={path:program}
state=ScriptState()
observe_widgets("",files,state)
assert state.observed_widgets["gv_tool"]=="Control"
from ums_scenario.presentation import binding_key
key = binding_key("gv_tool","Control")
assert files[path].count(f'gv_tool=UMSL47_Claim("{key}",true,UMSL47_DialogControlLastCreated());') == 1
for bad in [
    program+"void Other(int DialogControlLastCreated) {}",
    program+"void Other(int DialogControlSetPosition) {}",
    program.replace("Second(gv_parent,", "Second("),
    program.replace("Second(gv_parent,", "Second(1,"),
    program.replace("Second(gv_parent,", "Second(GetPanel(),"),
    program.replace("Second(", "DialogControlSetVisible("),
    program.replace("    gv_tool=", "    Wait(0.1,c_timeReal); gv_tool="),
    program.replace("int panel","fixed panel"),
]:
    assert not evidence(bad)["helperControls"]
    files={path:bad}
    state=ScriptState()
    observe_widgets("",files,state)
    assert "gv_tool" not in state.observed_widgets
    assert "gv_tool=UMSL47_" not in files[path]
print("PASS author helper report and observed include use the same Unicode spans, unsafe getter calls stay unchanged")

opaque=program.replace("Second(gv_parent,", "Second(DialogLastCreated(),")
assert helper_diagnostics(path,opaque,index(opaque)).startswith("ControlHelperOrigin\t")
assert not evidence(opaque)["registrations"]

layout="""// \U0001f331
int[8] gv_buttons;
void MakeButton(int parent,int y) {
    DialogControlCreate(parent,c_triggerControlTypeButton);
    DialogControlSetPosition(DialogControlLastCreated(),PlayerGroupAll(),c_anchorTop,4,9);
    if (parent>0) { /* default */ } else {
        DialogControlSetPosition(DialogControlLastCreated(),PlayerGroupAll(),c_anchorTop,0,y);
    }
}
void Build(int i) {
    MakeButton(gv_parent,i);
    gv_buttons[i]=DialogControlLastCreated();
    MakeButton(gv_parent,2);
    gv_buttons[2]=DialogControlLastCreated();
}
"""
def report_layout(src):
    return helper_diagnostics(path,src,index(src))

report=report_layout(layout)
assert report.count("ControlPositionBranch")==1 and "if line 6" in report,report
assert "2 indexed assignments" in report and "(line 11)" in report and "(line 13)" in report,report
for changed in [
    layout.replace("/* default */","DialogControlSetSize(DialogControlLastCreated(),PlayerGroupAll(),1,2);"),
    layout.replace(",4,9);",",4,y);"),
    layout.replace(",0,y);",",0,8);"),
    layout.replace("    }\n}", "    }\n    DialogControlSetPosition(DialogControlLastCreated(),PlayerGroupAll(),c_anchorTop,0,y);\n}"),
]:
    assert changed!=layout and "ControlPositionBranch" not in report_layout(changed)
print("PASS conditional placement reports one source branch across indexed bindings")

# Deep forwarding must be independent of which call is encountered first.
chain="void Wrap0(int owner,int style) { Second(owner,style); }\n"
for i in range(1,65):
    chain+=f"void Wrap{i}(int owner,int style) {{ int copy=(owner); int local; local=copy; Wrap{i-1}((local),style); }}\n"
deep=source.replace("void Make()",chain+"void Make()").replace("Second(gv_parent,", "Wrap64((gv_parent),")
facts=evidence(deep)
assert facts["helperControls"][0][:4]==["gv_tool","Wrap64",1,"gv_parent"],facts["helperControls"]
assert any(s[0]=="gv_tool" for s in facts["registrations"])
for change in ["local=copy; local=style;", "local=Fetch();", "owner=style; local=owner;",
               "if (style>0) { local=copy; }", "local=copy; Wait(1.0,c_timeGame);"]:
    assert not evidence(deep.replace("local=copy;",change,1))["helperControls"],change
assert not evidence(deep.replace("Wrap0((local)", "Wrap64((local)"))["helperControls"]
print("PASS deep widget wrappers preserve local aliases and reject cycles, writes and delays")

loop=layout[:layout.index("void Build")]+"""
void Build(int i) {
    DialogCreate(200,100,c_anchorTop,0,0,false);
    while (i<8) {
        MakeButton(DialogLastCreated(),i);
        DialogControlSetEnabled(DialogControlLastCreated(),PlayerGroupAll(),true);
        gv_buttons[i]=DialogControlLastCreated();
        i+=1;
    }
}
"""
assert evidence(loop)["helperControls"][0][3]=="#"+str(loop.index("DialogCreate(")),evidence(loop)["helperControls"]
for change in ["DialogCreate(50,50,c_anchorTop,0,0,false);","Wait(1.0,c_timeGame);","Opaque();",
               "MakeButton(DialogLastCreated(),Unknown());"]:
    assert evidence(loop.replace("i+=1;",change+" i+=1;"))["helperControls"][0][3]=="?"
for setter, value in (("DialogSetRenderPriority","550"),("DialogSetChannel","1"),
                      ("DialogSetEnabled","true"),("DialogSetOffscreen","false")):
    operation=f"{setter}(DialogLastCreated(),{value});"
    with_setter=loop.replace("while (i<8)", operation+" while (i<8)")
    expected="#"+str(with_setter.index("DialogCreate("))
    assert evidence(with_setter)["helperControls"][0][3]==expected
    for invalid in (with_setter.replace(operation,f"{setter}(DialogLastCreated());"),
                    with_setter.replace(operation,f"{setter}(DialogLastCreated(),Unknown());"),
                    with_setter+f"void Shadow(int {setter}) {{}}"):
        assert evidence(invalid)["helperControls"][0][3]=="?"
print("PASS indexed children resolve outer dialogs only across stable loop back edges")

preset="void Window() { DialogCreate(200,100,c_anchorTop,0,0,false); }\n"+loop.replace(
    "DialogCreate(200,100,c_anchorTop,0,0,false);","Window(); DialogSetSize(DialogLastCreated(),250,100);")
assert evidence(preset)["helperControls"][0][3]=="#"+str(preset.index("Window();"))
assert evidence(preset+"void Shadow(int Window) {}")["helperControls"][0][3]=="?"

dispatch="""
trigger privateHandle=null;
void Paint(int child) {
    savedChild=child;
    if (privateHandle==null) {
        privateHandle=TriggerCreate("PaintRun");
    }
    TriggerExecute(privateHandle,false,false);
}
bool PaintRun(bool test,bool run) {
    int selected=savedChild;
    DialogControlSetVisible(selected,PlayerGroupAll(),false);
    return true;
}
"""
via=dispatch+loop.replace("while (i<8)", "Paint(i); while (i<8)")
def resolved(src):
    return evidence(src)["helperControls"][0][3]!="?"
assert resolved(via)
for bad in [
    via+"void Extra() { TriggerDestroy(privateHandle); }",
    via.replace("return true;", "Wait(1.0,c_timeGame); return true;"),
    via.replace("return true;", "DialogCreate(1,1,c_anchorTop,0,0,false); return true;"),
    via.replace("PaintRun\"", "Unbound\""),
    via.replace("privateHandle,false,false","privateHandle,false,true"),
    via.replace("selected,PlayerGroupAll()", "Unknown(selected),PlayerGroupAll()"),
]:
    assert bad!=via and not resolved(bad)
print("PASS private dispatch only propagates owner with an exclusive handle and non-yielding setter callback")

legacy=loop.replace("while (i<8)", "IntLoopBegin(1,4); for (; !IntLoopDone(); IntLoopStep())").replace(
    "i+=1;", "i=IntLoopCurrentDeprecated();")
assert resolved(legacy)
for bad in [
    legacy.replace("IntLoopBegin(1,4)", "IntLoopBegin(1)"),
    legacy.replace("IntLoopBegin(1,4)", "IntLoopBegin(Other(),4)"),
    legacy+"int IntLoopCurrentDeprecated() { return Unknown(); }",
    legacy+"void Shadow(int IntLoopStep) {}",
]:
    assert not resolved(bad)
print("PASS SDK loop operations preserve the outer dialog only with matching signatures and safe arguments")

# Every fallthrough arm preserves the creator, including an empty branch.
# A decoration decision must not become part of a replay constructor.
branch = """
    if (PlayerGroupCount(PlayerGroupActive())==1) {
        libNtve_gf_SetDialogItemText(DialogControlLastCreated(),StringExternal("Solo"),PlayerGroupAll());
    } else if (gv_flags[lv_row] && gv_other) {
        DialogControlSetEnabled(DialogControlLastCreated(),PlayerGroupAll(),false);
    } else {}
"""
decorated=source.replace("    gv_tool=", branch+"    gv_tool=")
facts=evidence(decorated)
assert facts["rawControls"][0][1] == "c_triggerControlTypeImage"
_,_,writes,_,_,defaults = next(row for row in facts["controlEffects"] if row[0]=="gv_tool")
assert {"libNtve_gf_SetDialogItemText","DialogControlSetEnabled"} <= set(writes)
assert defaults == ["libNtve_gf_SetDialogItemImage"], defaults
relative = decorated.replace("DialogControlSetEnabled(DialogControlLastCreated(),PlayerGroupAll(),false)",
    "DialogControlSetPositionRelative(DialogControlLastCreated(),PlayerGroupAll(),c_anchorTop,gv_anchor,c_anchorCenter,0,1)")
assert not evidence(relative)["rawControls"]
assert ["gv_tool","Control","gv_parent"] in facts["widgetOwners"],facts["widgetOwners"]
assert any(s[0]=="gv_tool" for s in facts["registrations"])
assert not any(s[0]=="gv_tool" for s in facts["recipes"])
for changed in (
    decorated.replace("PlayerGroupActive()", "UnknownGroup()"),
    decorated.replace("PlayerGroupActive()", "PlayerGroupActive(1)"),
    decorated.replace("lv_row", "Choose()"),
    decorated.replace('StringExternal("Solo")','ReadLabel()'),
    decorated.replace("else {}", "else { Wait(0.5,c_timeGame); }"),
    decorated.replace("else {}", "else { DialogControlCreate(gv_parent,c_triggerControlTypeButton); }"),
    decorated.replace("else {}", "else { gv_alias=DialogControlLastCreated(); }"),
    decorated.replace("else {}", "else { DialogControlDestroy(DialogControlLastCreated()); }"),
    decorated.replace("else {}", "else { return; }"),
    decorated+"int PlayerGroupCount(playergroup g){return 1;}",
):
    assert not any(s[0]=="gv_tool" for s in evidence(changed)["registrations"]),changed
print("PASS conditional decorations preserve the control cursor only across proven branches")
