"""A native panel may reuse geometry only while its cursor and owner remain known."""
from types import SimpleNamespace
from ums_scenario.native import core
from ums_scenario.compiler.ui_candidates import Candidate, Origin
from ums_scenario.compiler.native_panels import bind

source = """
int gv_win;
int gv_panel;
trigger gt_Start;
void Make(int owner,int w){
    DialogControlCreate(owner,c_triggerControlTypePanel);
    DialogControlSetPosition(DialogControlLastCreated(),PlayerGroupAll(),c_anchorTop,0,0);
    DialogControlSetSize(DialogControlLastCreated(),PlayerGroupAll(),w,100);
}
void Decorate(int id,int slot){
    DialogControlCreate(id,c_triggerControlTypeImage);
    if(slot>0){}
}
void InitGlobals(){gv_panel=c_invalidDialogControlId;}
bool Build(bool testConds,bool runActions){
    int local;
    int proxy;
    if(!runActions){return true;}
    local=gv_win;
    proxy=c_invalidDialogControlId;
    Make(local,100);
    gv_panel=DialogControlLastCreated();
    proxy=DialogControlLastCreated();
    Decorate(local,proxy);
    return true;
}
void Setup(){gt_Start=TriggerCreate("Build");TriggerAddEventMapInit(gt_Start);}
void Move(){DialogControlSetPosition(gv_panel,PlayerGroupSingle(2),c_anchorCenter,0,5000);}
"""

def eligible(script, includes=(), owner="gv_win", preset=""):
    rows = [Candidate(Origin.LIVE_CHILD, "gv_panel", "Surviving child"),
            "Supported\ttrigger\tgt_Start\tSingle startup binding Build, TriggerAddEventMapInit."]
    panels = {}
    certificate = (["Build", "gt_Start"], preset)
    schema = core.FieldSchema(False, {}, {}, set())
    before = core.field_signature(schema, [])
    bind(script, SimpleNamespace(fixed_windows={"gv_win": certificate}), {"gv_panel":owner},
         {"gt_Start":"Build"}, includes, rows, [], panels, set(), schema)
    assert (core.field_signature(schema, []) != before) == bool(panels)
    assert bool(panels) == rows[0].startswith("Supported")
    return bool(panels)

assert eligible(source)

loop = source.replace("int proxy;", "int proxy; int row; int last; int step;")
loop = loop.replace("local=gv_win;", """
    Preset();
    DialogSetVisible(DialogLastCreated(),PlayerGroupAll(),false);
    gv_win=DialogLastCreated();
    local=DialogLastCreated();
""").replace("    proxy=c_invalidDialogControlId;", "")
loop = loop.replace("Make(local,100);", "Make(gv_win,100);")
loop = loop.replace("Decorate(local,proxy);", """
    last=3;
    step=1;
    row=1;
    for (; ((step>=0 && row<=last) || (step<=0 && row>=last)); row+=step) {
        local=((row*90)+240);
        Decorate(gv_win,proxy);
    }
""")
loop += "void Preset(){DialogCreate(500,400,c_anchorCenter,0,0,true);}"
assert eligible(loop, preset="Preset")
assert not eligible(loop)
assert not eligible(loop, {"Preset"}, preset="Preset")

# A panel may be compared directly by the helper. Even a zero-trip
# consumer loop must leave the cursor safe until the next allocation.
direct = source.replace("local=gv_win;", """
    Preset();
    DialogSetSize(DialogLastCreated(),200,300);
    gv_win=DialogLastCreated();
    Decorate(DialogLastCreated(),0);
    Dispatch(DialogControlLastCreated());
""").replace("Make(local,100);", "Make(DialogLastCreated(),100);")
direct = direct.replace("proxy=DialogControlLastCreated();", """
    local=1;
    for(;local<=count;local+=1){
        Decorate(DialogLastCreated(),gv_panel);
    }
""").replace("Decorate(local,proxy);","Decorate(DialogLastCreated(),0);")
direct += """
int count;
int image;
trigger task=null;
void Preset(){DialogCreate(500,400,c_anchorCenter,0,0,true);}
void Dispatch(int id){
    image=id;
    if(task==null){task=TriggerCreate("OnModel");}
    TriggerExecute(task,false,false);
}
bool OnModel(bool testConds,bool runActions){
    DialogControlSetVisible(image,PlayerGroupAll(),false);
    return true;
}
"""
assert eligible(direct,preset="Preset")
assert not eligible(direct,{"OnModel"},preset="Preset")
for old,new in (
    ("image=id;", "image=id;Wait(0,c_timeGame);"),
    ("image=id;", "image=id;Preset();"),
    ("if(slot>0)", "if(slot>3)"),
    ("if(slot>0)", "Other(slot);if(slot>0)"),
    ("DialogControlSetVisible(image", "DialogCreate(1,1,c_anchorTop,0,0,true);DialogControlSetVisible(image"),
    ("if(task==null)", "task=another;if(task==null)"),
    ("for(;local", "Other(DialogControlLastCreated());for(;local"),
    ("Decorate(DialogLastCreated(),gv_panel)", "Decorate(Other().id,gv_panel)"),
    ("DialogControlCreate(id,", "DialogControlCreate(DialogControlLastCreated(),"),
):
    assert old in direct and not eligible(direct.replace(old,new),preset="Preset"),old
