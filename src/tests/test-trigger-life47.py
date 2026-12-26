from ums_scenario.frontend.recovery_ast import trigger_factories
from ums_scenario.fields import generate
source="""trigger gt_Private;
bool gt_Private_Func(bool testConds,bool runActions) {return true;}
void gt_Private_Init() {gt_Private=TriggerCreate("gt_Private_Func");}
void Retire() {TriggerDestroy(gt_Private);}
void InitMap(){gt_Private_Init();}
"""
assert trigger_factories(source)=={'gt_Private':'gt_Private_Func'}
for expr in ('Other(gt_Private);','TriggerAddEventMapInit(gt_Private);','gt_Private=TriggerCreate("gt_Private_Func");','gt_Private=null;','gt_Private_Init();'):
    assert not trigger_factories(source.replace('TriggerDestroy',expr+'TriggerDestroy')),expr
code,report=generate(source,(),(),expanded=True)
assert 'TriggerFactory' in report and 'gt_Private=UMS_GetTrigger(k);' in code and 'UMSX_OwnTrigger(k,gt_Private,"gt_Private_Func")' in code, report
print("PASS single factory ownership rejects aliases, events, duplicate factory calls and other writes")

periodic=source.replace(
    'TriggerCreate("gt_Private_Func");',
    'TriggerCreate("gt_Private_Func"); TriggerAddEventTimePeriodic(gt_Private,RandomInt(2,4),c_timeGame);')
keys={"gt_Private":"WaveClock1"}
assert not trigger_factories(periodic)
assert trigger_factories(periodic,keys)=={"gt_Private":"gt_Private_Func"}
assert not trigger_factories(periodic.replace("TriggerDestroy", "TriggerAddEventMapInit(gt_Private); TriggerDestroy"),keys)
code,report=generate(periodic,(),(),expanded=True,clock_keys=keys)
assert 'if (gt_Private!=UMS_GetTrigger(k))' in code
assert 'UMSR47_ConnectTimer(gt_Private,"WaveClock1")' in code
assert 'RandomInt(' not in code
print("PASS trigger recreation uses only an already managed clock and never evaluates its period again")

from ums_scenario.frontend.recovery_ast import permanent_triggers
owned = source.replace("TriggerDestroy(gt_Private);","")
assert permanent_triggers(owned)=={"gt_Private":["gt_Private_Func",[]]}
def subscribe(statement):
    return owned.replace('TriggerCreate("gt_Private_Func");','TriggerCreate("gt_Private_Func"); '+statement)
literal = subscribe('TriggerAddEventMapInit(gt_Private);')
assert permanent_triggers(literal)=={"gt_Private":["gt_Private_Func",["TriggerAddEventMapInit"]]}
for candidate in [
    source, subscribe("TriggerAddEventTimePeriodic(gt_Private,2.0,c_timeGame);"),
    subscribe("TriggerAddEventUnitDied(gt_Private,UnitRefFromUnit(gv_actor));"),
    subscribe("TriggerAddEventMadeUp(gt_Private);"),
    subscribe("TriggerAddEventMapInit(gt_Private); gt_Private=null;"),
    subscribe("Unknown(gt_Private);"), subscribe("gv_other=gt_Private;"),
    owned.replace("gt_Private_Init();","gt_Private_Init(); gt_Private_Init();"),
    owned.replace("gt_Private_Init();","if (true) { gt_Private_Init(); }"),
    owned.replace("void Retire() {","void Retire() { TriggerAddEventMapInit(gt_Private);"),
    "void TriggerAddEventMapInit(trigger t) {}"+literal,
]:
    assert not permanent_triggers(candidate),candidate
code,report=generate(literal,(),(),expanded=True)
assert "Single startup binding gt_Private_Func" in report
assert code.count('TriggerGetFunction(gt_Private)!="gt_Private_Func"')==2
assert code.count("UMS_RegisterTrigger(k,gt_Private)")==1
print("PASS startup trigger lifecycle checks constructor, callback and static subscriptions at capture and restore")

deep = "int Formula(){return "+"+".join(["1"]*1500)+";}\n"+literal
assert permanent_triggers(deep)==permanent_triggers(literal)
print("PASS startup analysis traverses deep Recovery expressions iteratively")

