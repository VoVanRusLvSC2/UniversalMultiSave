"""A bank handle is portable. Account progress is outside the checkpoint."""
from ums_scenario.analysis.profile_ui import profile_ui_rows
from ums_scenario.fields import generate

source = """bank profile;
int Read(){return BankValueGetAsInt(profile,"shop","rank");}
void Buy(){BankValueSetFromInt(profile,"shop","rank",1);}
void A(){B();}
void B(){if(true){A();} Buy();}
void Choose(){if(EventDialogControl()==1){A();}}
void Draw(){DialogControlSetEnabled(1,PlayerGroupAll(),Read()>0);}
void Ignore(){string textValue="BankValueGetAsInt()";}
// EventDialogControl() BankValueSetFromInt()
"""
rows = profile_ui_rows(source)
assert len(rows) == 2, rows
assert "Choose -> A -> B -> Buy -> BankValueSetFromInt (line 3)" in rows[0]
assert "Draw -> Read -> BankValueGetAsInt (line 2)" in rows[1]
assert "DialogControlSetEnabled (line 7)" in rows[1]
assert not profile_ui_rows(source.replace("BankValueGetAsInt", "UserGetter")
                           .replace("BankValueSetFromInt", "UserSetter"))
assert not profile_ui_rows(source + 'int BankValueGetAsInt(){return 0;} void BankValueSetFromInt(){}')
_, report = generate(source, [], [], expanded=True)
assert all(row in report.splitlines() for row in rows)
print("PASS AST connects profile reads and writes to controls and clicks through recursive calls")
