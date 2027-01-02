"""Only static, non-escaping XML bindings may use identity-only readback."""
from pathlib import Path
import re
import sys
import xml.etree.ElementTree as ET
import quickjs

from ums_scenario.analysis.layout_defaults import routes, isolated
from ums_scenario.analysis.globals import ScriptState
from ums_scenario.fields import generate
from ums_scenario.parser.lexer import tokens, pairs
from ums_scenario.templates import galaxy
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from check_dialog_routes import verify_external_layouts

def passive_routes(hooks, docs, code):
    sources = [(name, ET.tostring(node, encoding="unicode")) for name, node in docs]
    return isolated(routes(hooks, sources)[1], code)


field="libExample_gv_ui.lv_icon"
layout='"UIContainer/Mark"'
kind="c_triggerControlTypeImage"
hooks={field:[[[],kind,layout]]}
doc=ET.fromstring('<Desc><Frame name="GameUI/UIContainer" file="GameUI"><Frame name="Mark" template="Kit/Plain"/></Frame></Desc>')
base=ET.fromstring('<Desc><Frame name="Plain"><Texture val="image.dds"/></Frame></Desc>')
docs=[("Kit",base),("App",doc)]
source=f"UI libExample_gv_ui; void Start(){{ {field}=DialogControlHookupStandard({kind},{layout}); }}"
proof=passive_routes(hooks,docs,[source])
assert proof=={field:(kind,layout)}
assert not isolated([(field, (kind, layout)), (field, (kind, layout))], [source])

# Check the adapter-facing path with an unresolved import and a mutation
# originating in another library. Both invalidate the XML-only proof.
from tempfile import TemporaryDirectory
from ums_scenario.analysis.layout_defaults import external
with TemporaryDirectory() as temp:
    root = Path(temp)
    directory = root / "Base.SC2Data/UI/Layout"
    directory.mkdir(parents=True)
    (directory / "DescIndex.SC2Layout").write_text(
        '<Desc><Include path="UI/Layout/Kit.SC2Layout"/><Include path="UI/Layout/App.SC2Layout"/></Desc>')
    for stem, node in docs:
        (directory / (stem + ".SC2Layout")).write_text(ET.tostring(node, encoding="unicode"))
    project = {"LibA": ("", source)}
    assert external([root], hooks, 'include "LibA"', project)[1] == proof
    assert not external([root], hooks, 'include "Unknown"', project)[1]
    project["LibB"] = ("", "void Change() { Unknown(" + field + "); }")
    assert not external([root], hooks, 'include "LibA"\ninclude "LibB"', project)[1]
print("PASS unresolved includes, duplicate claims and cross-library writes reject isolated UI")
for extra in [f"Unknown({field});","Unknown(libExample_gv_ui);",f"{field}=0;",
              f"DialogControlHookupStandard({kind},{layout});",f"DialogControlHookupStandard({kind},path);"]:
    assert not passive_routes(hooks,docs,[source,"void Use(){"+extra+"}"])
assert not passive_routes(hooks,docs+docs,[source])
other=ET.fromstring('<Desc><Animation target="UIContainer/Mark"/></Desc>')
assert not passive_routes(hooks,docs+[("Other",other)],[source])
ET.SubElement(base[0],"Animation")
assert not passive_routes(hooks,docs,[source])

state=ScriptState()
state.rows.append((field,"Control",[]))
state.stock_members.update(hooks)
state.passive_layouts.update(proof)
code,report=generate("",(),(),expanded=True,scripts=state)
assert f"Supported\tControl\t{field}\tPassive XML" in report
def verify(script):
    stream=list(tokens(script))
    verify_external_layouts(stream,pairs(stream),report.splitlines())
verify(code)
def caption_check(script, rows):
    stream=list(tokens(script))
    verify_external_layouts(stream,pairs(stream),rows.splitlines())

panel="c_triggerControlTypePanel"
label="c_triggerControlTypeLabel"
panel_rows=report.replace(kind,panel).replace("Passive XML binding.", "Hidden XML panel.")
caption_check(code.replace(kind,panel),panel_rows)
label_rows=report.replace(kind,label).replace("Passive XML binding.", "Immutable XML label.")
caption_rows=label_rows+f'\nInitialCaption69\tControl\t{field}\t"Caption"\n'
caption_script=code.replace(kind,label)
hook=f'UMSX_DialogControlHookupStandard({label},{layout});'
setter=f'UMSX_libNtve_gf_SetDialogItemText({field},StringExternal("Caption"),PlayerGroupAll());'
assert caption_script.count(hook)==1
bound=caption_script.replace(hook,hook+setter)
caption_check(bound,caption_rows)
for body,rows in ((code,panel_rows.replace(panel,kind)), (bound,label_rows),
                  (caption_script,caption_rows), (bound.replace('"Caption"','"Other"'),caption_rows),
                  (bound.replace(setter,setter+setter),caption_rows),
                  (bound.replace(hook,""),caption_rows)):
    try:
        caption_check(body,rows)
    except ValueError:
        continue
    raise AssertionError("Invalid XML panel or initial caption passed")

for phase in range(3):
    suffix=f"{layout},{phase}))"
    assert suffix in code
    try:
        verify(code.replace(suffix,f"{layout},9))"))
    except ValueError:
        continue
    raise AssertionError("Missing validation phase")

vm=quickjs.Context()
body=galaxy("PassiveLayout49").split("{",1)[1]
vm.eval("""
let saved=0,live="0",exists=true,path="UIContainer/Mark",kind=9;
function UMS_SaveInt(k,v){saved=v;}
function UMS_LoadInt(){return saved;}
function libA55E0401_gf_GuiGet(){return live;}
function DataTableValueExists(){return exists;}
function DataTableGetString(){return path;}
function DataTableSetString(){}
function DialogControlGetType(id){if(id<=0)throw Error("invalid getter");return kind;}
const IntToString=String;
function probe(key,id,kind,path,phase){"""+re.sub(r"(?m)^    (int|string|bool) ","    let ",body))
vm.eval("""
function test(id,phase){return probe("key",id,9,"UIContainer/Mark",phase);}
for(let i=0;i<100;i++){
    live="0";
    if(!test(0,0)||!test(7,1)||!test(0,2)||test(7,2))throw Error("vacancy");
    live="1";
    if(!test(7,0)||!test(0,1)||!test(42,2)||test(0,2))throw Error("rebind");
    exists=false;if(test(42,2))throw Error("stamp");exists=true;
    kind=8;if(test(42,2))throw Error("type");kind=9;
    path="Other";if(test(42,2))throw Error("path");path="UIContainer/Mark";
    saved=0;if(test(42,1))throw Error("corruption");
}
""")
