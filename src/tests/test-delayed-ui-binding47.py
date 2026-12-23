"""Replay the actual builder, including static setters before the ID assignment."""
import quickjs
from ums_scenario.fields import dialog_families

source = """
int gv_panel;
int gv_label;
void Show() {
    DialogCreate(500,400,c_anchorCenter,0,0,true);
    DialogSetImageVisible(DialogLastCreated(),false);
    DialogSetFullscreen(DialogLastCreated(),true);
    DialogSetRenderPriority(DialogLastCreated(),550);
    gv_panel=DialogLastCreated();
    DialogControlCreate(DialogLastCreated(),c_triggerControlTypeLabel);
    libNtve_gf_SetDialogItemStyle(DialogControlLastCreated(),"Caption",PlayerGroupAll());
    gv_label=DialogControlLastCreated();
    Reward();
}
"""
windows,children,closed=dialog_families(source)
assert "gv_panel" in windows
assert closed=={"gv_panel":["gv_label"]},closed
assert children["gv_label"][0]=="gv_panel"
vm=quickjs.Context()
vm.eval("""
let gv_panel=0,gv_label=0,seq=0,parent=0,child=0,caption="",full=false,background=true;
const c_anchorCenter=1,c_triggerControlTypeLabel=2;
function DialogCreate(){parent=++seq;}
function DialogLastCreated(){return parent;}
function DialogControlLastCreated(){return child;}
function DialogSetImageVisible(p,v){if(p!==parent)throw Error();background=v;}
function DialogSetRenderPriority(p,v){if(p!==parent||v!==550)throw Error();}
function DialogSetFullscreen(p,v){if(p!==parent)throw Error();full=v;}
function DialogControlCreate(p,t){if(p!==parent||t!==2)throw Error();child=++seq;}
function PlayerGroupAll(){return 1;}
function libNtve_gf_SetDialogItemStyle(c,s,p){if(c!==child||p!==1)throw Error();caption=s;}
function Reward(){throw Error("repeated reward");}
""")
vm.eval("function build(){"+windows["gv_panel"]+"} function rebuild(){"+children["gv_label"][1]+"}")
for _ in range(100):
    assert vm.eval("build();gv_panel===parent && gv_label===child && full && !background && caption==='Caption'")
    assert vm.eval("caption='';gv_label=0;rebuild();gv_label===child && caption==='Caption' && gv_panel===parent")
for step in ["Wait(0.0,c_timeGame);","Reward();","DialogSetVisible(other,PlayerGroupAll(),true);",
             "DialogSetImage(DialogLastCreated(),SideEffect());","if (flag){Reward();}"]:
    assert not dialog_families(source.replace("    gv_panel=",step+" gv_panel="))[0],step
for step in ["Wait(0.0,c_timeGame);","Reward();","DialogControlSetVisible(other,PlayerGroupAll(),true);"]:
    assert not dialog_families(source.replace("    gv_label=",step+" gv_label="))[1],step
assert not dialog_families(source+"void DialogSetFullscreen(int d,bool f){Reward();}")[0]
assert not dialog_families(source.replace('"Caption"', "SideEffect()"))[1]
assert not dialog_families(source.replace("550", "DialogGetWidth(20)"))[0]
assert not dialog_families("int c_looksConstant;"+source.replace("550","c_looksConstant"))[0]
print("PASS delayed dialog and label bindings x100 preserve static setters, reject aliases, waits and side effects")
