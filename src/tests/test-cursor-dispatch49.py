"""Only a closed, library-private trigger can take over a UI cursor."""
from ums_scenario.frontend.recovery_ast import index
from ums_scenario.analysis.registered_effects import isolated_effects

src = """
trigger next;
int gv_panel;
int[4] gv_images;
void init(){
    next=TriggerCreate("Tick");
}
bool Start(bool testConds,bool runActions){
    DialogCreate(320,180,c_anchorCenter,0,0,true);
    gv_panel=DialogLastCreated();
    libNtve_gf_CreateDialogItemImage(gv_panel,32,32,c_anchorCenter,0,0,StringToText(""),"x",c_triggerImageTypeNormal,false,Color(100,100,100),c_triggerBlendModeNormal);
    gv_images[3]=DialogControlLastCreated();
    DialogControlFadeTransparency(gv_images[1],PlayerGroupAll(),0.1,50.0);
    TriggerEnable(next,true);
    TriggerExecute(next,true,false);
    return true;
}
bool Tick(bool testConds,bool runActions){
    if(!runActions){return true;}
    libNtve_gf_CreateDialogItemLabel(gv_panel,20,20,c_anchorCenter,0,0,StringToText(""),Color(100,100,100),false,2.0);
    return true;
}
"""
def facts(source):
    tree=index(source)
    assert not tree["errors"]
    return tree["widgets"]

proof=facts(src)
assert len(proof["dispatchControls"])==1, proof["dispatchControls"]
assert "gv_images[]" in isolated_effects(proof,[])
assert "gv_images[]" not in isolated_effects(proof,["TriggerEnable(next,false);"])
assert "gv_images[]" not in isolated_effects(proof,["Tick(false,true);"])
for altered in (
    src.replace("if(!runActions)", "int id=DialogControlLastCreated(); if(!runActions)"),
    src.replace("next=TriggerCreate", "next=null; next=TriggerCreate"),
    src.replace("TriggerEnable(next,true);","Escape(next);"),
    src.replace("TriggerExecute(next", "Escape(DialogControlLastCreated()); TriggerExecute(next"),
    src.replace("if(!runActions)", "Unknown(); if(!runActions)"),
    src.replace("Label(gv_panel,20","Label(DialogControlLastCreated(),20"),
    src.replace("Tick(bool testConds", "Missing(bool testConds"),
):
    assert not facts(altered)["dispatchControls"], altered
print("PASS private cursor dispatch, foreign writes, callback and argument escapes")
