"""Cross-file worker ownership, scoped preambles and editor-typed event captures."""
from pathlib import Path
from ums_scenario.frontend.recovery_ast import index
from ums_scenario.compiler.custom import bind_local_entries, lazy_callbacks, install_lazy
from ums_scenario.compiler.entry import event_values, is_player_response
from ums_scenario.waits import helper_graph, wait_worker
from ums_scenario.analysis.call_graph import custom_entries

# The only use after creation must be the immediate asynchronous dispatch.
# Identifiers in strings and comments are not real references.
local = """
trigger pending=null;
void Schedule(){
    if (pending == null) { pending=TriggerCreate("Work"); }
    TriggerExecute(pending,false,false);
}
bool Work(bool check, bool run) {
    int stage = 1;
    if (stage == 0) { return true; }
    Wait(0.5,c_timeGame);
    Apply(stage);
    return true;
}
"""
phase = """
const int length=2;
trigger listener;
bool OnEvent(bool check,bool run){
  int value;
  int[length+1] ids;
  value=7;
  if (check){ if (Skip()){ return false; } }
  if (!run){ return true; }
  ids[0]=value;
  Wait(1.0,c_timeGame);
  Apply(ids[0]);
  return true;
}
void Register(){listener=TriggerCreate("OnEvent");}
"""


def compile_files(source):
    files = {Path("actions.galaxy"): source}
    entries = list(custom_entries(source, {"Work", "OnEvent"}))
    workers = {}
    bound, log = bind_local_entries(files,entries,helper_graph(""),workers,17,source,False)
    return bound, workers, log, next(iter(files.values()))


bound, workers, log, rendered = compile_files(local)
assert bound == {"Work":[(17,"pending")]}, log
assert workers[17][3]["int"] == 1
assert "return UMSW_Run17();" in rendered
assert "TriggerCreate" in install_lazy([],{},bound,lazy_callbacks(local,bound))[0]
for invalid in (local + "void Stop(){TriggerDestroy(pending);}",
                local + "void Bind(){TriggerAddEventMapInit(pending);}",
                local.replace("false,false","false,true"),
                local.replace("pending == null","pending != null"),
                local.replace("TriggerExecute(pending", "Other(); TriggerExecute(pending")):
    assert not compile_files(invalid)[0]
assert lazy_callbacks(local + '// TriggerDestroy(pending);', {"Work"})
print("PASS AST lazy worker in local library and escaping handle rejection")

bound, workers, log, rendered = compile_files("// 🟩\n" + phase)
assert bound == {"OnEvent":[(17,"listener")]}, log
assert "Skip()" in rendered and "Skip()" not in workers[17][1]
assert "value=7;" in workers[17][1] and "int[3] ids;" in workers[17][1]
for expr in ("Next()", "RandomInt(1,2)"):
    assert not compile_files(phase.replace("value=7","value="+expr))[0]
assert not compile_files(phase.replace("Skip()", "Skip(value)"))[0]
print("PASS guard separation, constant arrays and UTF-16 ranges")

actions, fields = event_values("Use(EventKeyPressed(), EventUnitOwnerNew(), EventPlayerEffectUsedUnit(c_effectUnitCaster));")
assert [f[0] for f in fields] == ["int","int","unit"]
assert is_player_response(fields[1][1]) and not is_player_response(fields[0][1])
for unsafe in ("EventCustomUnknown()", "EventPlayerEffectUsedUnit(Next())", "EventCutsceneId()"):
    try:
        event_values("Use("+unsafe+");")
    except ValueError:
        continue
    raise AssertionError(unsafe)
print("PASS typed event responses and opaque/dynamic argument rejection")

ui = """
int gv_a;
void Build(){
    DialogControlHookupStandard(c_triggerControlTypePanel,"SomePanel");
    gv_a=DialogControlLastCreated();
    DialogControlSetVisible(gv_a, PlayerGroupAll(), false);
    DialogDestroy(other);
}
"""
assert index(ui)["stockHooks"] == ["gv_a"]
for escape in ("DialogControlDestroy(gv_a);", "Other(gv_a);", "alias=gv_a;"):
    assert not index(ui.replace("DialogDestroy(other);", escape))["stockHooks"]
from ums_scenario.fields import layout_recipes

array_ui = ui.replace("int gv_a;", "int[4] gv_a;").replace("gv_a=", "gv_a[1]=").replace(
    "DialogControlSetVisible(gv_a,", """DialogControlHookupStandard(c_triggerControlTypePanel,"OtherPanel");
    gv_a[3]=DialogControlLastCreated();
    DialogControlSetVisible(gv_a[i],""")
