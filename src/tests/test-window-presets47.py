"""A preset must recreate a closed, typed family without re-entering the author helper."""
import quickjs

from ums_scenario.fields import dialog_families, generate
from ums_scenario.presentation import binding_key

source = """
struct Page { int lv_window; int lv_edge; int lv_caption; };
Page gv_book;
void Panel() {
    DialogCreate(480,240,c_anchorCenter,0,0,true);
    DialogSetVisible(DialogLastCreated(),PlayerGroupAll(),true);
}
void Preset() {
    Panel();
    DialogSetFullscreen(DialogLastCreated(),true);
}
void Build() {
    int width;
    width=80;
    Award();
    Preset();
    DialogSetVisible(DialogLastCreated(),PlayerGroupAll(),false);
    gv_book.lv_window=DialogLastCreated();
    libNtve_gf_CreateDialogItemLabel(DialogLastCreated(),width,50,c_anchorCenter,0,0,StringExternal("Param/label"),ColorWithAlpha(0,0,0,0),false,2.0);
    libNtve_gf_SetDialogItemRenderPriority(DialogControlLastCreated(),513,PlayerGroupAll());
    gv_book.lv_caption=DialogControlLastCreated();
    libNtve_gf_CreateDialogItemImage(DialogLastCreated(),90,50,c_anchorCenter,0,0,StringExternal("Param/edge"),"Border.dds",c_triggerImageTypeNormal,false,Color(0,0,0),c_triggerBlendModeNormal);
    gv_book.lv_edge=DialogControlLastCreated();
    DialogControlSetPositionRelative(gv_book.lv_caption,PlayerGroupAll(),c_anchorCenter,DialogControlLastCreated(),c_anchorCenter,0,0);
}
text Tip(int player) { return libNtve_gf_DialogItemTooltip(gv_book.lv_edge,player); }
"""
parent="gv_book.lv_window"
caption="gv_book.lv_caption"
edge="gv_book.lv_edge"
def families(src, **kwargs):
    presets={}
    result=dialog_families(src,presets=presets,**kwargs)
    return presets,result
presets,(windows,children,private)=families(source)
assert presets=={parent:["Preset",[caption,edge],[[caption,edge]]]},presets
assert not private and list(children)==[caption,edge]
assert all(x not in windows[parent] for x in ["Award","Panel(","Preset(","DialogItem"])
assert "80, 50" in children[caption][1] and "513" in children[caption][1]
assert children[edge][0]==parent
plain=(source.replace("struct Page { int lv_window; int lv_edge; int lv_caption; };\nPage gv_book;",
                      "int gv_window; int gv_caption; int gv_edge;").replace("gv_book.lv_","gv_"))
assert families(plain)[0]["gv_window"][1]==["gv_caption","gv_edge"]
for original,replace in [
    ("    Panel();","    Preset();"),
    ("    Panel();","    Panel(); Wait(0.0,c_timeGame);"),
    ("    Panel();","    Panel(); Pay();"),
    ("    Panel();","    if (true) { Panel(); }"),
    ("    Panel();","    Panel(); Panel();"),
    ("    Preset();","    Preset(); Wait(0.0,c_timeGame);"),
    ("width=80;","width=Cost();"),
    ("width=80;","width=80; width+=1;"),
    ("    Award();","    Award(); Use(gv_book);"),
    ("    Award();","    Award(); Use(gv_book.lv_edge);"),
    ("480,240","RandomInt(7,8),240"),
    ("gv_book.lv_edge=DialogControlLastCreated();","gv_book.lv_edge=Other();"),
    ("c_anchorCenter,DialogControlLastCreated()","c_anchorCenter,gv_book.lv_caption"),
    ("c_anchorCenter,DialogControlLastCreated()","c_anchorCenter,Other()"),
    ("513,PlayerGroupAll()","Read(),PlayerGroupAll()"),
    ("int lv_edge","bool lv_edge"),
    ("void Build()", "void Build(funcref<Panel> Preset)"),
    ("void Build()", "void Build(funcref<Panel> DialogCreate)"),
    ("void Build()", "void Build(Page gv_book)"),
    ("void Build()", "void Build(int c_anchorCenter)"),
    ("void Build()", "void Panel(){Award();} void Build()"),
    ("void Build()", "void DialogSetFullscreen(int d,bool b){Award();} void Build()"),
    ("void Build()", "text libNtve_gf_DialogItemTooltip(int a,int b){Use(a);return null;} void Build()"),
    ("gv_book.lv_edge,player","gv_book.lv_edge,player,42"),
]:
    assert original in source
    assert not families(source.replace(original,replace))[0],replace
