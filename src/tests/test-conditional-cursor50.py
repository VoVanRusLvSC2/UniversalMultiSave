"""A conditional setter after publication is not a constructor baseline."""
from ums_scenario.analysis.cursor_flow import linked_widgets
from ums_scenario.frontend.recovery_ast import index
source="""
int gv_root;
int gv_item;
trigger gt_init;
bool Match(int p){if(PlayerHandle(p)=="a"){return true;} return false;}
bool Can(int p){return Match(p)==true;}
bool Boot(bool test,bool run){
  DialogCreate(10,20,c_anchorCenter,0,0,false);
  gv_root=DialogLastCreated();
  DialogControlCreate(gv_root,c_triggerControlTypeButton);
  gv_item=DialogControlLastCreated();
  if(Can(1)){
    DialogControlSetEnabled(DialogControlLastCreated(),PlayerGroupAll(),false);
  }
  return true;
}
void InitMap(){gt_init=TriggerCreate("Boot");TriggerAddEventMapInit(gt_init);}
"""

def facts(text):
    tree=index(text)
    assert not tree["errors"]
    return tree["widgets"]


def accepted(text):
    return bool(facts(text)["flowControls"])


w=facts(source)
assert len(w["flowControls"])==1
row,dependencies=w["flowControls"][0]
assert {"Can","Match","PlayerHandle"} <= set(dependencies)
assert w["controlEffects"]==[["gv_item",["DialogControlCreate"],["DialogControlSetEnabled"],[],[],[]]]
assert linked_widgets(w,set())["rawControls"]==[row]
for dep in dependencies:
    assert not linked_widgets(w,{dep})["rawControls"]

# No following statement in the true arm. Check the enclosing continuation.
nested=source.replace("DialogControlCreate(","if(run){DialogControlCreate(").replace("  return true;\n}", "  }\n  return true;\n}")
assert accepted(nested)
assert not accepted(nested.replace("  return true;\n}", "  Consume(DialogControlLastCreated()); return true;\n}"))

for operation in ("DialogControlLastCreated()", "Can(p)", "Foreign(p)", "PlayerStatus(p,p)"):
    assert not accepted(source.replace("PlayerHandle(p)",operation))

for statement in ("DialogControlCreate(gv_root,c_triggerControlTypeLabel);",
                  "Wait(0.1,c_timeGame);", "gv_item=0;"):
    assert not accepted(source.replace("if(PlayerHandle",statement+"if(PlayerHandle"))
assert not accepted(source.replace("All(),false);","All(),Foreign());"))
assert not accepted(source.replace("DialogControlSetEnabled","DialogControlDestroy"))
print("PASS optional cursor writes, nested exits, recursive predicates and linked dependencies")

# Bind all loop slots to a single site. Changing the predicate must not make
# one player's optional update the default for newly recreated buttons.
loop = source.replace("int gv_item;", "int[8] gv_item;").replace(
    "  DialogCreate(", "  int i=0; DialogCreate(").replace(
    "  DialogControlCreate(", "  for(;i<8;i+=1){ DialogControlCreate(").replace(
    "  gv_item=", "  gv_item[i]=").replace("  return true;\n}", "  }\n  return true;\n}")
f = facts(loop)
assert f["slotEffects"]==[[0, "DialogControlCreate", ["DialogControlSetEnabled"], []]]
assert f["controlEffects"][0][0]=="gv_item[]"
assert not accepted(loop.replace("if(PlayerHandle","DialogControlCreate(gv_root,c_triggerControlTypeLabel); if(PlayerHandle"))
assert not accepted(loop.replace("i+=1","i+=Inspect(DialogControlLastCreated())"))
print("PASS optional slot effects keep an empty baseline and verify the loop back edge")
