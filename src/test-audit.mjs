import {execFileSync} from "node:child_process";
execFileSync("python",["-c",`
from ums_scenario.catalog.capabilities import audit
s = """
void Child(unit actor) {
    UnitRemove(actor);
    UnitGetPosition(actor);
    RegionContainsPoint(regionVar, null);
    Wait(1.0, c_timeGame);
}
void Parent() {
    // UnitGetPosition(null);
    Log("Wait(0,c_timeGame)");
    Child(GetTarget());
}
"""
report = audit({"Script.galaxy":s})
assert len(report["conflicts"])==10
assert sum("sdk" in v and "editor97563" in v for v in report["catalog"].values())==2873
assert report["waitingFunctions"]==["Child","Parent"]
assert len(report["sites"])==7
warnings=[x for x in report["sites"] if x.get("origin")=="Map"]
assert len(warnings)==2
assert all(x["callChain"]==["Parent","Child"] for x in warnings)
assert warnings[0]["line"]==4
assert s[warnings[0]["start"]:warnings[0]["end"]]=="UnitGetPosition(actor)"
`],{stdio:"inherit"});
console.log("PASS SDK and editor ledger, transitive waits, null and removed references, source spans");
