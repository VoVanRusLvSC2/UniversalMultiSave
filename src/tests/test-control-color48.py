"""An immutable tint preserves the native constructor cursor."""
from ums_scenario.frontend.recovery_ast import index

source="""int gv_button;
int gv_window;
void Create(){
    DialogCreate(480,240,c_anchorCenter,0,0,true);
    gv_window=DialogLastCreated();
    libNtve_gf_CreateDialogItemButton(DialogLastCreated(),90,50,c_anchorCenter,0,0,StringToText(""),StringToText(""),"");
    gv_button=DialogControlLastCreated();
    libNtve_gf_SetDialogItemColor(DialogControlLastCreated(),Color(0,100,25.1),PlayerGroupAll());
}
"""
def candidates(script):
    tree=index(script)
    assert not tree["errors"]
    return tree["widgets"]["rawControls"]

assert len(candidates(source))==1
assert len(candidates(source.replace("Color(0,100,25.1)", "ColorWithAlpha(0,100,25,60)")))==1
for change in (source.replace("25.1","SideEffect()"), source.replace("25.1","25,0"),
               source.replace("PlayerGroupAll()", "Audience()"),
               "color Color(int a,int b,fixed c){return ColorWithAlpha(0,0,0,0);}\n"+source):
    assert not candidates(change)
print("PASS native control tint accepts literal SDK colors only and rejects nested constructors and shadowed calls")
