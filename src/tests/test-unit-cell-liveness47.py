"""Preserve only unit references observable after each wait."""
import re

from scenario_bind import wait_worker
def make(tail, dims="[2]", a="[0]", b="[1]"):
    return wait_worker("gt_Spawn", f"""
    unit{dims} lv_squad;
    // Actions
    if (!runActions) {{ return true; }}
    lv_squad{a}=Next();
    lv_squad{b}=Next();
    Wait(1,c_timeGame);
    UnitKill(lv_squad{a});
    Wait(4,c_timeGame);
    {tail}
    return true;""", 1)


def spills(tail, **kwargs):
    worker, count, widths = make(tail, **kwargs)
    assert worker.count("umsLiveCell47_")==tail.count("umsLiveCell47_")
    writes = re.findall(r"uwDataunit\d+\[uwSlot\]=([^;]+);", worker)
    assert len(writes)==count*widths["unit"]
    return [writes[i:i+widths["unit"]] for i in range(0,len(writes),widths["unit"])]


pair = ["lv_squad[0]", "lv_squad[1]"]
after = ["null", pair[1]]
for tail in ("Use(lv_squad[1]);",
             "lv_squad[0]=Next(); Use(lv_squad[0]); Use(lv_squad[1]);",
             "if(flag){lv_squad[0]=Next();}else{lv_squad[0]=Later();} Use(lv_squad[0]); Use(lv_squad[1]);",
             'Message("😀 lv_squad[0]"); Use(lv_squad[(1)]);',
             "umsLiveCell47_0=3; Use(lv_squad[1]);"):
    assert spills(tail)==[pair,after],tail
assert spills("Use(lv_squad[1][0]);", dims="[2][2]", a="[0][0]", b="[1][0]")==[
    ["lv_squad[0][0]","null","lv_squad[1][0]","null"],
    ["null","null","lv_squad[1][0]","null"]]
print("PASS dead unit array cells expire independently, including multidimensional arrays and later recreation")

for tail in ("Use(lv_squad[i]);", "UseAll(lv_squad);", "Use(lv_squad[0]); Use(lv_squad[1]);",
             "if(flag){lv_squad[0]=Next();} Use(lv_squad[0]); Use(lv_squad[1]);",
             "while(flag){Use(lv_squad[0]); Wait(1,c_timeGame);} Use(lv_squad[1]);"):
    assert all(row==pair for row in spills(tail)),tail
print("PASS dynamic indices, escaped arrays, conditional replacement and loop back edges retain required units")

from ums_scenario.analysis.liveness import refine_unit_cells
fields = [(var, "uwDataunit"+str(i+1)) for i,var in enumerate(pair)]
for required in ("lv_squad", "lv_squad[0]"):
    live = {1: {"lv_squad"}}
    refine_unit_cells("Wait(1,c_timeGame); Use(lv_squad[1]);", fields, {1:1}, live, {1:{required}})
    assert live[1] == {"lv_squad"} or live[1] == set(pair)
print("PASS continuation-only unit dependencies survive cell refinement")