# A loop is not a guaranteed last-control replacement.
bad=direct.rsplit("Decorate(DialogLastCreated(),0);",1)
assert not eligible("Other(DialogControlLastCreated());".join(bad),preset="Preset")
print("PASS a fixed panel can be borrowed across nested loops and closed UI dispatch")
for old, new in (
    ("last=3;", "last=0;"),
    ("row=1;", "row=Other();"),
    ("row=1;", "row=1; Wait(1,1);"),
    ("step=1;", "step=1; DialogControlDestroy(proxy);"),
    ("row*90", "Other()*90"),
    ("local=((row", "if(true){break;} local=((row"),
    ("gv_win=DialogLastCreated();", "local=DialogLastCreated();"),
    ("Preset();", "Preset(); Other();"),
    ("Make(gv_win,100);", "Make(local,100);"),
    ("Decorate(gv_win,proxy);", "Other(proxy);"),
):
    assert old in loop and not eligible(loop.replace(old,new), preset="Preset"), new
print("PASS certified parent, nonempty loop takeover and unsafe prefix rejection")
assert not eligible(source, {"Make"})
assert not eligible(source, owner="other")
for old,new in (
    ("local=gv_win;", "local=gv_win;Wait(1,1);"),
    ("Make(local,100);", "if(true){Make(local,100);}"),
    ("Make(local,100);", "Make(local,100);Other();"),
    ("Make(local,100);", "Make(local,Compute());"),
    ("slot>0", "Unknown(slot)>0"),
    ("Decorate(local,proxy);", "DialogControlDestroy(proxy);"),
    ("return true;\n}", "Other(gv_panel);return true;\n}"),
    ("void Move(){", "void Move(){TriggerExecute(gt_Start,true,true);"),
    ("void Move(){", "void Move(){DialogControlDestroyAll();"),
    ("void Move(){", "void Move(){DialogControlDestroy(gv_panel);"),
    ("void Move(){", "void Move(){DialogControlSetEnabled(gv_panel,PlayerGroupAll(),false);"),
    ("c_triggerControlTypePanel", "c_triggerControlTypeButton"),
):
    assert old in source and not eligible(source.replace(old,new)), new
print("PASS native panel factory, cursor takeover, escape and lifetime guards")

from ums_scenario.verification.stock_slots import verify_stock_slots
from ums_scenario.templates import galaxy
from ums_scenario.parser.lexer import tokens, pairs
from ums_scenario.presentation import binding_key

rows = [
    "Supported\ttrigger\tgt_Start\tSingle startup binding Build, TriggerAddEventMapInit.",
    "Supported\tControl\tgv_panel\tFixed native panel under gv_win. Checked.",
    "FixedWindow49\tDialog\tgv_win\tCreate",
    "LiveOwnerCheck\tControl\tgv_panel\tgv_win",
    "StockPosition\tControl\tgv_panel",
    "NativePanel50\tgv_panel\tgv_win\tMake\tBuild\tgt_Start\t1",
]
key = binding_key("gv_panel", "Control")
script = galaxy("StartupPosition48") + galaxy("NativePanel50") + f"""
void UMS_AutoSave(){{
    if (!UMSF50_NativePanel("{key}",gv_panel,"",0)) {{ return; }}
    if (gv_panel>0) {{ UMSX_StockPosition47(gv_panel); }}
    if (gv_panel>0) {{ UMSX_Control(k,gv_panel,true); }}
}}
bool UMS_AutoCheckFields(){{
    if (!UMSF50_NativePanel("{key}",gv_panel,"",1)) {{ return false; }}
    return true;
}}
bool UMSX_Prepare(){{
    UMSX_EndLayout();
    if (!UMSF50_NativePanel("{key}",gv_panel,"",2)) {{ return false; }}
    return true;
}}
void UMS_AutoPrepareFields(){{}}
"""

def verify(code, report):
    stream = list(tokens(code))
    verify_stock_slots(stream, pairs(stream), report)

verify(script, rows)
for bad, report in (
    (script, rows[:-1]),
    (script, rows[1:]),
    (script.replace('gv_panel,"",1', 'other,"",1'), rows),
    (script.replace("id<=0", "id<0"), rows),
    (script.replace("UMSX_EndLayout();",""), rows),
    (script.replace("UMSX_Control(k,gv_panel,true)", "UMSX_Control(k,other,true)"), rows),
):
    try:
        verify(bad, report)
    except ValueError:
        continue
    raise AssertionError("Invalid native panel certificate accepted")
print("PASS native panel packed phase and dependency checks")

startup = [
    "Supported\tControl\tgv_panel\tStartup panel under gv_menu[6]. Checked.",
    "Supported\tDialog\tgv_menu[i0]\tPersistent startup dialog, checked occupancy and surface",
    "StartupRoot50\tDialog\tgv_menu[i0]",
    "StartupPresence50\tDialog\tgv_menu[i0]\t((i0==1) || (i0==6))",
    "LiveOwnerCheck\tControl\tgv_panel\tgv_menu[6]",
    "StockPosition\tControl\tgv_panel",
    "StartupPanel51\tControl\tgv_panel\tgv_menu[6]\tgv_menu[i0]",
]
verify(script, startup)
for bad in ([row for i,row in enumerate(startup) if i!=j] for j in range(len(startup))):
    try:
        verify(script, bad)
    except ValueError:
        continue
    raise AssertionError("Missing startup panel proof accepted")
for old, new in (("i0==6", "i0==16"), ("gv_menu[i0]", "gv_other[i0]"),
                 (" || ", " && "), ("gv_menu[6]", "gv_menu[2]")):
    try:
        verify(script, [row.replace(old,new) for row in startup])
    except ValueError:
        continue
    raise AssertionError("Wrong startup panel slot accepted")
print("PASS startup panel owner, array slot and presence dependencies")
