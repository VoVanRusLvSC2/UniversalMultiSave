"""List and fade observations must also reach local helpers and libraries."""
from ums_scenario.presentation import observed_calls
from ums_scenario.analysis.actions import ACTION_IDS,route_libraries,route_xml,adapter_id,call_audit
import xml.etree.ElementTree as ET

for fn,uid,tail in (
    ("DialogControlFadeTransparency","C609209E",",Duration(),Percent()"),
    ("DialogControlAddItem","35C389F3",",Caption()"),
    ("DialogControlRemoveItem","4555558B",",Current()"),
    ("DialogControlRemoveAllItems","E4F31187",""),
):
    call=fn+" /* preserve */ (\nGetId(), Players()"+tail+");"
    body='void libMine_Animate(){string s="'+fn+'()"; if (ok) { '+call+' '+call+' } // '+fn+'()\n}'
    target=body.replace(call,"UMSX_"+call)
    assert observed_calls(body)==target,fn
    assert observed_calls(target)==target
    xml=ET.fromstring(f'<TriggerData><Library Id="Mine"><Element Type="FunctionCall"><FunctionDef Library="Ntve" Id="{uid}"/><ScriptCode/></Element></Library></TriggerData>')
    xml.find(".//ScriptCode").text=call
    assert route_libraries(xml,body)==target
    assert xml.find(".//ScriptCode").text=="UMSX_"+call
    route_xml(xml)
    assert xml.find(".//FunctionDef").get("Id")==adapter_id(fn)
    assert "AdapterBypass" not in call_audit({"a":body},{"a":target})
    shadow="void "+fn+"(){} void Caller(){"+fn+"();}"
    assert observed_calls(shadow)==shadow
print("PASS AST routes list and fade calls in custom libraries, conditions and multiline GUI fragments exactly once")

from ums_scenario.presentation import observe_actions
fragment="""
if (enabled) { DialogControlAddItem(Next(), Players(), Caption()); TimerRestart(Get()); }
// TimerStart(Get(),1,false,0);
DialogControlFadeTransparency /* keep me */ (
  GetId(), Players(), Delay(), EndValue());
"""
counts={}
result=observe_actions(fragment,{},counts,{})
assert result==fragment.replace("DialogControlAddItem","UMSX_AddItem").replace("TimerRestart","UMSX_Restart").replace("DialogControlFadeTransparency","UMSX_Fade")
assert counts=={"DialogControlAddItem":1,"TimerRestart":1,"DialogControlFadeTransparency":1}
assert observe_actions(result,{},counts,{})==result
print("PASS generated recipes preserve comments and nested argument evaluation for multiple actions per line")


compact = '''// 🚀🚀 One line can contain a constructor and a handoff.
libNtve_gf_CreateDialogItemLabel(win,100,20,1,0,0,StringToText(");"),tint,true,seconds); caption=DialogControlLastCreated();
TerrainShowRegion(RegionFromId(7),true); TerrainShowRegion(RegionFromId(8),false);
'''
recipes, compact_counts = {}, {}
compact_result = observe_actions(compact, recipes, compact_counts, {})
assert compact_result.count("caption=DialogControlLastCreated();") == 1
assert compact_result.count('StringToText(");")') == 1
assert compact_result.count("UMSX_Observe(") == 2 and compact_counts["TerrainShowRegion"] == 2
assert set(recipes.values()) == {"TerrainShowRegion(RegionFromId(7),true);", "TerrainShowRegion(RegionFromId(8),false);"}
conditional = "if (flag) {TerrainShowRegion(RegionFromId(7),true);} else {Skip();}"
decorated = observe_actions(conditional, {}, {}, {})
assert decorated.index("UMSX_Observe(") < decorated.index("} else")
assert decorated.endswith("} else {Skip();}")
print("PASS Recovery statement boundaries separate visual calls and handoffs without moving effects outside conditions")

from pathlib import Path
import sys
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from check_compiled import journal_sites
from ums_scenario.parser.lexer import tokens,pairs
def sites(script):
    stream=list(tokens(script))
    return journal_sites(stream,pairs(stream))

code="void libA55E0401_gf_GuiFadeIn(){DialogControlFadeTransparency(id,pg,0,0);} void UMSX_Fade(){DialogControlFadeTransparency(id,pg,0,0);}"
assert sites(code+body)["raw"]=={fn:2}
assert sites(code+target)=={"observed":{fn:2},"raw":{}}
assert sites("void Helper(){"+result+"}")["observed"]=={"DialogControlAddItem":1,"DialogControlFadeTransparency":1}
print("PASS packed journal inspection separates map actions from internal native calls")

image_calls="""void Create(){
    UMSX_DialogControlCreate(panel,c_triggerControlTypeImage);
    UMSX_DialogControlCreateInPanel(parent,c_triggerControlTypeImage);
    UMSX_libNtve_gf_SetDialogItemImage(item,value,group);
    DialogControlSetPropertyAsString(item,4,group,value);
}"""
assert sites(image_calls)=={"observed":{"DialogControlCreate":1,"DialogControlCreateInPanel":1,
    "libNtve_gf_SetDialogItemImage":1},"raw":{"DialogControlSetPropertyAsString":1}}
print("PASS packed image creation, nested image and texture write routing")

film="""int UMS_FilmOverlay(string path,playergroup viewers){
    control=DialogControlCreate(uwFilmDialog,c_triggerControlTypeCutscene);
    control=DialogControlCreate(uwFilmDialog,c_triggerControlTypeImage);
}"""
assert sites(film)=={"raw":{"DialogControlCreate":1},"observed":{},"filmOverlay":{"DialogControlCreate":1}}
print("PASS film overlay is counted separately without hiding an ordinary image constructor")

# Every registered UI adapter must be visible to the packed-script audit.
for name in ACTION_IDS:
    if "Dialog" not in name:
        continue
    raw="void Apply(){"+name+"(x);}"
    assert sites(raw)["raw"] == {name:1}
    assert sites(observed_calls(raw)) == {"observed":{name:1},"raw":{}}, name
print("PASS packed journal inventory follows every registered dialog adapter")

film_actions="""void UMS_FilmRelease(){DialogDestroy(uwFilmDialog);DialogDestroy(gv_menu);}
void UMS_FilmOverlay(){
    DialogControlSetFullDialog(control,viewers,true);
    libNtve_gf_SetDialogItemRenderType(control,c_triggerRenderTypeHDR,viewers);
    DialogControlSetFullDialog(gv_item,viewers,true);
    DialogDestroy(uwFilmDialog);
}
void Story(){DialogDestroy(uwFilmDialog);}
"""
assert sites(film_actions)=={
    "observed":{}, "raw":{"DialogDestroy":2,"DialogControlSetFullDialog":1},
    "filmOverlay":{"DialogDestroy":2,"DialogControlSetFullDialog":1,"libNtve_gf_SetDialogItemRenderType":1},
}
print("PASS only exact film function and argument combinations are grouped as overlay effects")
