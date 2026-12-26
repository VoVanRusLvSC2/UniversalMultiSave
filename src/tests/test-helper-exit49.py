"""An inner cursor may hide an outer one only after an unconditional handoff."""
from ums_scenario.frontend.recovery_ast import index

create = 'libNtve_gf_CreateDialogItemLabel(gv_win,80,40,c_anchorCenter,0,0,StringToText(""),Color(100,100,100),false,0.0);'
read = "gv_other=DialogControlLastCreated();"


def proven(optional, final, actual="true"):
    source = f"""
int gv_win;
int gv_pic;
int gv_other;
void Maybe(bool flag){{{optional}}}
void End(){{{final}}}
void Build(){{
    libNtve_gf_CreateDialogItemImage(gv_win,80,40,c_anchorTopLeft,0,0,StringToText(""),"frame.dds",c_triggerImageTypeNormal,false,Color(100,100,100),c_triggerBlendModeNormal);
    gv_pic=DialogControlLastCreated();
    Maybe({actual});
    End();
    {read}
}}
"""
    tree=index(source)
    assert not tree["errors"]
    return any(row[0]=="gv_pic" for row in tree["widgets"]["controlEffects"])


branch="if(flag){"+create+read+"}"
assert proven(branch,create+read)
assert proven(branch+"else{"+create+"}",read)
assert not proven(branch,read)
assert not proven("if(flag){"+read+create+"}",create)
assert not proven(branch, "if(true){"+create+"}")
assert not proven(branch, "return;"+create)
assert not proven("Other();"+branch,create)
assert not proven(branch,create,"EventDialogControl()==DialogControlLastCreated()")
assert not proven(branch,create.replace("80","Other()"))
print("PASS conditional helper chains, early returns, opaque arguments and cursor reads")

def indexed(extra, update, declaration=""):
    text=declaration+"""
int gv_parent;
int[8] gv_icons;
void Paint(unit u){
    int slot;
    slot=UnitGetOwner(u);
    if(slot>0){"""+update+"""}
}
void Refresh(unit u){ Paint(u); }
void Build(unit u,int i){
    libNtve_gf_CreateDialogItemImage(gv_parent,80,40,c_anchorTopLeft,0,0,StringToText(""),"frame.dds",c_triggerImageTypeNormal,false,Color(100,100,100),c_triggerBlendModeNormal);
    gv_icons[i]=DialogControlLastCreated();
    Refresh(u);
    """+extra+"""
}
"""
    tree=index(text)
    assert not tree["errors"]
    return any(row[0]=="gv_icons[]" for row in tree["widgets"]["controlEffects"])

paint='libNtve_gf_SetDialogItemImage(gv_icons[slot],"icon",PlayerGroupAll());'
assert indexed("",paint)
for call in (paint.replace("gv_icons[slot]","DialogControlLastCreated()"),
             paint.replace('"icon"', 'Unknown()'), "Wait(1.0,c_timeGame);"+paint,
             "Refresh(u);"+paint, paint.replace(",PlayerGroupAll()","")):
    assert not indexed("",call),call
assert not indexed("DialogControlLastCreated();",paint)
print("PASS indexed helper effects, nested implicit reads, recursion, waits and unknown calls")
