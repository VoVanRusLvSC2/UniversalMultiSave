"""An overlapping array of images must keep its exact compositing order."""
from pathlib import Path
from xml.etree import ElementTree
from ums_scenario.analysis.globals import scan_scripts
from ums_scenario.fields import generate
from ums_scenario.parser.lexer import tokens, pairs
from ums_scenario.verification.registered_controls import verify
from widget_vm48 import widget_vm, install
from check_scalar_widgets import scalar_widgets, verify_widget_preflight, verify_scalar_widgets

source = """
int gv_frame;
int[5][4] gv_sprites;
int[5] gv_rings;
void Open(){
    int slot;
    int x;
    const int limit=4;
    const int step=1;
    x=20;
    DialogCreate(600,180,c_anchorBottom,0,0,true);
    gv_frame=DialogLastCreated();
    DialogSetImageVisible(DialogLastCreated(),false);
    DialogSetVisible(DialogLastCreated(),PlayerGroupAll(),true);
    slot=1;
    for(;(step>=0 && slot<=limit)||(step<0 && slot>=limit);slot+=step){
        libNtve_gf_CreateDialogItemImage(DialogLastCreated(),60,60,c_anchorLeft,x,32,StringToText(""),"first",c_triggerImageTypeNormal,true,Color(100,100,100),c_triggerBlendModeNormal);
        gv_sprites[slot][3]=DialogControlLastCreated();
        libNtve_gf_CreateDialogItemImage(DialogLastCreated(),60,60,c_anchorLeft,x,32,StringToText(""),"middle",c_triggerImageTypeNormal,true,Color(100,100,100),c_triggerBlendModeNormal);
        DialogControlFadeTransparency(DialogControlLastCreated(),PlayerGroupAll(),0.0,80.0);
        gv_rings[slot]=DialogControlLastCreated();
        libNtve_gf_CreateDialogItemImage(DialogLastCreated(),60,60,c_anchorLeft,x,32,StringToText(""),"last",c_triggerImageTypeNormal,true,Color(100,100,100),c_triggerBlendModeNormal);
        gv_sprites[slot][1]=DialogControlLastCreated();
        x+=70;
    }
    GrantReward();
}
void Close(){DialogDestroy(gv_frame);}
"""

def compile_row(src):
    files = {Path("row.galaxy"): src}
    state = scan_scripts(ElementTree.fromstring("<TriggerData><Root/></TriggerData>"), "", files)
    code, report = generate("", [], [], expanded=True, scripts=state, index_controls=True)
    return code, report, next(iter(files.values()))

code, report, hud = compile_row(source)
assert "LayerRow50\tControl\tgv_sprites[i0][i1]\tgv_frame\t1\t5\t0:3,2:1" in report, report[:1100]
assert "LayerRow50\tControl\tgv_rings[i0]\tgv_frame\t1\t5\t1:-" in report
assert "Partial\t" not in report, report[:1200]
stream = list(tokens(code))
verify(stream, pairs(stream), report.splitlines())
for name in ("UMS_AutoCheckFields", "UMSX_Prepare", "UMS_AutoSave", "UMS_AutoPrepareFields"):
    header = code.split(" "+name+"(", 1)[1].split(";", 12)
    assert all(f"int i{i}" in ";".join(header[:10]) for i in range(2)), name
rows = report.splitlines()
fields = scalar_widgets(rows)
verify_scalar_widgets(stream, pairs(stream), fields, rows)
assert verify_widget_preflight(stream, pairs(stream), rows, fields) == 3
for old, new in (("x+=70;", "x+=Next();"), ("x=20;", "x=20;Mutate(x);"),
                 ("[slot][3]", "[slot][1]"), ("int[5][4]", "int[5][3]"),
                 ("int[5]", "int[4]"), ("step=1", "step=2"),
                 ("x+=70;", "Wait(1.0,1); x+=70;"),
                 ("x+=70;", "x+=70;GrantReward();"),
                 ("limit=4", "limit=5"), ("int[5][4]", "int[4][4]"),
                 ("GrantReward();", "DialogControlDestroy(gv_rings[1]);"),
                 ("slot=1;", "slot=1;Unknown();")):
    assert "LayerRow50" not in compile_row(source.replace(old, new))[1], old

for old, new in (("UMSL48_OwnedReadback(k,gv_rings[i0]", "UMSL48_OwnedReadback(k,gv_rings[0]"),
                 ("!UMSL47_Owns(k,true,gv_rings[i0]) || !(", "!UMSL47_Owns(k,true,gv_rings[0]) || !("),
                 ("UMSL47_Owns(k,true,gv_rings[i0]) && (", "UMSL47_Owns(k,true,gv_rings[0]) && ("),
                 ("i1==3", "i1==2"), ("gv_sprites[i0][3]=UMSL47_Claim", "gv_sprites[i0][2]=UMSL47_Claim"),
                 ("!UMSF50_Layers", "UMSF50_Layers"), ("!UMSL47_ChildLive(gv_rings[i0]", "!UMSL47_ChildLive(gv_rings[0]")):
    assert old in code, old
    broken = list(tokens(code.replace(old, new, 1)))
    try:
        verify_widget_preflight(broken, pairs(broken), rows, fields)
    except ValueError:
        pass
    else:
        raise AssertionError(old)

