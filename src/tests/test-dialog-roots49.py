"""An external unit event may execute any listener except map-init-only roots."""
from ums_scenario.analysis.dialog_roots import startup_roots
from ums_scenario.verification.dialog_roots import verify
from ums_scenario.parser.lexer import tokens
import json

source = """
include "LibX"
trigger start;
trigger launch;
bool Launch(bool c,bool r){DialogCreate(50,50,c_anchorCenter,0,0,false);return true;}
bool Start(bool c,bool r){TriggerExecute(launch,true,false);return true;}
void Init(){
    start=TriggerCreate("Start");
    launch=TriggerCreate("Launch");
    TriggerAddEventMapInit(start);
}
"""
lib = "void Work(unit u){UnitRemove(u);}"


def prove(code=source, body=lib):
    return startup_roots(code, {"LibX":body}, {"Work/1"})


proof = prove()
assert proof and proof["events"]==["start"] and proof["creators"]==["Launch"]
for extra in ("TriggerAddEventMapInit(start);","TriggerAddEventUnitCreated(launch,null);", "TriggerAddEventUnitCreated(start,null);",
              "TriggerExecute(start,true,true);", "Publish(start);", "Publish(Launch);",
              "TriggerCreate(dynamic);", "launch=other;", "DialogCreate(1,1,1,0,0,false);"):
    assert not prove(source+"void Outside(){"+extra+"}"),extra
for extra in ("Wait(1.0,c_timeGame);", "Unknown();", "DialogCreate(1,1,1,0,0,false);",
              "TriggerExecute(launch,true,true);", "TriggerCreate(dynamic);"):
    assert not prove(body=lib.replace("UnitRemove(u);",extra)),extra
assert not prove(source+'include "Missing"')
assert not prove(body="void Work(){}")
assert not prove(body="void Work(unit u){UnitRemove(u,u);}")
assert not prove(body="void Work(unit u){UnitRemove();}")
assert not prove(source.replace("Start(bool c,bool r)", "Start(bool c,int r)"))
assert not prove(source.replace("bool Launch", "int Launch"))
assert not prove(source.replace("bool Launch(bool c,bool r)", "bool Launch(bool c)"))
assert not prove(source.replace('TriggerExecute(launch,true,false);','TriggerExecute(start,true,false);'))

rows = ["DialogRoots49\t"+json.dumps(proof),
        "CursorDependency49\tControl\tbutton\tWork/1\tLibX\tUnitRemove",
        "CursorStartup49\tControl\tbutton\tpanel\tWork/1",
        "CursorGuard49\tControl\tbutton\tpanel",
        "CursorOwner49\tControl\tbutton\tpanel"]


def check(code, manifest):
    return verify([t.text for t in tokens(code)],manifest)


assert check(source,rows)=={"button"}
assert check(source,rows[:-1])==set()
for script, entries in ((source.replace("Start(bool c,bool r)", "Start(bool c,int r)"), rows),
                        (source.replace("TriggerAddEventMapInit(start);",
                                        "TriggerAddEventMapInit(start);TriggerAddEventUnitCreated((launch),null);"), rows),
                        (source,rows[1:]),(source,rows[:1]+rows[2:]),
                        (source.replace('"Start"', '"Different"'),rows),
                        (source.replace('MapInit','UnitCreated'),rows),
                        (source.replace('bool Launch','bool Changed'),rows),
                        (source+'void F(){start=other;}',rows),
                        (source+'void F(){TriggerAddEventMapInit(start);}',rows),
                        (source+'void F(){TriggerAddEventChatMessage(launch,1,"",true);}',rows)):
    try:
        check(script,entries)
    except ValueError:
        continue
    raise AssertionError(script)
print("PASS startup-only trigger closure, dependencies, callback and packed event mutations")