for event in ["TriggerAddEventDialogControl(gt_Private,c_playerAny,c_invalidDialogControlId,c_triggerControlEventTypeClick);",
              "TriggerAddEventUnitDied(gt_Private,null);",
              "TriggerAddEventUnitRegion(gt_Private,null,RegionEntireMap(),true);"]:
    assert permanent_triggers(subscribe(event)),event
assert not permanent_triggers(subscribe("TriggerAddEventUnitRegion(gt_Private,null,RegionPlayableMap(),true);"))
assert not permanent_triggers("int c_playerAny;"+subscribe("TriggerAddEventDialogControl(gt_Private,c_playerAny,c_invalidDialogControlId,c_triggerControlEventTypeClick);"))
assert not permanent_triggers(subscribe('TriggerDestroy(TriggerFind("gt_Private_Func"));'))
print("PASS immutable SDK arguments and wildcard listeners exclude dynamic bounds, local shadows and callback aliases")

from tempfile import TemporaryDirectory
from pathlib import Path
from ums_scenario.analysis.external_state import external_state
with TemporaryDirectory() as tmp:
    folder=Path(tmp)
    (folder/"DocumentInfo").write_text("<Doc><Dependencies><Value>file:Mods/M.SC2Mod</Value></Dependencies></Doc>")
    dep=folder/"Mods"/"M.SC2Mod"/"Base.SC2Data"
    dep.mkdir(parents=True)
    (dep/"LibTest_h.galaxy").write_text("trigger libTest_gt_Start;")
    script='bool cb(bool c,bool a){return true;} void Init(){libTest_gt_Start=TriggerCreate("cb");}'
    (dep/"LibTest.galaxy").write_text(script)
    src='include "LibTest"\nvoid Change(){TriggerEnable(libTest_gt_Start,false);}'
    notes=[]
    fields=external_state(folder,src,[folder],notes)
    assert [r[1] for r in fields]==["libTest_gt_Start"],notes
    for extra in ('TriggerDestroy(TriggerFind("cb"));','TriggerDestroy(TriggerFind(Which()));',"Drop(libTest_gt_Start);","TriggerDestroy(libTest_gt_Start);","libTest_gt_Start=null;"):
        assert not external_state(folder,src+"void Bad(){"+extra+"}",[folder],[])
    assert external_state(folder,src+'void Other(){TriggerDestroy(TriggerFind("unrelated"));}',[folder],[])
print("PASS external trigger-only libraries register a known handle without re-running initialization")

via_helper = "void Drop(){TriggerDestroy(TriggerGetCurrent());} void Nested(){Drop();}" + owned.replace("return true;", "Nested();return true;")
assert not permanent_triggers(via_helper)
assert permanent_triggers(via_helper.replace("TriggerDestroy(TriggerGetCurrent())","TriggerEnable(TriggerGetCurrent(),false)"))
assert permanent_triggers(via_helper.replace("Nested();return true;", "return true;"))
print("PASS self-destruction through nested helpers invalidates only reachable callbacks")

code,_=generate(literal,(),(),expanded=True)
for channel in ("UMS.Block","UMS.VerifyError"):
    assert code.count(f'"{channel}","Startup trigger changed ')==1
print("PASS permanent callback mismatch survives clearing transient save blockers before verification")

from ums_scenario.compiler.regions import placed_points
with TemporaryDirectory() as tmp:
    folder=Path(tmp)
    objects=folder/"Objects"
    objects.write_text('<Objects><ObjectPoint Id="21" Name="Point 11"/><ObjectUnit Id="11"/></Objects>')
    assert placed_points(folder)==(21,)
    objects.write_text('<Objects><ObjectPoint Id="21"/><ObjectPoint Id="21"/></Objects>')
    assert not placed_points(folder)
area=subscribe('TriggerAddEventUnitRegion(gt_Private,null,RegionFromId(11),true);')
point=subscribe('TriggerAddEventUnitRangePoint(gt_Private,null,PointFromId(21),2.0,true);')
ability=subscribe('TriggerAddEventUnitAbility(gt_Private,null,AbilityCommand("Ability",0),1,false);')
assert permanent_triggers(area,region_ids=(11,))
assert permanent_triggers(point,point_ids=(21,))
assert permanent_triggers(ability)
assert not permanent_triggers(area,point_ids=(11,))
assert not permanent_triggers(point,region_ids=(21,))
assert not permanent_triggers(area.replace("11","Which()"),region_ids=(11,))
assert not permanent_triggers(ability.replace('"Ability"','Choice()'))
assert not permanent_triggers("point PointFromId(int i){return null;}"+point,point_ids=(21,))
print("PASS native event arguments require matching manifest IDs, SDK type, literal values and native constructors")