vm = widget_vm(code)
vm.eval("""
let gv_frame=0,gv_rings=Array(5).fill(0),gv_sprites=Array.from({length:5},()=>Array(4).fill(0));
let draws=[], fades=0;
const c_anchorBottom=1,c_anchorLeft=2;
function PlayerGroupAll(){return 1}
function DialogSetVisible(){}
function DialogSetImageVisible(){}
function DialogControlFadeTransparency(){fades++}
const makeLayer=libNtve_gf_CreateDialogItemImage;
libNtve_gf_CreateDialogItemImage=function(parent,w,h,a,x,y,t,name){
    const id=makeLayer(parent);
    draws.push([x,name]);
    return id;
}
""")
install(vm,hud[:hud.index("int gv_frame;")]+hud[hud.index("void Open"):].replace("const int ","int "))
install(vm,Path("ums_scenario/galaxy/ObservedWidget.galaxy").read_text(encoding="utf-8-sig"))
install(vm,code[code.index("bool UMSF50_Layers"):code.index("void UMSL47_ForgetControl")])
install(vm,code[code.index("void UMS_AutoSave"):code.index("void UMS_AutoRestore")])
install(vm,code[code.index("void UMS_AutoPrepareFields"):code.index("void UMS_BindScenario")])
vm.eval("""
Open();
UMS_AutoSave();
let first=JSON.stringify(draws);
for(let cycle=0;cycle<100;cycle++){
    if(cycle%2===0) Close(); else UMSL47_DialogControlDestroy(gv_sprites[1+cycle%4][3]);
    draws=[];
    UMS_AutoPrepareFields();
    UMS_AutoPrepareFields();
    if(draws.length!==12 || JSON.stringify(draws)!==first || grants!==1 || fades!==4 ||
       engine.size!==1 || pictures.size!==12 || errors.length)throw Error([cycle,JSON.stringify(draws),errors]);
    for(let i=1;i<=4;i++) {
        if(!(gv_sprites[i][3]<gv_rings[i] && gv_rings[i]<gv_sprites[i][1]) ||
           gv_sprites[i][2] || gv_sprites[i][0])throw Error("wrong layer identity");
    }
}
Close();
UMS_AutoSave();
Open();
UMS_AutoPrepareFields();
if(engine.size || pictures.size || grants!==2 || errors.length) throw Error("future panel survived");
""")

# A second export pattern initializes an icon table and pairs it with buttons.
# Table values belong to the factory but subsequent table mutations do not.
toolbar = """
int gv_frame;
int[5] gv_buttons;
int[5] gv_icons;
string[5] gv_names;
const int gv_width=4;
void Show() {
    const int end=gv_width;
    int slot;
    DialogCreate(480,140,c_anchorBottom,0,0,true);
    gv_frame=DialogLastCreated();
    DialogSetImageVisible(gv_frame,false);
    DialogSetVisible(gv_frame,PlayerGroupAll(),true);
    gv_names[1]="one";
    gv_names[2]="two";
    gv_names[3]="three";
    gv_names[4]="four";
    slot=1;
    for(;slot<=end;slot+=1){
        libNtve_gf_CreateDialogItemButton(gv_frame,60,60,c_anchorLeft,slot*70,0,StringToText(""),StringToText(""),"base");
        gv_buttons[slot]=DialogControlLastCreated();
        libNtve_gf_SetDialogItemImage(gv_buttons[slot],"inactive",PlayerGroupAll());
        libNtve_gf_SetDialogItemImageType(gv_buttons[slot],c_triggerImageTypeNormal,PlayerGroupAll());
        libNtve_gf_CreateDialogItemImage(gv_frame,20,20,c_anchorLeft,20+slot*70,0,StringToText(""),gv_names[slot],c_triggerImageTypeNormal,true,Color(100,100,100),c_triggerBlendModeNormal);
        gv_icons[slot]=DialogControlLastCreated();
    }
    gv_names[2]="later";
}
void Close(){DialogDestroy(gv_frame);}
"""
generated, summary, _ = compile_row(toolbar)
assert summary.count("LayerRow50\tControl") == 2, summary[:1600]
init = generated.split("void UMSX_Scalar", 1)[1].split("void UMSL47_ForgetControl", 1)[0]
assert '"two"' in init and '"later"' not in init and 'gv_names' not in init
assert init.index("gv_buttons[i0]") < init.index("gv_icons[i0]")
stream = list(tokens(generated))
rows = summary.splitlines()
fields = scalar_widgets(rows)
verify_scalar_widgets(stream, pairs(stream), fields, rows)
assert verify_widget_preflight(stream, pairs(stream), rows, fields) == 3
for old, new in (('gv_names[2]="two";', ''), ('"two"', 'GetIcon()'), ('slot*70', 'slot*Next()'),
                 ('slot+=1', 'slot+=2'), ('gv_names[slot]', 'gv_names[slot+1]')):
    assert "LayerRow50" not in compile_row(toolbar.replace(old, new))[1], old
