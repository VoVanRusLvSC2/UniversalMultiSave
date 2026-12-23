from ums_scenario.frontend.recovery_ast import table_declarations
from ums_scenario.fields import generate
from ums_scenario.templates import Lifecycle

source = """
void SetShop() {
    DataTableSetInt(true, "Credits", 0);
    DataTableSetBool(true, "Bought", false);
    DataTableSetInt(false,"Private",1);
    DataTableSetString(true,"Empty","");
    DataTableSetString(true,"UMS.internal","x");
    DataTableSetFixed(true,"Cost",5.5);
    DataTableSetInt(true,"Conflict",1);
    DataTableSetUnit(true,"Conflict",null);
    DataTableSetInt(true,NextKey(),2);
    // DataTableSetInt(true,"Ghost",3);
}
"""
expected=[["Bought","Bool"],["Cost","Fixed"],["Credits","Int"],["Empty","String"]]
assert table_declarations(source)==expected
plan=Lifecycle()
_,report=generate(source,(),(),expanded=True,lifecycle=plan)
assert all(f'UMSX_DeclareTable("{key}",c_dataType{kind});' in plan.install for key,kind in expected)
assert "TableDeclarations\t4" in report
print("PASS Recovery table key ownership excludes local, dynamic, conflicting and private entries")

from ums_scenario.frontend.recovery_ast import table_schema

dynamic="""
void Shop() {
    DataTableSetUnit(true,"Target",UnitLastCreated());
    DataTableSetBool(true,(("Buy" + IntToString(slot)) + IntToString(player)),true);
    DataTableSetUnit(true,("Group" + IntToString(NextIndex())),UnitLastCreated());
    DataTableSetInt(true,("Mixed" + IntToString(i)),1);
    DataTableSetBool(true,("Mixed" + IntToString(i)),false);
    DataTableSetInt(true,("Unknown" + arbitrary),1);
}
"""
assert table_schema(dynamic)==([["Target","Unit"]],[["Buy","Bool",2],["Group","Unit",1]])
plan=Lifecycle()
adapter,report=generate(dynamic,(),(),expanded=True,lifecycle=plan)
assert 'UMST47_Matches(name,"Buy",2)' in adapter and 'NextIndex(' not in adapter
assert 'UMST47_Save();' in plan.capture and any('UMST47_Prepare' in row for row in plan.install)
print("PASS Recovery identifies compound numeric key families without evaluating getters")

conflicts="""
void ConflictingKeys() {
    DataTableSetInt(true,"Slot"+IntToString(i),1);
    DataTableSetUnit(true,"Slot2"+IntToString(i),null);
    DataTableSetBool(true,"Credit"+IntToString(i),false);
    DataTableSetString(true,"Credit-1","x");
    DataTableSetInt(true,"Count"+IntToString(i),0);
    DataTableSetInt(true,"Count"+IntToString(i)+IntToString(j),0);
    DataTableSetUnit(true,"SlotByPlayer"+IntToString(i),null);
}
"""
assert table_schema(conflicts)==([],[["SlotByPlayer","Unit",1]])
print("PASS Ambiguous numeric families and overlapping literal codecs stay unowned")

groups="""
void InitGroups() {
    DataTableSetUnitGroup(true,"Army",UnitGroupEmpty());
    DataTableSetPlayerGroup(true,"Owners"+IntToString(p),PlayerGroupEmpty());
    DataTableSetUnitGroup(false,"Private",UnitGroupEmpty());
    DataTableSetUnitGroup(true,"Mixed",UnitGroupEmpty());
    DataTableSetPlayerGroup(true,"Mixed",PlayerGroupEmpty());
}
"""
assert table_schema(groups)==([["Army","UnitGroup"]],[["Owners","PlayerGroup",1]])
plan=Lifecycle()
adapter,report=generate(groups,(),(),expanded=True,lifecycle=plan)
assert 'UMSX_DeclareTable("Army",c_dataTypeUnitGroup);' in plan.install
assert 'UMST47_Matches(name,"Owners",1)' in adapter and 'return c_dataTypePlayerGroup;' in adapter
print("PASS AST registers group keys and numeric families, excluding private and mixed group types")
