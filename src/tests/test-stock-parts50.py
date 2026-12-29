"""An anchored stock child must follow a checked XML slot at every restore."""
from check_dialog_routes import verify_stock_panels
from ums_scenario.frontend.recovery_ast import index
from ums_scenario.fields import generate
from ums_scenario.parser.lexer import tokens, pairs

source = """
int[4] gv_frames;
int gv_panel;
int gv_icon;
int gv_other;
int gv_label;
int[4] gv_art;
trigger gt_setup;
void InitGlobals() {
 int i;
 for(i=0;i<4;i+=1){gv_frames[i]=c_invalidDialogControlId;}
 for(i=0;i<4;i+=1){gv_art[i]=c_invalidDialogControlId;}
 gv_panel=c_invalidDialogControlId;
 gv_icon=c_invalidDialogControlId;
 gv_label=c_invalidDialogControlId;
}
bool Setup(bool test,bool run){
 if(!run){return true;}
 DialogControlHookupStandard(c_triggerControlTypeButton,"UI/Cell2");
 gv_frames[1]=DialogControlLastCreated();
 DialogControlHookupStandard(c_triggerControlTypeButton,"UI/Cell1");
 gv_frames[2]=DialogControlLastCreated();
 DialogControlHookupStandard(c_triggerControlTypePanel,"UI/Base");
 gv_panel=DialogControlLastCreated();
 DialogControlSetPosition(DialogControlLastCreated(),PlayerGroupAll(),c_anchorTop,0,10);
 DialogControlSetSize(DialogControlLastCreated(),PlayerGroupAll(),90,30);
 DialogControlCreateInPanel(DialogControlLastCreated(),c_triggerControlTypeImage);
 DialogControlCreateInPanel(gv_panel,c_triggerControlTypeImage);
 DialogControlSetSize(DialogControlLastCreated(),PlayerGroupAll(),85,85);
 DialogControlSetPositionRelative(DialogControlLastCreated(),PlayerGroupAll(),c_anchorCenter,gv_frames[2],c_anchorCenter,0,0);
 libNtve_gf_SetDialogItemImage(DialogControlLastCreated(),"default",PlayerGroupAll());
 gv_icon=DialogControlLastCreated();
 DialogControlCreateInPanel(gv_panel,c_triggerControlTypeLabel);
 DialogControlSetPositionRelative(DialogControlLastCreated(),PlayerGroupAll(),c_anchorCenter,gv_frames[1],c_anchorCenter,0,0);
 DialogControlSetSize(DialogControlLastCreated(),PlayerGroupAll(),32,32);
 gv_label=DialogControlLastCreated();
 DialogControlCreateInPanel(gv_panel,c_triggerControlTypeImage);
 IntLoopBegin(0,1);
 for(;!IntLoopDone();IntLoopStep()){
  DialogControlCreateInPanel(gv_panel,c_triggerControlTypeImage);
  DialogControlSetPositionRelative(DialogControlLastCreated(),PlayerGroupAll(),c_anchorCenter,gv_frames[(IntLoopCurrentDeprecated()+1)],c_anchorCenter,0,0);
  libNtve_gf_SetDialogItemImage(DialogControlLastCreated(),"ring",PlayerGroupAll());
  DialogControlSetSize(DialogControlLastCreated(),PlayerGroupAll(),55,55);
  gv_art[IntLoopCurrentDeprecated()]=DialogControlLastCreated();
  DialogControlCreate(gv_other,c_triggerControlTypeImage);
 }
 IntLoopEnd();
 return true;
}
void Register(){gt_setup=TriggerCreate("Setup");TriggerAddEventMapInit(gt_setup);}
void InitMap(){InitGlobals();Register();}
void Move(int cell){DialogControlSetPosition(gv_frames[cell],PlayerGroupAll(),c_anchorTop,0,20);}
void Change(int i){
 libNtve_gf_SetDialogItemImage(gv_art[i],"extra",PlayerGroupSingle(2));
 libNtve_gf_SetDialogItemImage(gv_icon,"icon",PlayerGroupSingle(1));
 libNtve_gf_SetDialogItemText(gv_label,StringToText("new"),PlayerGroupSingle(2));
}
"""