assert not families(source,include_names={"gv_book"})[0]
assert not families(source,include_names={"Preset"})[0]
print("PASS AST window presets follow nested helper bodies, typed members and relative links but exclude effects and aliases")

code,report=generate(source,[],[],expanded=True)
assert report.count("WindowPreset\t")==1 and report.count("ChildRebind\t")==2,report
assert report.count("Partial\t")==1 and f"Partial\tDialog\t{parent}\t" in report
assert all(f"Supported\tControl\t{name}\t" in report for name in (caption,edge))
assert f"BuilderAnchor49\tControl\t{caption}\t{edge}" in report
assert "Award(" not in code and "Preset(" not in code and "Panel(" not in code
def function(name):
    start=code.index("void "+name+"(")
    end=start
    depth=0
    for i,c in enumerate(code[start:],start):
        if c=="{":depth+=1
        if c=="}":
            depth-=1
            if depth==0:
                end=i+1
                break
    return code[start:end].replace("void "+name,"function "+name).replace("string k;","let k;")
parent_id="UMSX_UI"+binding_key(parent,"Dialog")
children=["UMSX_Child"+binding_key(c,"Control") for c in (caption,edge)]
prep=function("UMS_AutoPrepareFields")
assert prep.index(parent_id)<prep.index(children[0])<prep.index(children[1])
ctx=quickjs.Context()
ctx.eval("""
let gv_book={}, made=0, windowId=0, lastChild=0, priority=0, errors=0, restored=0, stopped=false;
let live=true, present=2, owner={};
let c_anchorCenter=1,c_triggerImageTypeNormal=2,c_triggerBlendModeNormal=3,c_invalidDialogControlId=-1;
function must(v){if(!v)throw Error("unexpected constructor state");}
function DialogCreate(w,h){must(w===480 && h===240);return windowId=++made;}
function DialogLastCreated(){return windowId;}
function DialogSetFullscreen(id,full){must(id===windowId && full);}
function DialogSetVisible(id,pg,visible){must(id===windowId);}
function libNtve_gf_CreateDialogItemLabel(id,w,h){
    must(id===windowId && w===80 && h===50);
    if(stopped)return -1;
    owner[++made]=id;return lastChild=made;
}
function libNtve_gf_SetDialogItemRenderPriority(c,p){must(c===lastChild && p===513);priority++;}
function libNtve_gf_CreateDialogItemImage(id,w){must(id===windowId && w===90);owner[++made]=id;return lastChild=made;}
function DialogControlLastCreated(){return lastChild;}
function DialogControlGetDialog(c){return owner[c];}
function StringExternal(s){return s;}
function Color(){return 0;}
function ColorWithAlpha(){return 0;}
function PlayerGroupAll(){return 1;}
function UMS_LoadBool(k){return live;}
function UMS_LoadInt(k){return present;}
function UMSX_Control(k,c,save){must(!save && owner[c]===windowId);restored++;}
function DataTableSetString(){errors++;}
function UMS_RegisterControl(k,id){must(!id);}
function UMSL47_ForgetControl(c){}
function DialogControlDestroy(c){delete owner[c];}
"""+"\n".join(map(function,[parent_id,*children]))+prep+"""
for(let i=0;i<100;i++){
    gv_book={lv_window:0, lv_caption:0, lv_edge:0};
    const before=made;
    live=true;present=2;
    UMS_AutoPrepareFields();
    UMS_AutoPrepareFields();
    must(made===before+3 && gv_book.lv_caption===made-1 && gv_book.lv_edge===made);
    gv_book.lv_caption=0;
    UMS_AutoPrepareFields();
    must(made===before+4 && gv_book.lv_caption===made && gv_book.lv_edge===made-1);
    present=1;
    UMS_AutoPrepareFields();
    must(gv_book.lv_caption===-1 && gv_book.lv_edge===-1);
}
must(!errors && priority===200 && restored===600);
present=2;stopped=true;
UMS_AutoPrepareFields();
must(errors===2 && priority===200 && gv_book.lv_caption===-1);
""")
print("PASS projected family x100 rebuilds in source order, skips existing controls and protects stale LastCreated on failure")

