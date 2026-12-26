"""A projected image must target the button in the same grid cell on every seat."""
from widget_vm48 import widget_vm, install
from ums_scenario.analysis.ui_graph import UIGraph, grid_key
from ums_scenario.templates import galaxy
from ums_scenario.verification.graph_controls import built_controls

source="""int gv_win;
int[9][7] gv_button;
int[9][7] gv_lock;
void Build(int i,int j){
    DialogCreate(200,20,c_anchorCenter,0,0,false);
    gv_win=DialogLastCreated();
    libNtve_gf_CreateDialogItemButton(gv_win,70,70,c_anchorTopLeft,0,0,StringToText(""),StringToText(""),"");
    gv_button[i][j]=DialogControlLastCreated();
    libNtve_gf_CreateDialogItemImage(gv_win,70,70,c_anchorTopLeft,0,0,StringToText(""),"lock.dds",c_triggerImageTypeNormal,false,Color(100,100,100),c_triggerBlendModeNormal);
    gv_lock[i][j]=DialogControlLastCreated();
    DialogControlSetPositionRelative(gv_lock[i][j],PlayerGroupAll(),c_anchorCenter,gv_button[i][j],c_anchorCenter,0,0);
}"""

image, button = "gv_lock[i0][i1]", "gv_button[i0][i1]"
def check(src, width=7):
    graph = UIGraph()
    raw = {button:"c_triggerControlTypeButton",image:"c_triggerControlTypeImage"}
    report = [f"SplitChild48\tControl\t{x}\tgv_win" for x in raw]
    report.append(f"Partial\tControl\t{image}\tRecreate image")
    rows = [(x,"Control",[("i0",9),("i1",width if x==button else 7)]) for x in raw]
    built_controls(src,report,graph,raw,{},set(),rows=rows)
    return graph.grid_anchors

assert check(source)=={image:button}
assert not check(source,6)
assert not check(source.replace("gv_button[i][j],c_anchor","gv_button[j][i],c_anchor"))
assert not check(source.replace("PlayerGroupAll()", "PlayerGroupSingle(2)"))
assert not check(source+"""
void Move(){DialogControlSetPosition(gv_lock[1][1],PlayerGroupAll(),c_anchorCenter,0,0);}
""")
assert grid_key(button).endswith('+"_"+IntToString(i0)+"_"+IntToString(i1)')
vm=widget_vm("int umsl47DialogEpoch;\nbool UMSL47_DialogSurface")
text=galaxy("GraphControl49")
install(vm,text[text.index("bool UMSF49_CheckSibling"):text.index("bool UMSF49_ArtworkLabel")])
vm.eval("""
const c_maxPlayers=4;
function UMS_LoadString(k){return bank.get(k)||""}
function check(v){if(!v)throw Error("cell binding")}
for(let i=1;i<=100;i++){
    bank.set("aRaw48",4); bank.set("bRaw48",3);
    bank.set("aSeats48",14);
    for(let p=1;p<=3;p++){
        bank.set("au"+p+"rel","b");
        bank.set("au"+p+"pos","center");
    }
    check(UMSF49_GridAnchor("a","b",0,true));
    table.set("UMS.key.b",i);
    check(UMSF49_GridAnchor("a","b",i,false));
    check(!UMSF49_GridAnchor("a","b",i+1,false));
    bank.set("au2rel","other");
    check(!UMSF49_GridAnchor("a","b",0,true));
    bank.set("au2rel","b");bank.set("bRaw48",1);
    check(!UMSF49_GridAnchor("a","b",0,true));
    bank.set("aRaw48",1);
    check(UMSF49_GridAnchor("a","b",0,false));
}
""")
print("PASS grid sibling identity, 100 rebindings, three seats, missing and crossed targets")

from ums_scenario.frontend.recovery_ast import index
alias=source+"""
void Change(int i,int j){
    int selected;
    selected=c_invalidDialogControlId;
    selected=gv_lock[i][j];
    libNtve_gf_SetDialogItemImage(selected,"new",PlayerGroupSingle(EventPlayer()));
    libNtve_gf_SetDialogItemDesaturated(selected,true,PlayerGroupAll());
}
"""
def evidence(src):
    return next(row for row in index(src)["widgets"]["controlEffects"] if row[0]=="gv_lock[][]")
assert check(alias)=={image:button}
assert set(evidence(alias)[2])=={"DialogControlSetPositionRelative",
    "libNtve_gf_SetDialogItemImage","libNtve_gf_SetDialogItemDesaturated"}
for unsafe in ("Wait(1.0,c_timeGame);","Escaped(selected);","selected=gv_lock[j][i];","gv_win=selected;"):
    assert not check(alias.replace("selected=gv_lock[i][j];","selected=gv_lock[i][j];"+unsafe)),unsafe
print("PASS local artwork transfers propagate setters and reject suspension, aliasing and escape")
