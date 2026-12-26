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
