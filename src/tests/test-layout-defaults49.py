"""Resolve inherited alpha conservatively and replay only an actual future override."""
import re
import quickjs
import xml.etree.ElementTree as ET
from ums_scenario.analysis.layout_defaults import routes
from ums_scenario.templates import galaxy
from ums_scenario.analysis.globals import ScriptState
from ums_scenario.fields import generate

def transparent_routes(hooks, docs):
    sources = [(name, ET.tostring(node, encoding="unicode")) for name, node in docs]
    return routes(hooks, sources)[0]


path="libTest_gv_ui.lv_panel"
hooks={path:[[[], "c_triggerControlTypePanel", '"UIContainer/Effect"']]}
base=ET.fromstring('<Desc><Frame name="Invisible"><Alpha val="0"/></Frame></Desc>')
doc=ET.fromstring('<Desc><Frame name="GameUI/UIContainer" file="GameUI"><Frame name="Effect" template="Base/Invisible"/></Frame></Desc>')
docs=[("Base",base),("App",doc)]
proof=transparent_routes(hooks,docs)
assert path in proof
assert not transparent_routes(hooks,docs+[docs[0]])
assert not transparent_routes(hooks,docs+[docs[1]])
assert not transparent_routes(hooks,docs[1:])
base[0].set("template","Base/Invisible")
assert not transparent_routes(hooks,docs)
del base[0].attrib["template"]
ET.SubElement(doc[0][0],"Alpha",val="255")
assert not transparent_routes(hooks,docs)
state=ScriptState()
state.rows.append((path,"Control",[]))
state.stock_members.update(hooks)
state.transparent_layouts.update(proof)
code,report=generate("",(),(),expanded=True,scripts=state)
assert f"UMSF49_RestoreTransparent(k,{path});" in code
assert "TransparentLayout49" in report
body=galaxy("TransparentLayout49").split("{",1)[1]
vm=quickjs.Context()
vm.eval("""
let c_maxPlayers=4,c_playerTypeUser=1,c_playerStatusActive=1,events=[],error="",count=0;
const PlayerType=()=>1,PlayerStatus=()=>1,IntToString=String,UMS_GetMappedPlayer=p=>4-p;
const UMS_LoadInt=k=>k=="ku3Type"?0:4, UMS_LoadBool=k=>k=="ku2F";
const DataTableValueExists=(_,k)=>k.startsWith("UMS.fade.10."), DataTableGetString=()=>error;
const PlayerGroupSingle=p=>p;
function UMSX_Control(key,id,save){if(save)throw Error();count++;}
function DialogControlFadeTransparency(id,p,time,val){events.push([id,p,time,val]);}
function restore(key,id){"""+re.sub(r"(?m)^    (int|string) ","    let ",body))
vm.eval("""
for(let i=0;i<100;i++){
    events=[];
    restore("k",10);
    if(JSON.stringify(events)!=="[[10,3,0,100]]")throw Error("seat mapping");
    events=[];restore("k",12);
    if(events.length)throw Error("untouched frame");
}
error="corrupt";restore("k",10);
if(events.length || count!==201)throw Error("invalid transfer");
""")

from pathlib import Path
import sys
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from check_dialog_routes import verify_external_layouts
from ums_scenario.parser.lexer import tokens,pairs
def audit(text):
    stream=list(tokens(text))
    verify_external_layouts(stream,pairs(stream),report.splitlines())
audit(code)
for damaged in ("100.0);", "UMSF49_RestoreTransparent(k,"):
    try:
        audit(code.replace(damaged,"bad"))
    except ValueError:
        continue
    raise AssertionError(damaged)

# The packaging pass must leave the restore operation native, otherwise
# saving again writes a fade that never existed at the checkpoint.
from ums_scenario.presentation import observed_adapter, observed_calls
fade = "DialogControlFadeTransparency(id,pg,0.0,100.0);"
packed = observed_adapter(fade+"\n"+code+"\n"+fade)
assert packed.count("UMSX_DialogControlFadeTransparency(")==2
assert observed_calls(fade)=="UMSX_"+fade
assert "DialogControlFadeTransparency(id,PlayerGroupSingle(player)" in packed
assert "UMSX_DialogControlFadeTransparency(id,PlayerGroupSingle(player)" not in packed
