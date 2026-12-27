"""Indexed updates can retire several columns before selecting a caption."""
from ums_scenario.frontend.recovery_ast import index
from ums_scenario.fields import generate
from ums_scenario.templates import galaxy
from ums_scenario.parser.lexer import pairs, tokens
from ums_scenario.verification.live_owners import verify_live_owners


def label(name, caption):
    return f"""
    libNtve_gf_CreateDialogItemLabel(gv_window[i],120,40,c_anchorTop,4,0,
        {caption},Color(20*100/255,0,100),false,2.0);
    {name}[i]=DialogControlLastCreated();
"""


base = galaxy("RetainDialogControl") + """
int[5] gv_window;
int[5] gv_first;
int[5] gv_second;
fixed[5] gv_cost;
void Show(int i){
    DialogCreate(200,100,c_anchorCenter,0,0,false);
    gv_window[i]=DialogLastCreated();
""" + label("gv_first", 'StringToText("Start")') + label("gv_second", 'StringToText("More")') + """
}
void Update(int i,int j){
    UMSL47_HideDialogControl(gv_first[i]);
    UMSL47_HideDialogControl(gv_second[i]);
    if (PlayerGroupPlayer(PlayerGroupActive(),1)==i) {
        gv_cost[i]=((PlayerGetPropertyFixed(i,1)-gv_cost[i])/6400.0);
""" + label("gv_first", "FixedToText(gv_cost[i],0)") + """
    }
    else {
""" + label("gv_first", 'StringExternal("str")') + """
    }
""" + label("gv_second", 'StringToText("Future")') + """
    if(PlayerGetPropertyFixed(i,0)>0) {return;}
}
trigger gt_repaint;
bool Apply(bool a,bool b){Update(1,2); return true;}
void InitMap(){
    gt_repaint=TriggerCreate("Apply");
    TriggerAddEventMapInit(gt_repaint);
}
"""


def inspect(src):
    facts = index(src)
    assert not facts["errors"], facts["errors"][:2]
    data = facts["widgets"]
    return [data["widgetOwners"][i][0] for i in data["replacedControls"]]


def generated(src):
    module, report = generate(src, [], [], expanded=True)
    stream = list(tokens(module+src))
    verify_live_owners(stream,pairs(stream),report.splitlines())
    return report


assert sorted(inspect(base))==["gv_first[]", "gv_first[]", "gv_second[]"]
report = generated(base)
for child in ("gv_first", "gv_second"):
    assert f"Supported\tControl\t{child}[i0]\t" in report, report[:1040]
    assert f"GraphControl49\tControl\t{child}[i0]\tgv_window[i0]\tLabel" in report
calls = "UMSL47_HideDialogControl(gv_first[i]);"
for unproven in (
    base.replace(calls, ""),
    base.replace(calls, calls.replace("[i]", "[j]")),
    base.replace(calls, calls + "Wait(0.1,c_timeGame);"),
    base.replace(calls, calls + "i+=1;"),
    base.replace(calls, "if (i==1) {" + calls + "}"),
    base.replace("PlayerGroupPlayer(", "Callback("),
    base.replace("6400.0","0"),
    base.replace("FixedToText(","Unknown("),
    base.replace("gv_cost[i]=", "gv_first[i]="),
    base.replace("PlayerGroupAll(),false", "PlayerGroupAll(),true"),
    base+"fixed PlayerGetPropertyFixed(int p,int field){return 1.0;}",
):
    assert inspect(unproven).count("gv_first[]")<2
    assert "Supported\tControl\tgv_first[i0]\t" not in generated(unproven)
print("PASS branch-dominating column updates, disjoint writes, waits, cursor changes and local overrides")