assert layout_recipes(array_ui) == {"gv_a[i0]": [
    [["1"], "c_triggerControlTypePanel", '"SomePanel"'],
    [["3"], "c_triggerControlTypePanel", '"OtherPanel"']]}
for invalid in ("gv_a[i]", "gv_a[1]"):
    assert not layout_recipes(array_ui.replace("gv_a[3]", invalid))
assert not layout_recipes(array_ui.replace("DialogDestroy(other)", "DialogControlDestroy(gv_a[j])"))
assert not layout_recipes(array_ui.replace('"OtherPanel"', 'layoutVariable'))
print("PASS AST stock control isolation, reassignment and escape checks")

from ums_scenario.frontend.recovery_ast import verify_worker
verify_worker("bool Work(){actor[3] a; if (true){ Apply(a[1]); } return true;}")
try:
    verify_worker("bool Work(){if (true){actor[3] a;} return true;}")
except ValueError as exc:
    assert "Recovery rejected" in str(exc)
else:
    raise AssertionError("declaration below worker entry guard")
print("PASS generated worker AST rejects declarations below the resume guard")

from ums_scenario.compiler.frames import frame_io

image_body = """
int width;
int x;
int item;
// Actions
if (!runActions) { return true; }
width = 45;
x = 0;
libNtve_gf_CreateDialogItemImage(gv_panel,width,40,c_anchorCenter,0,0,StringToText(""),"glow.dds",c_triggerImageTypeNormal,false,Color(100,100,100),c_triggerBlendModeNormal);
item = DialogControlLastCreated();
DialogControlFadeTransparency(item,PlayerGroupAll(),0.0,45);
while (x < 100) {
    x += 2;
    DialogControlSetPosition(item,PlayerGroupAll(),c_anchorCenter,x,0);
    Wait(0.0625,c_timeGame);
}
DialogControlDestroy(item);
return true;
"""
w,n,widths = wait_worker("Animated",image_body,1)
assert widths == {"image":1,"int":2}, widths
runtime = frame_io({1:("Animated",w,n,widths)},0)
assert 'UMS_SaveBool(k,uwDataimage1[i]>0)' in runtime
assert 'UMS_SaveInt(k,uwDataimage1[i])' not in runtime
assert 'DialogControlDestroy(uwDataimage1[i]);' in runtime
assert runtime.index("DialogControlDestroy(uwDataimage1[i]);") < runtime.index("uwEpoch+=1;")
assert w.count("libNtve_gf_CreateDialogItemImage(")==2
assert w.index("width=uwData") < w.index("libNtve_gf_CreateDialogItemImage(") < w.index("UMSW_Sleep(")
assert "uwDataimage1[uwSlot]=item;" in w
assert "image" not in wait_worker("Escaped",image_body.replace("x += 2;","Other(item); x += 2;"),1)[2]
assert "image" not in wait_worker("Rng",image_body.replace(",width,40",",RandomInt(1,4),40"),1)[2]
print("PASS transient image rebuild, captured constructor inputs and unsafe call exclusion")

for basis in (("Game",), ("Game","AI"), ("Real",), ("Game","Real","AI")):
    steps = "".join(f"Wait(0.5,c_time{kind});" for kind in basis)
    source = "// Actions\nif (!runActions) { return true; }"+steps+"return true;"
    item = wait_worker("Task",source,1)
    runtime = frame_io({1:("Task",*item)},0)
    verify_worker(runtime)
    assert "else UMS_Save" not in runtime
    for clock, key in (("AI","ai"),("Real","rt")):
        assert (f'UMS_SaveBool(k+"{key}"' in runtime) == (clock in basis)
print("PASS generated runtime syntax and independent flags for game, real and AI timers")

from ums_scenario.compiler.loop_cursor import any_of

terms = [f"owner=={n}" for n in range(1, 1025)]
expr = any_of(terms)
assert expr.replace("(", "").replace(")", "").split(" || ") == terms
verify_worker("bool Candidate(int owner) { return " + expr + "; }")
print("PASS bounded AST depth and ordered evaluation for 1024 owners")

from ums_scenario.fields import library_credential

assert library_credential("libCustom_gv_defaultBankPassword", "string")
assert library_credential("lib123_gv_settings[i].lv_access_token", "string")
assert not library_credential("libCustom_gv_passwordHint", "string")
assert not library_credential("libCustom_gv_isPassword", "bool")
assert not library_credential("gv_doorPassword", "string")
print("PASS exclude private library strings from portable banks and keep game state fields")
