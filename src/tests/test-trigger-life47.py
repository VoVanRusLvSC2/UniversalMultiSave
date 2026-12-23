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
