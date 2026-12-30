from ums_scenario.analysis.external_state import mixed_layout_members
from ums_scenario.analysis.globals import ScriptState
from ums_scenario.fields import generate

root = "libTest_gv_Mixed"
fields = [["lv_panel", "int", [], 1], ["lv_input", "int", [], 2],
          ["lv_passwords", "int", ["8"], 3], ["lv_permissions", "string", [], 4]]
gui = [("Panel", "control"), ("Input", "control"), ("Passwords", "int"), ("Permissions", "string")]
panel = root + ".lv_panel"
hooks = {panel: [[[], "c_triggerControlTypePanel", '"UIContainer/Panel"']],
         root + ".lv_input": [[[], "c_triggerControlTypeEditBox", '"UIContainer/Input"']]}
members = mixed_layout_members(root, fields, gui, hooks)
assert members == {panel: hooks[panel]}
assert not mixed_layout_members(root, fields, gui[::-1], hooks)
assert not mixed_layout_members(root, fields, [("Panel", "int"), *gui[1:]], hooks)
assert not mixed_layout_members(root, fields, gui, {panel: hooks[panel] * 2})
state = ScriptState(rows=[(panel, "Control", [])], stock_members=members)
code, report = generate("", (), (), expanded=True, scripts=state)
assert panel in code and "UMSX_DialogControlHookupStandard" in code
assert "UMSX_Control" in code and "LayoutBinding" in report
assert all(x not in code for x in ("lv_passwords", "lv_permissions", "lv_input"))
print("PASS mixed library panel binding stays separate from input, permission and password fields")
assert f'UMSF49_SaveLayout(k,{panel},c_triggerControlTypePanel,"UIContainer/Panel")' in code
assert "ExternalLayout49" in report
import quickjs
from ums_scenario.templates import galaxy
js=quickjs.Context()
body=galaxy("ExternalLayout49").split("{",1)[1].replace("string xmlKey;","let xmlKey;").replace("bool borrowed;","let borrowed;")
js.eval("""
let entries={}, reads=0, type=5;
const IntToString=String;
function DialogControlGetType(id){return type;}
function DataTableValueExists(_,k){return k in entries;}
function DataTableGetString(_,k){return entries[k];}
function DataTableSetString(_,k,v){entries[k]=v;}
function DataTableValueRemove(_,k){delete entries[k];}
function UMSX_Control(key,id,save){
    if(!save || entries["UMS.xml."+id]!=="UIContainer/Panel")throw Error("unguarded property read");
    reads++;
}
function capture(key,id,kind,layout){"""+body)
js.eval("""
const key="UMS.xml.12";
for(let n=0;n<100;n++){
    if(!capture("K",12,5,"UIContainer/Panel") || key in entries)throw Error("temporary marker leaked");
}
entries[key]="UIContainer/Other";
if(capture("K",12,5,"UIContainer/Panel") || entries[key]!=="UIContainer/Other")throw Error("wrong binding");
entries[key]="UIContainer/Panel";
if(!capture("K",12,5,entries[key]) || !(key in entries))throw Error("lost original marker");
type=6;
if(capture("K",12,5,entries[key]) || reads!==101)throw Error("unexpected type accepted");
""")
print("PASS scoped external XML capture x100, stale aliases and existing markers")
from pathlib import Path
import sys
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from check_dialog_routes import verify_external_layouts
from ums_scenario.parser.lexer import tokens,pairs
def audit(script):
    stream=list(tokens(script))
    verify_external_layouts(stream,pairs(stream),report.splitlines())
audit(code)
tracked=code.replace("DataTableSetString(true,xmlKey,layout)", "DataTableSetString(true,UMSX_TableKey(xmlKey),layout)")
try:
    audit(tracked)
except ValueError:
    pass
else:
    raise AssertionError("unverified table indirection")
audit('string UMSX_TableKey(string name){string indexKey; if(name==null||name==""||StringSub(name,1,3)=="UMS"||StringLength(name)>128){return name;} return name;}' + tracked)
for invalid in ("UMSF49_SaveLayout(k,", "DataTableValueRemove(true,xmlKey);"):
    try:
        audit(code.replace(invalid,"Bad"))
    except ValueError:
        continue
    raise AssertionError(invalid)

