"""Exactly one button per loop cell across complementary setup branches."""
from ums_scenario.frontend.recovery_ast import index
from ums_scenario.fields import generate

source="""
struct Menu { int[4] windows; int[4] buttons; };
Menu gv_ui;
void Build(int width){
    int i;
    const int step=1;
    i=0;
    for (;i<4;i+=step){
        DialogCreate(width,20,c_anchorTop,0,0,false);
        gv_ui.windows[i]=DialogLastCreated();
        if (i<2){
            DialogControlCreate(DialogLastCreated(),c_triggerControlTypeButton);
            gv_ui.buttons[i]=DialogControlLastCreated();
        } else {
            DialogControlCreate(DialogLastCreated(),c_triggerControlTypeButton);
            gv_ui.buttons[i]=DialogControlLastCreated();
        }
    }
}
"""

def inspect(text):
    tree=index(text)
    assert not tree["errors"]
    return tree["widgets"]

facts=inspect(source)
assert len(facts["exclusiveSeats"])==1
assert all(p=="gv_ui.windows[]" for key,kind,p in facts["widgetOwners"] if kind=="Control")
marker="LiveControl48\tControl\tgv_ui.buttons[i0]"
assert marker in generate(source,[],[],expanded=True)[1]
for old,new in (("step=1","step=0"),("const int step","int step"),
                ("if (i<2){","if (i<2){ i+=1;"),
                ("else {","else { DialogCreate(width,50,c_anchorTop,0,0,false);"),
                ("else {","else { Unknown();"),
                ("else {","else { gv_ui.buttons[i]=DialogControlLastCreated();")):
    changed=source.replace(old,new)
    inspect(changed)
    assert marker not in generate(changed,[],[],expanded=True)[1],new
print("PASS exclusive counted UI branches, changed index, second window and escaping calls")

guarded="""
int[3] gv_icons;
int[3] gv_other;
void Disable(int item){
    if(item!=c_invalidDialogControlId){
        DialogControlSetEnabled(item,PlayerGroupAll(),false);
    }
}
void BuildItems(){
    int i;
    for(i=0;i<3;i+=1){
        DialogControlCreate(42,c_triggerControlTypeImage);
        gv_icons[i]=DialogControlLastCreated();
        if(i==1){
            Disable(gv_other[i]);
        }
        DialogControlCreate(42,c_triggerControlTypeButton);
    }
}
"""
def raw(text):
    facts=inspect(text)
    return {facts["widgetOwners"][row[0]][0] for row in facts["rawControls"]}
assert "gv_icons[]" in raw(guarded)
for replacement in ("Disable(DialogControlLastCreated());", "i+=1;", "break;", "Unknown();"):
    assert "gv_icons[]" not in raw(guarded.replace("Disable(gv_other[i]);",replacement)),replacement
print("PASS conditional setter before sibling, including break and borrowed cursor rejection")
