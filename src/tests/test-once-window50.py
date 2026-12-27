"""One timer may open a complete button family after other UI in the same loop."""
from xml.etree import ElementTree

import quickjs

from ums_scenario.analysis.globals import scan_scripts
from ums_scenario.fields import generate
from ums_scenario.parser.lexer import tokens, pairs
from ums_scenario.templates import galaxy
from ums_scenario.verification.live_owners import verify_live_owners
from widget_vm48 import install


SOURCE = """
int[17] gv_parent;
int[17] gv_buttons;
int[17] gv_other;
trigger gt_open;
bool Show(bool conds, bool run) {
    playergroup slots;
    int i;
    if(!run){return true;}
    slots=PlayerGroupActive();
    i=-1;
    while(true) {
        i=PlayerGroupNextPlayer(slots,i);
        if (i<0) {break;}
        DialogCreate(200,100,c_anchorTop,0,0,false);
        gv_other[i]=DialogLastCreated();
        DialogSetTitle(gv_other[i],StringExternal("title"));
        DialogCreate(50,50,c_anchorTop,12,30,false);
        gv_parent[i]=DialogLastCreated();
        DialogSetImageVisible(gv_parent[i],false);
        libNtve_gf_CreateDialogItemButton(gv_parent[i],50,50,c_anchorCenter,0,0,StringToText(""),StringExternal("go"),"");
        gv_buttons[i]=DialogControlLastCreated();
        DialogSetVisible(gv_parent[i], PlayerGroupSingle(i),true);
    }
    return true;
}
void InitMap(){
    gt_open=TriggerCreate("Show");
    TriggerAddEventTimeElapsed(gt_open,20.0,c_timeGame);
}
int gv_spare;
void Other(){DialogDestroy(gv_spare);}
"""
CLOCK = "OnceClock0123456789abcd"
INSTALL = """
void UMSA_InstallClocks(){UMSA_Once(gt_open,"OnceClock0123456789abcd",20.0,c_timeGame);}
void Bind(){UMSA_InstallClocks();}
"""


def build(source, key=CLOCK):
    state = scan_scripts(ElementTree.Element("TriggerData"), source, {})
    return generate(source, [], [], expanded=True, scripts=state,
                    clock_keys={"gt_open":key} if key else {})


def verify(code, report):
    stream = list(tokens(code))
    verify_live_owners(stream, pairs(stream), report.splitlines())


adapter, rows = build(SOURCE)
assert "OnceWindow50\tDialog\tgv_parent[i0]\tgt_open\t" + CLOCK in rows, rows
code = adapter + INSTALL + SOURCE
verify(code, rows)
for partial in (SOURCE.replace("TimeElapsed", "TimePeriodic"),
                SOURCE.replace("DialogSetTitle", "Unexpected"),
                SOURCE.replace("gv_parent[i],50", "gv_parent[3],50"),
                SOURCE.replace("gv_buttons[i]=", "Wait(0.5,c_timeGame);gv_buttons[i]="),
                SOURCE + "void Reopen(){TriggerExecute(gt_open,true,true);}"):
    assert "OnceWindow50" not in build(partial)[1]
for stale in (None, "WaveClock0123456789abcd"):
    assert "OnceWindow50" not in build(SOURCE, stale)[1]
for src, dst in (("UMSA_Once(gt_open", "UMSA_Once(other"),
                 ("UMSA_InstallClocks();", ""),
                 ("i0==0 && !UMSF50_OnceWindow", "i0==2 && !UMSF50_OnceWindow"),
                 ("count==1", "count>0")):
    assert src in code
    try:
        verify(code.replace(src,dst), rows)
    except ValueError:
        continue
    raise AssertionError(src)

vm = quickjs.Context()
vm.eval("""
let libA55E0401_gv_ums_reg=2;
let libA55E0401_gv_ums_keys=["a","b"];
let libA55E0401_gv_ums_privateClock=[true,true];
let libA55E0401_gv_ums_timers=[1,2];
let libA55E0401_gv_ums_periodic=[false,false];
let libA55E0401_gv_ums_period=[5,20];
function DataTableSetString(_,k,v){if(k!=="UMS.Block")throw Error(v);}
""")
install(vm,galaxy("OnceWindow50"))
vm.eval("""
function expect(v){if(UMSF50_OnceWindow("a")!==v)throw Error("clock validation");}
for(let n=0;n<100;n++){
    expect(true);
    libA55E0401_gv_ums_keys[1]="a";expect(false);
    libA55E0401_gv_ums_keys[1]="b";
    libA55E0401_gv_ums_timers[0]=null;expect(false);
    libA55E0401_gv_ums_timers[0]=n+5;
    libA55E0401_gv_ums_periodic[0]=true;expect(false);
    libA55E0401_gv_ums_periodic[0]=false;
    libA55E0401_gv_ums_privateClock[0]=false;expect(false);
    libA55E0401_gv_ums_privateClock[0]=true;
    libA55E0401_gv_ums_period[0]=0;expect(false);
    libA55E0401_gv_ums_period[0]=5;
}
""")
print("PASS single-fire UI, named parent, missing clock, re-entry and index substitutions")

# The family-history adapter and the fixed startup adapter share the
# surface reader. Count one installation, with exactly two history reads.
from ums_scenario.compiler.art_order import history
from ums_scenario.verification.fixed_windows import verify as verify_fixed


def surface_check(script, inventory):
    stream = list(tokens(script))
    roots = {r.split("\t")[2]: int(r.split("\t")[3]) for r in inventory if r.startswith("WindowRoot49\t")}
    verify_fixed([t.text for t in stream], pairs(stream), inventory, roots)


family = code + "\n" + history(["gv_retained"], families=True)
evidence = rows.splitlines()+["FamilyHistory50\tDialog\tgv_retained\tgv_yes\tstamp"]
surface_check(family,evidence)
for changed,entries in (
    (family.replace("UMSF49_FixedSurface(slot,id", "Unverified(slot,id"),evidence),
    (family + "\nvoid Extra(){UMSF49_FixedSurface(key,id,true);}", evidence),
    (family, evidence+["ArtHistory49\tDialog\tgv_retained"]),
    (family, rows.splitlines()),
):
    try:
        surface_check(changed,entries)
    except ValueError:
        continue
    raise AssertionError("incorrect surface inventory was accepted")
print("PASS startup surface and retained family history share exactly two reads")