import sys
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from check_compiled import verify_presets, tokens, pairs
from ums_scenario.presentation import observed_calls

def verify(src):
    stream=list(tokens(src))
    return verify_presets(stream,pairs(stream),report.splitlines())

packed=observed_calls(source+"\n"+code)
from ums_scenario.verification.registered_controls import verify as check_builders
def check_anchor(script, evidence):
    stream=list(tokens(script))
    check_builders(stream,pairs(stream),evidence.splitlines())
check_anchor(packed,report)
for script,evidence in [
    (packed.replace("!UMSF49_BuilderAnchor(k,", "!Missing(k,"),report),
    (packed.replace('!UMSF49_BuilderAnchor("','!Missing("'),report),
    (packed,report.replace("BuilderAnchor49","Missing")),
]:
    try:
        check_anchor(script,evidence)
    except ValueError:
        continue
    raise AssertionError("unchecked sibling")
assert verify(packed)=={"dialogs":1,"children":2,"relativeLinks":1}
for wrong in [
    packed.replace("UMSX_EndLayout();",""),
    packed.replace("UMSX_DialogControlSetPositionRelative","DialogControlSetPositionRelative"),
    packed.replace(children[1]+"();",children[0]+"();"),
    packed.replace("UMS_RegisterControl(k,gv_book.lv_edge);",""),
    packed.replace("gv_book.lv_window, 80, 50","another, 80, 50"),
    packed.replace("gv_book.lv_caption=DialogControlLastCreated();","gv_book.lv_edge=DialogControlLastCreated();"),
]:
    assert wrong!=packed
    try:
        verify(wrong)
    except ValueError as exc:
        assert "preset" in str(exc)
    else:
        raise AssertionError("unverified packaged preset")
print("PASS packaged presets reject missing links, wrong parents, rebound controls and changed creation order")

from check_preset_layout import exercise
from tracked_source import tracked_source
runtime=tracked_source()
preset,=[r for r in report.splitlines() if r.startswith("WindowPreset")]
assert exercise(packed,preset,runtime)==(2,300)
print("PASS relative anchor journal x100 across three seats after fresh IDs and retained sessions")

from ums_scenario.catalog.control_reads import CONTROL_READS
from ums_scenario.frontend.recovery_ast import _signatures
from check_control_reads import catalog
import os
import json
import xml.etree.ElementTree as ET

catalogue=json.loads(_signatures())["core"]
assert len(CONTROL_READS)==11
for name in CONTROL_READS:
    sample=source.replace("libNtve_gf_DialogItemTooltip",name)
    sample=sample.replace("text Tip",catalogue[name][0]+" Tip")
    assert families(sample)[0]==presets,name
    assert not families(sample.replace(" Tip(int player)", " Tip(int player, funcref<Preset> "+name+")"))[0]
    assert not families(sample.replace("gv_book.lv_edge,player","gv_book.lv_edge,player,3"))[0]
    assert not families(sample.replace("gv_book.lv_edge,player","player,gv_book.lv_edge"))[0]
    assert not families(sample.replace("return "+name,"return "+name+"Extra"))[0]
print("PASS all 11 direct NativeLib getters borrow only the first argument with verified signatures and scopes")
if os.getenv("NATIVE") and Path(os.environ["NATIVE"]).is_file():
    xml=ET.parse(os.environ["NATIVE"]).getroot()
    assert catalog(xml)==CONTROL_READS
    fn=next(item for item in xml.iter("Element") if item.findtext("Identifier")=="DialogItemTooltip")
    fn.append(ET.Element("FunctionCall",Library="Ntve",Type="FunctionCall",Id="FFFF"))
    assert set(CONTROL_READS)-catalog(xml).keys()=={"libNtve_gf_DialogItemTooltip"}
    print("PASS NativeLib AST rejects extra code in a getter that would otherwise qualify")
