"""A following grid closes the cursor only on a proven non-empty path."""
from ums_scenario.frontend.recovery_ast import index

source = """
struct Page { int[6] arrow; };
Page gv_menu;
int[6] gv_window;
void Make() {
    int seat;
    int x;
    int y;
    const int dx=1;
    const int width=3;
    const int height=4;
    for(seat=1;seat<6;seat+=1) {
        DialogControlCreate(gv_window[seat],c_triggerControlTypeButton);
        gv_menu.arrow[seat]=DialogControlLastCreated();
        DialogControlSetVisible(DialogControlLastCreated(),PlayerGroupAll(),true);
        x=1;
        for(;((dx>=0 && x<=width)||(dx<0 && x>=width));x+=dx) {
            y=1;
            for(;y<=height;y+=1) {
                DialogControlCreate(gv_window[seat],c_triggerControlTypeImage);
            }
        }
    }
}
"""

def ready(s):
    tree=index(s)
    assert not tree["errors"],tree["errors"]
    facts=tree["widgets"]
    return any(facts["widgetOwners"][i][0]=="gv_menu.arrow[]" for i,*_ in facts["rawControls"])

assert ready(source)
for old,new in (("width=3","width=0"),("height=4","height=0"),("const int dx","int dx"),
                ("y=1;","y=DialogControlLastCreated();"),("y=1;","Wait(0.1,c_timeGame); y=1;"),
                ("y=1;","seat=1;"), ("y<=height","y<=DialogControlLastCreated()"),
                ("gv_window[seat],c_triggerControlTypeImage","gv_window[DialogControlLastCreated()],c_triggerControlTypeImage"),
                ("const int height=4;", "int height=4;"), ("x=1;\n        for","x=5;\n        for")):
    altered=source.replace(old,new)
    assert altered!=source and not ready(altered),new
print("PASS nested grids reject skipped constructors, cursor reads and unstable axes")

literal = """
struct Page { int[6] arrow; };
Page gv_menu;
int[6] gv_window;
void Next(int panel) {
    DialogControlCreate(panel,c_triggerControlTypeImage);
}
void Make(){
    int x;
    DialogControlCreate(gv_window[1],c_triggerControlTypeButton);
    gv_menu.arrow[1]=DialogControlLastCreated();
    x+=1;
    Next(gv_window[1]);
}
"""
assert ready(literal)
assert not ready(literal.replace("x+=1;", "x+=DialogControlLastCreated();"))
assert not ready(literal.replace("Next(gv_window[1]);", "Next(DialogControlLastCreated());"))
assert not ready(literal.replace("DialogControlCreate(panel,", "DialogControlCreate(DialogControlLastCreated(),"))
assert not ready(literal.replace("DialogControlCreate(panel,", "if(false){ DialogControlCreate(panel,").replace("Image);","Image);}"))
dialog=literal.replace("x+=1;","""
    DialogCreate(150,376,c_anchorCenter,-452,-211,true);
    DialogSetVisible(DialogLastCreated(),PlayerGroupAll(),false);
    DialogSetImage(DialogLastCreated(),"border.dds");
    gv_window[2]=DialogLastCreated();
""").replace("Next(gv_window[1]);", "DialogControlCreate(DialogLastCreated(),c_triggerControlTypeImage);")
assert ready(dialog)
assert not ready(dialog.replace("gv_window[2]", "gv_window[DialogControlLastCreated()]"))
assert not ready(dialog.replace('"border.dds"', 'Danger(DialogControlLastCreated())'))
print("PASS literal slots across helpers and dialog setup, cursor reads rejected")
