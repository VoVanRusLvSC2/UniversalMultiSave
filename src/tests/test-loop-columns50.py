"""Preserve overwritten player rows through the ordinary control graph."""
from xml.etree import ElementTree
import re

from ums_scenario.analysis.globals import scan_scripts
from ums_scenario.analysis.overwritten_controls import retain_controls
from ums_scenario.fields import generate
from ums_scenario.frontend.recovery_ast import index
from ums_scenario.parser.lexer import pairs, tokens
from ums_scenario.verification.live_owners import verify_live_owners


def table(count=5, getter="PlayerGroupLoopCurrentDeprecated"):
    column = """
    libNtve_gf_CreateDialogItemLabel(DialogLastCreated(),150,20,c_anchorLeft,10,(-5+offset),
        StringExternal("txt"), ColorWithAlpha(0,0,0,0),false,2.0);
    gv_columns /* player */ [CURRENT()]=DialogControlLastCreated();
    libNtve_gf_SetDialogItemText(DialogControlLastCreated(),
        (StringExternal("prefix")+TextWithColor(PlayerName(CURRENT()),
        libNtve_gf_ConvertPlayerColorToColor(PlayerGetColorIndex(CURRENT(),false)))),
        PlayerGroupAll());
    DialogControlSetVisible(DialogControlLastCreated(),PlayerGroupAll(),true);
    """.replace("CURRENT", getter)
    return """// non-BMP source offsets 🪟
int gv_host;
int[9] gv_columns;
trigger gt_ready;
void InitGlobals() {
    int i;
    for(i=0;i<9;i+=1) {gv_columns[i]=c_invalidDialogControlId;}
}
bool CreatePage(bool cond,bool act) {
    int offset=1;
    DialogCreate(200,300,c_anchorCenter,0,0,false);
    gv_host=DialogLastCreated();
    PlayerGroupLoopBegin(PlayerGroupActive());
    for (;!PlayerGroupLoopDone();PlayerGroupLoopStep()) {
""" + column * count + """
        offset=(offset+20);
        ;
    }
    PlayerGroupLoopEnd();
    return true;
}
void InitMap(){
    InitGlobals();
    gt_ready=TriggerCreate("CreatePage");
    TriggerAddEventMapInit(gt_ready);
}
"""


for count, getter in ((2, "PlayerGroupLoopCurrent"), (5, "PlayerGroupLoopCurrentDeprecated")):
    source = table(count, getter)
    if count==5:
        source=source.replace("int gv_host;", "int[2] gv_host;").replace("gv_host=", "gv_host[1]=")
    converted = retain_controls({}, source)
    assert not index(converted)["errors"]
    assert converted.count(getter + "()") == source.count(getter + "()")
    assert converted.count("/* player */") == count
    names = re.findall(r"int\[9\] (\w+);", converted)
    assert len(names)==count and names[-1]=="gv_columns", names
    assert re.findall(r"(\w+) /\* player \*/", converted)==names
    assert converted.count("=c_invalidDialogControlId;")==count
    assert retain_controls({}, converted)==converted
    scripts = scan_scripts(ElementTree.Element("TriggerData"), converted, {})
    adapter, report = generate(converted, [], [], expanded=True, scripts=scripts)
    assert all(f"Supported\tControl\t{name}[i0]\t" in report for name in names), report[:1200]
    route = "WindowEdge49" if count==5 else "SplitChild48"
    assert report.count(route + "\tControl\t")==count, report[:760]
    order = [adapter.index(f"UMS_RegisterControl(k,{name}[i0])") for name in names]
    assert order==sorted(order)
    ts=list(tokens(adapter + converted))
    verify_live_owners(ts, pairs(ts), report.splitlines())

source = table()
for change in (
    source + "void Observer(){Use(gv_columns[1]);}",
    source + "int PlayerGroupLoopCurrentDeprecated(){return 1;}",
    source.replace("TextWithColor(", "Unknown(", 1),
    source.replace("PlayerName(", "PlayerName(DialogControlLastCreated()+", 1),
    source.replace("/* player */", "= 0; gv_columns", 1),
    source.replace("offset=(", "Wait(1,0);offset=("),
    source.replace("PlayerGroupLoopStep()", "Next()"),
    source.replace("PlayerGroupActive()", "UnknownGroup()"),
    source.replace("gv_columns /* player */", "if(cond){break;} gv_columns /* player */", 1),
    table(1),
):
    assert "gv_umsColumn50_" not in retain_controls({},change)
assert retain_controls({"other": "void Watch(){Use(gv_columns[1]);}"},source)==source
print("PASS player loop columns, ordered control graph, unchanged cursor reads and ownership guards")
