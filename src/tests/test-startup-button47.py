"""Only publish the static button proof when both ownership checks succeed."""
from ums_scenario.fields import generate
from ums_scenario.analysis.globals import ScriptState

source = """
int gv_panel;
int gv_shop;
trigger gt_open;
bool gt_open_Func(bool testConds,bool runActions){
    DialogCreate(300,100,c_anchorCenter,0,0,true);
    gv_panel=DialogLastCreated();
    libNtve_gf_CreateDialogItemButton(gv_panel,100,30,c_anchorCenter,0,0,StringToText(""),StringExternal("Buy"),"Buy.dds");
    gv_shop=DialogControlLastCreated();
    DialogControlSetVisible(DialogControlLastCreated(),PlayerGroupAll(),true);
    return true;
}
void gt_open_Init(){
    gt_open=TriggerCreate("gt_open_Func");
    TriggerAddEventMapInit(gt_open);
}
void InitTriggers(){gt_open_Init();}
void InitMap(){InitTriggers();}
void Purchase(){
    if (EventDialogControl()==gv_shop) {
        DialogControlSetEnabled(gv_shop,PlayerGroupSingle(EventPlayer()),false);
    }
}
"""


def compile_shop(script, external=()):
    return generate(script,[],[],expanded=True,scripts=ScriptState(include_names=set(external)))


code, report=compile_shop(source)
claim="Supported\tControl\tgv_shop\tPrivate startup button"
assert claim in report,report[:1500]
panel="Supported\tDialog\tgv_panel\tPrivate startup window"
assert panel in report
for target in ["gv_panel","DialogLastCreated()"]:
    for setter,arg in [("DialogSetEnabled","false"),("DialogSetOffscreen","true"),
                       ("DialogSetRenderPriority","0"),("DialogSetChannel","2"),
                       ("DialogSetTransparency","0.25")]:
        extra=f"void Later(){{{setter}({target},{arg});}}"
        assert panel in compile_shop(source+extra)[1],extra
        assert panel not in compile_shop(source+extra+f"void {setter}(int x,int y){{}}")[1]
    assert panel not in compile_shop(source+f"void Later(){{DialogSetObservedType({target},1);}}")[1]
    assert panel not in compile_shop(source+f"void Later(){{DialogSetChannel({target});}}")[1]
print("PASS startup dialog proof accepts verified surface setters and rejects ambiguous bindings")
for target in ["gv_panel","DialogLastCreated()"]:
    extra="void Later(){DialogSetTitle("+target+',StringToText("New"));}'
    assert panel not in compile_shop(source+extra)[1]

assert "UMSX_Control(k,gv_shop,true)" in code and "UMSX_Control(k,gv_shop,false)" in code
for bad in [
    'void Later(){trigger local=TriggerCreate("gt_open_Func");}',
    "void Later(){TriggerExecute(gt_open,true,false);}",
    "void Later(){gt_open_Func(false,true);}",
    "void Later(){DialogControlSetSize(gv_shop,PlayerGroupAll(),100,20);}",
    "void Later(){DialogControlSetSize(DialogControlLastCreated(),PlayerGroupAll(),100,20);}",
    "void Later(){Forward(gv_shop);}",
    "void Later(){DialogDestroy(gv_panel);}",
]:
    assert claim not in compile_shop(source+bad)[1],bad
for name in ["gt_open","gt_open_Func","gv_shop","gv_panel"]:
    assert claim not in compile_shop(source,[name])[1],name
for extra in ["TriggerExecute(TriggerGetCurrent(),true,false);","UnknownHelper();","Wait(0,c_timeGame);"]:
    assert claim not in compile_shop(source.replace("return true;",extra+" return true;"))[1]
assert claim not in compile_shop(source.replace("TriggerAddEventMapInit(gt_open);",""))[1]
print("PASS startup button proof requires private ownership, fixed callback, stable recipe and flag-only writes")

from pathlib import Path
import sys
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from check_compiled import verify_startup_ui
from ums_scenario.parser.lexer import tokens, pairs
from ums_scenario.presentation import binding_key


def check_packed(script):
    stream=list(tokens(script))
    verify_startup_ui(stream,pairs(stream),report.splitlines())


check_packed(code)
for field,kind in [("gv_shop","Control"),("gv_panel","Dialog")]:
    key=binding_key(field,kind)
    for broken in [code.replace("UMS_Register"+kind+"(k,"+field+")","Skip()"),
                   code.replace('k="'+key+'"','k="Wrong"'),
                   code.replace("UMSX_UI"+binding_key("gv_panel","Dialog")+"();","Skip();")]:
        try:
            check_packed(broken)
        except ValueError:
            continue
        raise AssertionError(field)
