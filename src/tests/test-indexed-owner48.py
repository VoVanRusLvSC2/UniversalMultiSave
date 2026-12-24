"""Indexed live controls must use the exact window axes from their AST."""
from ums_scenario.fields import generate
from ums_scenario.frontend.recovery_ast import index
from ums_scenario.parser.lexer import tokens, pairs
from ums_scenario.verification.live_owners import verify_live_owners
from ums_scenario.verification.selections import verify_selections


source = """
int[4] gv_host;
int[4][3] gv_item;
int gv_selected;
void Create(int w){
    DialogCreate(w,100,c_anchorTop,0,0,false);
    DialogSetImageVisible(DialogLastCreated(),false);
}
void Build(int i,int j){
    Create(77);
    gv_host[i]=DialogLastCreated();
    DialogControlCreate(gv_host[i],c_triggerControlTypeButton);
    gv_item[i][j]=DialogControlLastCreated();
}
void Pick(int i,int j){gv_selected=gv_item[i][j];}
"""


def check(text, projection=None):
    script, report = generate(text, [], [], expanded=True)
    links = [line.split("\t") for line in report.splitlines() if line.startswith("LiveOwnerCheck")]
    if projection is None:
        assert not links, links
        return
    assert [row[-1] for row in links] == [projection], links
    assert script.count("UMSF48_LiveOwner(k,gv_item[i0][i1]," + projection + ",") == 3
    assert ",gv_item[slot0][slot1]," + projection.replace("[i", "[slot") + ")" in script
    preflight = script.split("bool UMS_AutoCheckFields(")[1]
    assert preflight.index("if (gv_item[i0][i1]>0)") < preflight.index('k="A')
    assert not index(script)["errors"]
    stream = list(tokens(script))
    ends = pairs(stream)
    assert verify_live_owners(stream, ends, report.splitlines()) == 1
    assert verify_selections(stream, ends, report.splitlines()) == 1


check(source, "gv_host[i0]")
check(source.replace("Build(int i,int j){", "Build(int j){ int i=0;"), "gv_host[i0]")
# The dialog may follow the inner axis and can be larger than the control grid.
check(source.replace("gv_host[i]", "gv_host[j]"), "gv_host[i1]")
matrix = source.replace("int[4] gv_host", "int[3][4] gv_host").replace("gv_host[i]", "gv_host[j][i]")
check(matrix, "gv_host[i1][i0]")
for change in [
    "int i;"+source.replace("Build(int i,int j)", "Build(int j)"),
    source.replace("int[4] gv_host", "int[3] gv_host"),
    source.replace("gv_host[i],", "gv_host[i+1],"),
    source.replace("gv_item[i][j]=", "gv_item[i][i]="),
    source.replace("    gv_item", "    i+=1; gv_item"),
    source.replace("    gv_item", "    Wait(0.1,c_timeGame); gv_item"),
    source.replace("    DialogSetImageVisible", "    Unknown(); DialogSetImageVisible"),
    source.replace("    DialogSetImageVisible", "    DialogCreate(1,1,1,1,1,true); DialogSetImageVisible"),
    source + "void Replace(){gv_host[0]=Other();}",
    source + "void Drop(){DialogDestroy(gv_host[0]);}",
    source + "void Shadow(int gv_host){}",
    source + source[source.index("void Build"):source.index("void Pick")].replace("Build","Build2").replace("gv_host[i]","gv_host[j]"),
]:
    check(change)
print("PASS projected dialog arrays, permutations, decoded selection indices and conflicting origins")
