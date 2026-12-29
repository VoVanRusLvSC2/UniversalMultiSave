"""Only executable, direct call nodes may receive a native observer."""
from xml.etree import ElementTree as ET
from ums_scenario.analysis.actions import observer_sites, route_observers, route_libraries
from ums_scenario.presentation import observed_calls

call="DialogControlSetVisible /* marker */ (Next(), PlayerGroupAll(), true)"
fragment='string s="📦 DialogControlSetVisible()"; // DialogControlSetVisible()\n'+call+";"
assert route_observers(fragment)==fragment.replace(call,"UMSX_"+call)
for prefix,suffix in [("",""),("if (active) { ",";"),("} ",";"),("void Show(){ ","; }")]:
    text=prefix+call+suffix
    assert observed_calls(text)==prefix+"UMSX_"+call+suffix,text
    assert observed_calls(observed_calls(text))==observed_calls(text)
for text in ["void TimerStart(int t);","void TimerStart(int t){} void F(){TimerStart(0);}",
             "void F(){obj.TimerStart(0);}","// TimerStart()","TimerStart(unfinished"]:
    assert route_observers(text)==text,text
nested="if (ready && CatalogReferenceSet(Ref(),P(),Get())) { TimerStart(GetTimer(),1,1,false); }"
assert [n for _,_,n in observer_sites(nested)]==["CatalogReferenceSet","TimerStart"]
tree=ET.fromstring('<TriggerData><Library Id="ABC"><Element><ScriptCode>'+call+';</ScriptCode></Element></Library></TriggerData>')
source="void libABC_Init(){"+call+";}"
assert route_libraries(tree,source)==source.replace(call,"UMSX_"+call)
assert tree.find(".//ScriptCode").text=="UMSX_"+call+";"
print("PASS AST observer routes direct calls only, including GUI block fragments, libraries, Unicode and nested conditions")

# A declaration after the first use shadows the native call in both forms.
root = ET.fromstring("""<TriggerData>
<Library Id="U"><Element><ScriptCode>TimerStart(0);</ScriptCode></Element></Library>
<Library Id="A55E0401"><Element><ScriptCode>DialogControlSetVisible(x,p,true);</ScriptCode></Element></Library>
<Element Type="CustomScript"><ScriptCode>void Menu(){ TimerStart(0); }</ScriptCode></Element>
</TriggerData>""")
code = """// 🐉
void libU_Run(){ TimerStart(0); DialogControlSetVisible(x,p,true); }
void Menu(){ TimerStart(0); DialogControlSetVisible(x,p,true); }
void Other(){ DialogControlSetVisible(x,p,true); }
void TimerStart(int t){}
"""
before = ET.tostring(root)
after = route_libraries(root, code)
assert after.count('UMSX_DialogControlSetVisible(') == 2
assert 'void Other(){ DialogControlSetVisible(x,p,true); }' in after
assert 'UMSX_TimerStart' not in after
assert ET.tostring(root) == before
assert route_libraries(root, after) == after