borrow = owned+"""
trigger[7] gv_list;
void Keep(trigger value) {gv_list[0]=value;}
void Start(){ Keep(gt_Private); if(gv_list[0]!=null){TriggerEnable(gv_list[0],true);} }
"""
assert permanent_triggers(borrow)==permanent_triggers(owned)
a,r=generate(borrow,(),(),expanded=True)
assert "DispatchArray" in r and "Supported\ttrigger\tgt_Private" in r
assert "Startup trigger changed" in a
for unsafe in ["TriggerDestroy(gv_list[0]);","Escape(gv_list[0]);","gv_list[0]=Other();","Register(Keep);"]:
    assert not permanent_triggers(borrow+"void Extra(){"+unsafe+"}"),unsafe
assert not permanent_triggers(borrow.replace("gv_list[0]=value;", "gv_list[0]=value; TriggerDestroy(value);"))
assert not permanent_triggers(borrow+"void TriggerEnable(trigger t,bool b){TriggerDestroy(t);}")
print("PASS startup identity across typed trigger array writers only when every read preserves lifetime")

from ums_scenario.compiler.regions import placed_regions, placed_region_names
with TemporaryDirectory() as tmp:
    folder=Path(tmp)
    (folder/"Regions").write_text('<Regions><region id="1"><name value="North"/></region>'
        '<region id="2"><name value="north"/></region><region id="3"><name value="Gate 1"/></region></Regions>')
    names=placed_region_names(folder,placed_regions(folder))
    assert names==("Gate 1",) and not placed_region_names(folder,(1,2))
    event=subscribe('TriggerAddEventUnitRegion(gt_Private,null,RegionFromName("Gate 1"),false);')
    assert permanent_triggers(event,region_names=names)
    for bad in [event.replace("Gate 1","North"),event.replace('"Gate 1"','Lookup()'),
                'region RegionFromName(string n){return null;}'+event]:
        assert not permanent_triggers(bad,region_names=names)
    assert not permanent_triggers(event)
print("PASS named region subscriptions require a unique label and a verified editor manifest")

borrowed="""void Dispatch(trigger t){TriggerExecute(t,true,true);}
void Relay(int n,trigger next){if(TriggerIsEnabled(next)){Dispatch(next);}}
void Run(){Relay(5,gt_Private);}"""
assert permanent_triggers(owned+borrowed)==permanent_triggers(owned)
for use in ["TriggerDestroy(t);","Store(t);","saved=t;","Dispatch(t);","TriggerAddEventMapInit(t);"]:
    assert not permanent_triggers(owned+borrowed.replace("TriggerExecute(t,true,true);",use))
assert not permanent_triggers(owned+borrowed+"void TriggerExecute(trigger t,bool x,bool y){TriggerDestroy(t);}")
print("PASS nested typed trigger borrowers require safe terminal consumers and reject escaped aliases")

one=subscribe("TriggerAddEventTimeElapsed(gt_Private,200.0,c_timeGame);")
assert not permanent_triggers(one)
assert permanent_triggers(one,{"gt_Private":"OnceClock1"})["gt_Private"][1]==["TriggerAddEventTimeElapsed"]
assert not permanent_triggers(one.replace("200.0,c_timeGame);","200.0,c_timeGame); TriggerAddEventTimePeriodic(gt_Private,3.0,c_timeGame);"),{"gt_Private":"OnceClock1"})
print("PASS single owned deadline requires clock proof and cannot cover an additional periodic source")

tick="TriggerAddEventTimePeriodic(gt_Private,0.0,c_timeGame);"
tick_source=subscribe(tick)
code,report=generate(tick_source,(),(),expanded=True)
assert "UMS_RegisterTick(k,gt_Private)" in code and "native game tick" in report
for bad in (tick_source.replace("0.0","0.1"), tick_source.replace("c_timeGame","c_timeReal"),
            "int c_timeGame;"+tick_source,subscribe(tick+tick),subscribe(tick+"TriggerAddEventMapInit(gt_Private);"),
            subscribe(tick+"TriggerDestroy(gt_Private);"),subscribe("if(true){"+tick+"}")):
    assert not permanent_triggers(bad),bad
