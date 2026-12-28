"""All possible callback targets must preserve the published control."""
from ums_scenario.frontend.recovery_ast import index
from ums_scenario.analysis.cursor_flow import linked_widgets

SOURCE = """
trigger first;
trigger second;
trigger start;
int panel;
int label;
void Dispatch(int player, trigger callback){
    if(player>0){TriggerExecute(callback,true,true);}
}
bool One(bool test,bool run){return true;}
bool Two(bool test,bool run){return true;}
void Another(){Dispatch(2,second);}
bool Start(bool test,bool run){
    DialogCreate(65,30,c_anchorCenter,0,0,true);
    panel=DialogLastCreated();
    libNtve_gf_CreateDialogItemLabel(panel,30,15,c_anchorCenter,0,0,StringToText(""),ColorWithAlpha(0,0,0,0),false,1.0);
    label=DialogControlLastCreated();
    Dispatch(1,first);
    return true;
}
void InitMap(){
    first=TriggerCreate("One");
    second=TriggerCreate("Two");
    start=TriggerCreate("Start");
    TriggerAddEventMapInit(start);
}
"""


def facts(source):
    tree = index(source)
    assert not tree["errors"]
    return tree["widgets"]


widgets = facts(SOURCE)
assert linked_widgets(widgets, set())["rawControls"]
for dep in ("first", "second", "One", "Two", "Dispatch"):
    assert not linked_widgets(widgets, {dep})["rawControls"], dep
for changed in (
    SOURCE.replace("if(player", "callback=first; if(player"),
    SOURCE.replace("if(player", "Escape(callback); if(player"),
    SOURCE.replace("2,second", "2,Unknown()"),
    SOURCE.replace("2,second", "2,null"),
    SOURCE.replace("2,second", "2,second,first"),
    SOURCE.replace("bool One(bool test,bool run){", "bool One(bool test,bool run){Escape(DialogControlLastCreated());"),
    SOURCE.replace("Dispatch(2,second);", "Dispatch(2,second); Escape(second);"),
    SOURCE.replace("Dispatch(2,second);", "Dispatch(2,second); second=null;"),
    SOURCE + 'void EscapeFn(){Escape("Dispatch");}',
    SOURCE + 'void TakeAddress(){Escape(Dispatch);}',
):
    assert not facts(changed)["flowControls"], changed

# A cached safe dispatch must never certify a different callback.
unsafe = SOURCE.replace("bool Two(bool test,bool run){", "bool Two(bool test,bool run){Escape(DialogControlLastCreated());")
assert facts(unsafe)["flowControls"]
assert not facts(unsafe.replace("Dispatch(1,first);", "Dispatch(1,first); Dispatch(2,second);"))["flowControls"]

# Moving the publication inside the dispatcher removes the call-site context.
start = SOURCE.index("    DialogCreate")
end = SOURCE.index("    Dispatch(1,first);")
publication = SOURCE[start:end]
def inside(text):
    text = text.replace("void Another(){Dispatch(2,second);}", "")
    text = text.replace("Dispatch(1,first);", "Dispatch(1,first); Dispatch(2,second);")
    return text.replace(publication, "").replace("    if(player", publication+"    if(player")


assert facts(inside(SOURCE))["flowControls"]
assert not facts(inside(unsafe))["flowControls"]