def verify(code, report):
    stream = list(tokens(code))
    return verify_stock_panels(stream, pairs(stream), report.splitlines())


code, report = generate(source, [], [], expanded=True)
assert "Partial\t" not in report and report.count("StockPart50\tControl") == 3, report[:900]
assert not index(code)["errors"]
verify(code, report)
for old, new in (("i0+1", "i0+2"), ("gv_frames[2],false", "gv_frames[1],false"),
                 ("UMSX_Control(k,gv_art[i0],true)", "UMSX_Control(k,gv_art[0],true)"),
                 ("gv_label,false", "gv_icon,false"), ('+"rel")!=target', '+"rel")==target')):
    assert old in code, old
    try:
        verify(code.replace(old, new), report)
    except ValueError:
        continue
    raise AssertionError(old)
for old, new, field in (
        ("IntLoopBegin(0,1)", "if (Stop()) { return true; } IntLoopBegin(0,1)", "gv_art[i0]"),
        ("IntLoopBegin(0,1)", "if (!run) { return true; } IntLoopBegin(0,1)", "gv_art[i0]"),
        ("IntLoopBegin(0,1)", "if (test) { return true; } IntLoopBegin(0,1)", "gv_art[i0]"),
        ("gv_icon=DialogControlLastCreated();", "gv_icon=DialogControlLastCreated();Use(gv_icon);", "gv_icon"),
        ("IntLoopBegin(0,1)", "IntLoopBegin(0,2)", "gv_art[i0]"),
        ("IntLoopBegin(0,1)", "IntLoopBegin(0,limit)", "gv_art[i0]"),
        ("gv_frames[2],c_anchor", "gv_frames[0],c_anchor", "gv_icon"),
        ("gv_label=DialogControlLastCreated();", "Wait(0.1,1); gv_label=DialogControlLastCreated();", "gv_label"),
        ("gv_icon=DialogControlLastCreated();", "gv_icon=DialogControlLastCreated();Copy(DialogControlLastCreated());", "gv_icon"),
        ("gv_icon=DialogControlLastCreated();", "gv_icon=DialogControlLastCreated();DialogControlDestroy(gv_icon);", "gv_icon"),
):
    unsafe = source.replace(old,new)
    assert unsafe!=source
    rows = generate(unsafe, [], [], expanded=True)[1]
    assert f"StockPart50\tControl\t{field}\t" not in rows,old

print("PASS startup attachments require a complete XML roster, immutable cursor and checked journal")

# A parent and its relative targets can have independent map-init callbacks.
# Only the earlier publication can supply the roster needed by the later one.
hooks = ' DialogControlHookupStandard(c_triggerControlTypePanel,"UI/Base");'
separate = source.replace("trigger gt_setup;", "trigger gt_setup;\ntrigger gt_attach;").replace(
    hooks, ' DialogControlHookupStandard(c_triggerControlTypePanel,"UI/Other");\n'
           " return true;\n}\nbool Attach(bool test,bool run){\n if(!run){return true;}\n" + hooks
).replace("void InitMap()", 'void Connect(){gt_attach=TriggerCreate("Attach");TriggerAddEventMapInit(gt_attach);}\nvoid InitMap()')
ordered = separate.replace("InitGlobals();Register();", "InitGlobals();Register();Connect();")
# The last hookup must relinquish the per-thread LastCreated cursor before exit.
leaking = ordered.replace(' DialogControlHookupStandard(c_triggerControlTypePanel,"UI/Other");', "")
assert "StockPart50\tControl" not in generate(leaking, [], [], expanded=True)[1]
split_code, split_report = generate(ordered, [], [], expanded=True)
assert split_report.count("StockPart50\tControl") == 3, split_report[:1200]
verify(split_code, split_report)
for calls in ("Connect();Register();", "Register();", "Register();Connect();Connect();"):
    example = ordered.replace("Register();Connect();", calls)
    assert "StockPart50\tControl" not in generate(example, [], [], expanded=True)[1], calls
print("PASS relative targets require the earlier of two distinct startup callbacks")