print("PASS single native game tick requires a private immutable binding and an unshadowed game clock")

literal_event=point.replace("2.0","distance")
proof="const fixed baseRadius=0.02; const fixed distance=(baseRadius);"
assert permanent_triggers(proof+literal_event,point_ids=(21,))
for declaration in [
    "fixed distance=0.02;",
    "const int distance=1;",
    "const fixed distance=Distance();",
    "const fixed distance=mutableValue; fixed mutableValue=0.02;",
    "const fixed distance=alias; const fixed alias=distance;",
    proof+"void Shadow(fixed distance){}",
    proof+"void Hidden(){fixed distance;}",
    proof+"const fixed distance=0.1;",
]:
    assert not permanent_triggers(declaration+literal_event,point_ids=(21,)),declaration
assert not permanent_triggers(proof+literal_event,point_ids=(22,))
print("PASS startup event arguments accept only immutable typed constants, with shadow and manifest checks")

periodic=subscribe("TriggerAddEventTimePeriodic(gt_Private,1.0,c_timeGame);")
def permanent_clock(script):
    return permanent_triggers(script, ["gt_Private"])
dispatch=periodic.replace("return true;", "TriggerExecute(TriggerGetCurrent(),true,false);return true;")
waiter=periodic+"void Await(){ TriggerWaitForTrigger(gt_Private,false); }"
for script in (dispatch,waiter):
    assert permanent_clock(script)=={"gt_Private":["gt_Private_Func",["TriggerAddEventTimePeriodic"]]}
    assert not permanent_triggers(script)
    assert not permanent_clock(script+"void Drop(){TriggerDestroy(gt_Private);}")
assert not permanent_clock(dispatch.replace(",true,false",",true,true"))
assert not permanent_clock(dispatch.replace("return true;", "TriggerDestroy(TriggerGetCurrent());return true;"))
assert not permanent_clock(dispatch+"void TriggerExecute(trigger t,bool x,bool y){TriggerDestroy(t);}")
assert not permanent_clock(waiter+"void TriggerWaitForTrigger(trigger t,bool b){TriggerDestroy(t);}")
assert not permanent_clock(waiter.replace("gt_Private,false","gt_Private,Compute()"))
print("PASS managed clock ownership across native asynchronous self-dispatch and waiting borrowers, rejecting mutations and shadows")

from ums_scenario.compiler.regions import region_diagnostics
from ums_scenario.frontend.recovery_ast import index
example = """void Good(){RegionFromId(1);RegionFromName("ok");}
// RegionFromName("ghost")
void Bad(){TriggerAddEventUnitRegion(gt_X,null,RegionFromName("unknown"),true);
RegionFromId(25);RegionFromName(Resolve());}"""
def audit(src):
    return region_diagnostics("test.galaxy",src,index(src),(1,),("ok",))
notes=audit(example)
assert notes.count("RegionLookupUnproven")==2 and 'test.galaxy:3\tBad' in notes and 'test.galaxy:4\tBad' in notes,notes
assert audit(example+'region RegionFromName(string key){return null;}').count("RegionLookupUnproven")==1
print("PASS AST region diagnostics retain owner and line, exclude comments, dynamic calls and shadow functions")

assert "Listener gt_X." in notes
assert "Listener " not in audit(example+"void TriggerAddEventUnitRegion(trigger t,unitref u,region r,bool b){}")
from ums_scenario.compiler.regions import startup_event_diagnostics
keyboard="""void Setup(){TriggerAddEventKeyPressed(gt_Key,c_playerAny,EventKeyPressed(),true,0,0,0);}
void InitMap(){Setup();}"""
def key_notes(src):
    return startup_event_diagnostics("map.galaxy",src,index(src))
assert "with EventKeyPressed()" in key_notes(keyboard)
assert not key_notes(keyboard.replace("Setup();",""))
assert not key_notes(keyboard+"int EventKeyPressed(){return 1;}")
print("PASS direct region listener attribution and startup keyboard context")