# Exercise the exact statement emitted for the proven panel. A stale
# handle must never receive the checkpoint's control setters.
import quickjs
statement, = (line for line in code.splitlines() if "Layout binding missing" in line)
vm = quickjs.Context()
vm.eval("""
let k="K", live=true, libTest_gv_Mixed={lv_panel:12}, calls=[], applied=[], errors=[];
let paths={"UMS.xml.12":"UIContainer/Other"}, next=21;
let c_invalidDialogControlId=0, c_triggerControlTypePanel=5, IntToString=String;
function UMS_LoadBool(key){ return live; }
function DataTableValueExists(_,key){ return key in paths; }
function DataTableGetString(_,key){ return paths[key]; }
function DataTableSetString(_,key,msg){ errors.push(msg); }
function UMSX_DialogControlHookupStandard(kind,path){
    calls.push(path);
    if(next>0) paths["UMS.xml."+next]=path;
    return next;
}
function UMSX_Control(key,id,save){ applied.push(id); }
function restore(){""" + statement + "}")
vm.eval("for(let i=0;i<100;i++)restore()")
assert vm.eval("calls.length===1 && calls[0]==='UIContainer/Panel' && applied.length===100 && applied.every(id=>id===21)")
vm.eval("live=false;restore();live=true;next=0;restore()")
assert vm.eval("errors.length===1 && applied.length===100 && libTest_gv_Mixed.lv_panel===0")
vm.eval("next=22;restore()")
assert vm.eval("applied[100]===22")
# A raw control reused this id and cleared the old XML path metadata.
vm.eval("delete paths['UMS.xml.22'];next=23;restore();restore()")
assert vm.eval("applied[101]===23 && applied[102]===23 && calls.length===4")
print("PASS stale stock layout handle rebound x100, failed hookup reported before setters and retry succeeds")

from tempfile import TemporaryDirectory
from pathlib import Path
import xml.etree.ElementTree as ET
from ums_scenario.analysis.globals import scan_scripts

with TemporaryDirectory() as work:
    folder = Path(work)
    mod = folder / "Mods" / "Example.SC2Mod"
    body = mod / "Base.SC2Data"
    body.mkdir(parents=True)
    (folder / "DocumentInfo").write_text("<Doc><Dependencies><Value>file:Mods/Example.SC2Mod</Value></Dependencies></Doc>")
    elements = "".join(
        f'<Element Type="Variable" Id="{label}"><Identifier>{label}</Identifier>'
        f'<VariableType><Type Value="{semantic}"/></VariableType></Element>'
        for label, semantic in gui
    )
    refs = "".join(f'<Variable Type="Variable" Id="{label}"/>' for label, _ in gui)
    (mod / "Triggers").write_text(
        '<TriggerData><Library Id="Test"><Element Type="Variable" Id="A"><Identifier>Mixed</Identifier>'
        '<VariableType><Type Value="struct"/><TypeElement Type="Structure" Id="Record"/></VariableType></Element>'
        f'<Element Type="Structure" Id="Record">{refs}</Element>{elements}</Library></TriggerData>'
    )
    (body / "LibTest_h.galaxy").write_text("""
struct libTest_gs_Options {
    int lv_panel;
    int lv_input;
    int[8] lv_passwords;
    string lv_permissions;
};
libTest_gs_Options libTest_gv_Mixed;
""")
    (body / "LibTest.galaxy").write_text("""
void InitPanel() {
    libTest_gv_Mixed.lv_panel = DialogControlHookupStandard(c_triggerControlTypePanel, "UIContainer/Panel");
    libTest_gv_Mixed.lv_input = DialogControlHookupStandard(c_triggerControlTypeEditBox, "UIContainer/Panel/Input");
}
""")
    consumer = 'include "LibTest"\nvoid InitMap(){ libTest_gv_Mixed.lv_permissions = ""; }'
    state = scan_scripts(ET.Element("TriggerData"), consumer, {}, folder, [folder])
    assert state.rows == [(panel, "Control", [])], (state.rows, state.warnings)
    # UMS12 fingerprints nested lists and tuples differently.
    assert state.stock_members[panel] == hooks[panel], state.stock_members[panel]
    for extra in ('// DialogControlDestroyAll(42);',
                  'string caption="DialogControlDestroyAll";',
                  'native void DialogControlDestroyAll(int id);'):
        annotated = scan_scripts(ET.Element("TriggerData"), consumer+"\n"+extra, {}, folder, [folder])
        assert panel in annotated.stock_members, extra
    cleared = scan_scripts(ET.Element("TriggerData"), consumer +
                           "\nvoid Clear(int id){DialogControlDestroyAll(id);}", {}, folder, [folder])
    assert panel not in cleared.stock_members
    assert sum(line.startswith("ExternalUnboundMember") for line in state.warnings) == 3
    assert any(line.startswith("ExternalSkipped") for line in state.warnings)
print("PASS external library XML, AST and map references agree before projecting a control")