print("PASS packed startup UI rejects missing registration, swapped keys and skipped parent recreation")


label_source = source.replace("libNtve_gf_CreateDialogItemButton","libNtve_gf_CreateDialogItemLabel").replace(
    'StringToText(""),StringExternal("Buy"),"Buy.dds"', 'StringExternal("Buy"),Color(100,50,0),false,0.0')
label_source += 'void Price(){libNtve_gf_SetDialogItemText(gv_shop,PriceText(),PlayerGroupAll());}'
label_claim = "Private startup label under gv_panel"
label_code, label_report=compile_shop(label_source)
assert label_claim in label_report and panel in label_report and "1 text writes" in label_report,label_report
assert "PriceText" not in label_code
for bad in [
    label_source.replace("false,0.0","true,1.0"),
    label_source.replace("PriceText(),PlayerGroupAll()", "PriceText(),PlayerGroupSingle(2)"),
    label_source.replace('StringExternal("Buy")',"Dynamic()"),
    label_source+"void Edit(){libNtve_gf_SetDialogItemStyle(gv_shop,Style(),PlayerGroupAll());}"
]:
    assert label_claim not in compile_shop(bad)[1]


def verify_label(script):
    stream=list(tokens(script))
    verify_startup_ui(stream,pairs(stream),label_report.splitlines())


packed=label_code.replace("libNtve_gf_CreateDialogItemLabel(", "UMSX_libNtve_gf_CreateDialogItemLabel(")
packed+='void Price(){UMSX_libNtve_gf_SetDialogItemText(gv_shop,PriceText(),PlayerGroupAll());}'
verify_label(packed)
for bad in [packed.replace("UMSX_libNtve","libNtve"),packed.replace("UMSX_libNtve_gf_SetDialogItemText","Skip"),
            packed.replace("UMSX_libNtve_gf_CreateDialogItemLabel","Skip")]:
    try:
        verify_label(bad)
    except ValueError:
        continue
    raise AssertionError("unobserved caption")
print("PASS startup label keeps changing localized captions, excludes timed text and requires packed observers")

def with_art(chain):
    return source.replace("gv_shop=DialogControlLastCreated();",chain+" gv_shop=DialogControlLastCreated();")


image='libNtve_gf_SetDialogItemImage(DialogControlLastCreated(),"Buy2.dds",PlayerGroupAll());'
style='libNtve_gf_SetDialogItemImageType(DialogControlLastCreated(),c_triggerImageTypeNormal,PlayerGroupAll());'
art, art_report=compile_shop(with_art(image+style))
assert claim in art_report,art_report[:400]
child=next(line for line in art.splitlines() if line.startswith("void UMSX_Child") and '"Buy2.dds"' in line)
assert child.index('return;') < child.index(image) < child.index(style) < child.index('gv_shop=DialogControlLastCreated()')
for bad in (image.replace('PlayerGroupAll()', 'PlayerGroupSingle(1)'),
            image.replace('"Buy2.dds"', 'NextTexture()'), 'Wait(0,c_timeGame);'+image,
            'if(testConds){'+image+'}', image.replace('DialogControlLastCreated()', 'gv_shop')):
    assert claim not in compile_shop(with_art(bad))[1],bad
assert claim not in compile_shop(source+'void Later(){'+image+'}')[1]
print("PASS immutable startup button art belongs to the constructor only inside its uninterrupted binding sequence")

from ums_scenario.frontend.recovery_ast import dialog_retirements
def lifetime(body):
    return dialog_retirements('int gv_panel;void Run(){'+body+'}')

for body in ['DialogDestroy((gv_panel));','DialogControlDestroy(Select(gv_panel));',
             'DialogControlDestroy(DialogControlLastCreated());']:
    assert lifetime(body)==dict(script=True,global_ui=True,all_controls=False)
assert not lifetime('DialogDestroy(uwFilmDialog);')["script"]
assert not lifetime('string message="DialogDestroyAll()"; /* DialogDestroy(gv_panel); */')["script"]
assert not dialog_retirements('native void DialogControlDestroyAll(int id);')["all_controls"]
assert not dialog_retirements('void DialogDestroy(int id){} void Run(){DialogDestroy(gv_panel);}')["script"]
assert lifetime('DialogControlDestroyAll(42);')["all_controls"]
assert lifetime('DialogDestroyAll();')["global_ui"]
assert lifetime('DialogDestroy(local);')["script"]
assert dialog_retirements('DialogDestroy(gv_panel);')["global_ui"]
print("PASS AST lifetime inventory excludes prototypes and shadowing, handles nested targets and fails closed on broken input")
