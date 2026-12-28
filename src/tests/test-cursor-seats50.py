"""A loop can decorate the same published control differently for every seat."""
from ums_scenario.frontend.recovery_ast import index
from ums_scenario.analysis.object_registry import ObjectRegistry

source = """
int gv_frame;
int gv_button;
bank[17] gv_bank;
trigger gt_init;
int Choice(int player){return BankValueGetAsInt(gv_bank[player],"Shop","Intro");}
bool Boot(bool test,bool run){
    int i;
    playergroup group;
    if(!run){return true;}
    DialogCreate(10,20,c_anchorCenter,0,0,false);
    gv_frame=DialogLastCreated();
    libNtve_gf_CreateDialogItemButton(gv_frame,150,40,c_anchorCenter,0,0,StringToText(""),StringToText("Click"),"");
    gv_button=DialogControlLastCreated();
    if(run){
        group=PlayerGroupActive();
        for(i=1;i<=PlayerGroupCount(group);i+=1){
            if(Choice(i)!=0){
                libNtve_gf_SetDialogItemTooltip(DialogControlLastCreated(),StringExternal("A"),PlayerGroupSingle(i));
            }else{
                DialogControlSetEnabled(DialogControlLastCreated(),PlayerGroupSingle(i),false);
            }
        }
    }
    DialogControlCreate(gv_frame,c_triggerControlTypeButton);
    return true;
}
void InitMap(){
    gt_init=TriggerCreate("Boot");
    TriggerAddEventMapInit(gt_init);
}
"""


def inspect(script, outside=()):
    tree=index(script)
    assert not tree["errors"]
    return ObjectRegistry.registered(tree["widgets"],set(outside)).describe("Control","gv_button")


row=inspect(source)
assert row["stage"]=="typed", row
for name in ("libNtve_gf_SetDialogItemTooltip","DialogControlSetEnabled"):
    assert name in row["writes"] and name not in row["baseline"],row
for shadow in ("Choice","PlayerGroupSingle","DialogControlLastCreated","BankValueGetAsInt","PlayerGroupCount"):
    assert inspect(source,[shadow])["stage"]!="typed",shadow
for bad in ("Wait(1,c_timeGame);","gv_button=0;","Use(DialogControlLastCreated());",
            "DialogControlCreate(gv_frame,c_triggerControlTypeButton);","Foo();","return false;"):
    actual=inspect(source.replace("if(Choice",bad+"if(Choice"))
    # A new allocation or an early return can independently end cursor use.
    # Neither case may attribute the following writes to the original button.
    if bad.startswith(("DialogControlCreate", "return")):
        assert "libNtve_gf_SetDialogItemTooltip" not in (actual.get("writes") or []),bad
    else:
        assert actual["stage"]!="typed",bad
assert inspect(source.replace("return BankValue", "Wait(1,c_timeGame);return BankValue"))["stage"]!="typed"
print("PASS conditional seat decoration, dependency closure and zero-iteration defaults")
