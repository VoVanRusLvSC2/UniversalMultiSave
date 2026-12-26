"""Prove indexed GUI ownership across author helper calls."""
from ums_scenario.frontend.recovery_ast import index
from ums_scenario.compiler.live_owners import resolve
from ums_scenario.fields import generate

source = """
int[4] gv_host;
int[4] gv_other;
int[3][4] gv_child;
void Add(int panel, int row, int col) {
    DialogControlCreate(panel,c_triggerControlTypeImage);
    gv_child[col][row]=DialogControlLastCreated();
}
void Build(int i,int j) {
    DialogCreate(200,100,c_anchorTop,0,0,false);
    gv_host[i]=DialogLastCreated();
    Add(gv_host[i],i,j);
}
"""
fields={"gv_host[i0]":"Dialog","gv_child[i0][i1]":"Control"}
dims={"gv_host[i0]":[("i0",4)],"gv_child[i0][i1]":[("i0",3),("i1",4)]}
expected={"gv_child[i0][i1]":"gv_host[i1]"}
assert resolve(index(source),fields,dims)==expected
assert resolve(index(source+"void Again(int r,int c){Add(gv_host[r],r,c);}"),fields,dims)==expected
assert not resolve(index(source+"void Again(int r,int c){Add(gv_host[r],c,r);}"),fields,dims)
assert not resolve(index(source.replace("Add(gv_host[i],i,j);","Add(gv_host[i],i,j+1);")),fields,dims)
assert not resolve(index(source),fields,dims,{"Add"})
assert not resolve(index(source),fields,dims,{"gv_host"})
assert not resolve(index(source),fields,{**dims,"gv_host[i0]":[("i0",3)]})
for bad in ("Add(gv_other[i],i,j);","Add(gv_host[j],i,j);","Add(gv_host[i],j,j);",
            "Add(gv_host[i],i++,j);","Add(gv_host[i],i,Unknown());"):
    assert not resolve(index(source.replace("Add(gv_host[i],i,j);","Add(gv_host[i],i,j);"+bad)),fields,dims),bad
for bad in ("panel=0;", "row+=1;", "row++;", "++row;"):
    assert not resolve(index(source.replace("DialogControlCreate(",bad+"DialogControlCreate(")),fields,dims),bad
assert not resolve(index(source+'string callback="Add";'),fields,dims)
code, report=generate(source,(),(),expanded=True)
assert "LiveOwnerCheck\tControl\tgv_child[i0][i1]\tgv_host[i1]" in report,report[:500]
assert not index(code)["errors"]
print("PASS parameter owner permutation, ambiguous call, selector mutation, shadowing and bounds")

scalar = source.replace("int[4] gv_host;", "int gv_host;").replace("gv_host[i]", "gv_host")
scalar = scalar.replace("int col)", "int col, text caption, color tint)").replace(
    "Add(gv_host,i,j);", 'Add(gv_host,i,j,StringExternal("Score"),Color(100,50,0));')
def scalar_route(script):
    return resolve(index(script),{"gv_host":"Dialog","gv_child[i0][i1]":"Control"},dims)
assert scalar_route(scalar)=={"gv_child[i0][i1]":"gv_host"}
for bad in (scalar.replace("StringExternal","BuildAnother"),scalar.replace("50,0","i++,0"),
            scalar+'text StringExternal(string key){return null;}',
            scalar.replace("Color(100,50,0)", "Color(100,50,0,1)")):
    assert not scalar_route(bad)
print("PASS scalar parent with localized and color operands rejects impure and shadowed arguments")

repeat = """
int gv_host;
int[5] gv_buttons;
void Add(int panel,int slot){
    DialogControlCreate(panel,c_triggerControlTypeButton);
    gv_buttons[slot]=DialogControlLastCreated();
    DialogControlFadeTransparency(gv_buttons[slot],PlayerGroupAll(),0.0,100.0);
}
void Setup(){
    Add(gv_host,2);
    gv_buttons[2]=DialogControlLastCreated();
}
"""
def invalid(text):
    return "gv_buttons[]" in index(text)["widgets"]["invalidWrites"]
assert not invalid(repeat)
for bad in (repeat.replace("slot){","slot){Wait(0.0,c_timeGame);"),repeat.replace("[2]","[3]"),repeat.replace("slot){","slot){slot+=1;"),
            repeat.replace("slot){","slot){if(slot==1){return;}"),
            repeat.replace("Add(gv_host,2);","Add(gv_host,2);Other();"),
            repeat.replace("0.0,100.0","Other(),100.0"),
            repeat.replace("gv_buttons[slot],","gv_buttons[1],")):
    assert invalid(bad),bad
print("PASS caller handoff requires same slot, intact cursor and unconditional helper publication")
