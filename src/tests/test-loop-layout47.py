"""Statically bind permuted indexed stock layouts without running GUI loop natives."""
from ums_scenario.fields import generate, layout_recipes

source = """
struct gs_Controls { int[6] lv_slot; };
gs_Controls gv_ui;
void Setup() {
    IntLoopBegin(2, 5);
    for (; !IntLoopDone(); IntLoopStep()) {
        if ((IntLoopCurrentDeprecated() == 3)) {
            DialogControlHookupStandard(c_triggerControlTypeButton, ("UI/Frame03" + ""));
            gv_ui.lv_slot[1] = DialogControlLastCreated();
        } else {
            DialogControlHookupStandard(c_triggerControlTypeButton, ("UI/Frame0" + IntToString(IntLoopCurrentDeprecated())));
            gv_ui.lv_slot[IntLoopCurrentDeprecated()] = DialogControlLastCreated();
        }
    }
    IntLoopEnd();
}
"""
for cursor in ("IntLoopCurrent", "IntLoopCurrentDeprecated"):
    sample = source.replace("IntLoopCurrentDeprecated", cursor)
    rows = layout_recipes(sample)["gv_ui.lv_slot[i0]"]
    assert len(rows) == 4
    assert {int(x): path for [x], _, path in rows} == {
        1: '"UI/Frame03"', 2: '"UI/Frame02"', 4: '"UI/Frame04"', 5: '"UI/Frame05"'}
    code, report = generate(sample, (), (), expanded=True)
    assert report.count("LayoutBinding") == 4
    assert "IntLoop" not in code
    assert 'if (i0==1)' in code and '"UI/Frame03"' in code
for old, new in [
    ("[1]", "[2]"), ("2, 5", "2, 999"), ("2, 5", "5, 2"),
    ("2, 5", "2, gv_end"), ("== 3", "!= 3"), ("== 3", "== 8"),
    ("IntLoopEnd();", ""), ("IntLoopStep()", "Other()"),
    ("!IntLoopDone()", "IntLoopDone()"), ("IntToString(", "Other("),
    ("else {", "else { Wait(1.0, 0);"),
    ('"UI/Frame0"', "gv_path"), ("[1]", "[GetSlot()]"),
]:
    assert old in source and not layout_recipes(source.replace(old, new)), old
for tail in ("void IntLoopStep() {}", "void Drop(){ DialogControlDestroy(gv_ui.lv_slot[2]); }",
             "void Alias(){ Other(gv_ui); }", "int IntLoopCurrentDeprecated(){return 2;}"):
    assert not layout_recipes(source + tail), tail
print("PASS bounded indexed stock layouts preserve permutations and reject ambiguous paths")

# Execute the generated restore branch, including a reused handle and
# an absent slot. No loop native or original constructor is available.
import quickjs

statement, = (line for line in code.splitlines() if "Layout binding missing" in line)
vm = quickjs.Context()
vm.eval("""
let i0, k, gv_ui={lv_slot:[0,31,32,0,34,35]}, c_triggerControlTypeButton=2,
    IntToString=String, c_invalidDialogControlId=-1, calls=[], errors=[], applied=[],
    paths={"UMS.xml.31":"UI/Frame01","UMS.xml.32":"UI/Frame02","UMS.xml.35":"UI/Frame05"};
function UMS_LoadBool(key){ return [1,2,4,5].includes(i0); }
function DataTableValueExists(_,key){ return key in paths; }
function DataTableGetString(_,key){ return paths[key]; }
function DataTableSetString(_,key,msg){ errors.push(msg); }
function UMSX_DialogControlHookupStandard(kind,path){
    const id=50+calls.length;
    calls.push(path);
    paths["UMS.xml."+id]=path;
    return id;
}
function UMSX_Control(key,id,save){ applied.push(paths["UMS.xml."+id]); }
function restore(){for(i0=0;i0<6;i0++){k=String(i0);""" + statement + "}}")
vm.eval("for(let i=0;i<100;i++) restore()")
assert vm.eval("calls.join(',')==='UI/Frame03,UI/Frame04' && !errors.length")
assert vm.eval("""applied.length===400 && applied.every((p,i)=>
    p===['UI/Frame03','UI/Frame02','UI/Frame04','UI/Frame05'][i%4])""")
print("PASS indexed stock restore x100 with recycled handles, sparse slots and remapped indices")

def schema(text):
    body, audit = generate(text, (), (), expanded=True)
    assert "Stock layout with 4 binding rules" in audit
    return next(row for row in body.splitlines() if 'UMS_SaveString("Bindings19"' in row)


assert schema(source) == schema(source.replace("IntLoopCurrentDeprecated", "IntLoopCurrent"))
assert schema(source) != schema(source.replace("[1]", "[0]"))
assert schema(source) != schema(source.replace("Frame03", "Frame99"))
print("PASS layout identity includes slot permutation and target path")
