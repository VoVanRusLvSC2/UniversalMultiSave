"""An XML row with a sparse column must return to inherited tooltip/visibility."""
from ums_scenario.templates import galaxy
from widget_vm48 import widget_vm, install
from check_compiled import verify

from xml.etree import ElementTree
from ums_scenario.frontend.recovery_ast import index
from ums_scenario.analysis.globals import scan_scripts
from ums_scenario.fields import generate
from ums_scenario.presentation import binding_key,index_table_names
from ums_scenario.parser.lexer import tokens,pairs
from ums_scenario.verification.panel_repair import verify_panel_repairs

SOURCE = """
int gv_frame;
int[6] gv_stack;
int[9] gv_rows;
int[9] gv_names;
int[9][4] gv_items;
int gv_aux;
void Retire(){DialogDestroy(gv_aux);}
void Other(){
    DialogCreate(100,50,c_anchorTop,0,50,false);
    gv_stack[1]=DialogLastCreated();
}
void Build(){
    int seat;
    playergroup people;
    DialogCreate(500,500,c_anchorCenter,0,0,false);
    gv_frame=DialogLastCreated();
    gv_stack[2]=DialogLastCreated();
    DialogSetImageVisible(gv_frame,false);
    people=PlayerGroupActive();
    seat=-1;
    while(true){
        seat=PlayerGroupNextPlayer(people,seat);
        if(seat<0){break;}
        DialogControlCreate(gv_frame,c_triggerControlTypePanel);
        DialogControlSetPosition(DialogControlLastCreated(),PlayerGroupAll(),c_anchorTop,0,0);
        DialogControlSetSize(DialogControlLastCreated(),PlayerGroupAll(),150,80);
        gv_rows[seat]=DialogControlLastCreated();
        DialogControlCreateInPanelFromTemplate(gv_rows[seat],c_triggerControlTypeLabel,"TriggerDialogFrame/TriggerControlLabelTemplate");
        DialogControlSetSize(DialogControlLastCreated(),PlayerGroupAll(),50,50);
        DialogControlSetPosition(DialogControlLastCreated(),PlayerGroupAll(),c_anchorTop,1,1);
        libNtve_gf_SetDialogItemText(DialogControlLastCreated(),PlayerName(seat),PlayerGroupAll());
        libNtve_gf_SetDialogItemStyle(DialogControlLastCreated(),"Title",PlayerGroupAll());
        gv_names[seat]=DialogControlLastCreated();
        DialogControlCreateInPanelFromTemplate(gv_rows[seat],c_triggerControlTypeImage,"TriggerDialogFrame/TriggerControlImageTemplate");
        DialogControlSetSize(DialogControlLastCreated(),PlayerGroupAll(),24,24);
        DialogControlSetPositionRelative(DialogControlLastCreated(),PlayerGroupAll(),c_anchorTop,gv_names[seat],c_anchorBottom,0,0);
        libNtve_gf_SetDialogItemImage(DialogControlLastCreated(),"",PlayerGroupAll());
        libNtve_gf_SetDialogItemImageType(DialogControlLastCreated(),c_triggerImageTypeNormal,PlayerGroupAll());
        gv_items[seat][1]=DialogControlLastCreated();
    }
}
void Update(int p) {
    libNtve_gf_SetDialogItemTooltip(gv_items[p][1],StringToText("New"),PlayerGroupSingle(p));
}
"""


def compile_grid(src):
    state = scan_scripts(ElementTree.Element("TriggerData"), "", {"ui":src})
    code, report = generate("", [], [], expanded=True, scripts=state)
    return state,code,report


state,code,report = compile_grid(SOURCE)
key = binding_key("gv_frame","Dialog")
peer = binding_key("gv_stack[i0]","Dialog")+"_2"
row = binding_key("gv_rows[i0]","Control")+"_1"
name = binding_key("gv_names[i0]","Control")+"_1"
item = binding_key("gv_items[i0][i1]","Control")+"_1_1"


def check(script, evidence):
    stream = list(tokens(script))
    assert verify_panel_repairs(stream,pairs(stream),evidence.splitlines())==2


assert "PanelRows50\tControl\tgv_rows[i0]" in report
assert report.count("Closed template row.")==3
assert "Supported\tDialog\tgv_frame\tClosed panel host." in report
assert "Partial\tDialog\tgv_stack[i0]" in report
assert not index(code)["errors"]
check(code,report)
for slot in ("gv_frame","gv_stack[i0]"):
    altered = code.replace("UMSL47_Widget(k,"+slot+",false,false)", "UMSL47_Widget(k,0,false,false)")
    assert altered != code
    try:
        check(altered,report)
    except ValueError:
        pass
    else:
        raise AssertionError("Missing dialog projection accepted")
raw = SOURCE.replace("DialogControlCreateInPanelFromTemplate(", "DialogControlCreateInPanel(")
for kind in ("Label","Image"):
    raw = raw.replace(',"TriggerDialogFrame/TriggerControl'+kind+'Template"', '')
_,raw_code,raw_report = compile_grid(raw)
assert raw_report.count("Closed template row.") == 3, raw_report
assert 'c_triggerControlTypeImage,"",false);' in raw_code
check(raw_code,raw_report)
# Keep save and validation intact while truncating only the restore loop.
pos = code.index("gv_items[i0][i1]=UMSP49_Transfer")
at = code.rindex("i1<4",0,pos)
try:
    check(code[:at]+"i1<3"+code[at+4:],report)
except ValueError:
    pass
else:
    raise AssertionError("Truncated panel restore accepted")
check(index_table_names(code),report)
verify(code,startup=report.splitlines())
for old,new in (("UMSP50_Rows"+key+"(phase)","true"),("gv_items[row50][1]","gv_items[row50][0]"),
                ("UMSL47_DialogDestroy(windowId);",""),("m+\"Prop256\"","m+\"Prop512\""),
                ("row50<9","row50<8")):
    assert old in code
    try:
        check(code.replace(old,new),report)
    except ValueError:
        continue
    raise AssertionError(old)
for src in (SOURCE+'void Read(){Unknown(gv_items[1][1]);}',
            SOURCE.replace("gv_names[seat],c_anchorBottom","gv_names[2],c_anchorBottom"),
            SOURCE.replace("gv_items[seat][1]=", "DialogControlSetPosition(DialogControlLastCreated(),PlayerGroupAll(),c_anchorTop,0,0);gv_items[seat][1]="),
            SOURCE.replace("seat=-1;", "seat=1;"),
            SOURCE.replace("gv_names[seat]=", "Wait(1,c_timeGame);gv_names[seat]="),
            SOURCE.replace("PlayerName(seat)", "MakeAndReturn(seat)"),
            SOURCE.replace('gv_rows[seat]=', 'if(seat==3){break;}gv_rows[seat]='),
            SOURCE.replace('Title",PlayerGroupAll()', 'Title",PlayerGroupSingle(seat)'),
            SOURCE.replace("gv_items[seat][1]=", "gv_items[seat][4]=")):
    state, _, partial=compile_grid(src)
    assert "PanelRows50\t" not in partial and "Closed template row." not in partial,src
print("PASS row graph, anchor order, packed checks and incomplete family rejection")

vm=widget_vm(code)
for template in ("WidgetIdentity","WidgetSlot","PanelAudit50","PanelRepair49","PanelCells50"):
    install(vm,galaxy(template))
install(vm,galaxy("ObservedWidget").split("void UMSL47_Widget")[0])
for prefix in ("Rows","Shell"):
    start=code.index("bool UMSP50_"+prefix+key)
    install(vm,code[start:code.index("\n}",start)+2])
vm.eval(f"""let UMSP50_New{key}=false;
const shell=UMSP50_Shell{key}, k="{key}", other="{peer}", r="{row}", label="{name}", icon="{item}";""")
vm.eval("""
let gv_frame=0,gv_stack=Array(6).fill(0),gv_rows=Array(9).fill(0);
let gv_names=Array(9).fill(0),gv_items=Array.from({length:9},()=>Array(4).fill(0));
const c_maxPlayers=5,c_playerTypeUser=1,c_playerStatusActive=1;
const c_triggerControlTypePanel=6,c_triggerControlTypeLabel=3,c_triggerControlTypeImage=2,c_invalidDialogControlId=-1;
const types=new Map(), DataTableGetString=(_,k)=>table.get(k)??'';
const DialogControlGetType=n=>types.get(n);
function DialogControlCreate(parent,kind){
    if(!engine.has(parent))throw Error("missing window");
    pictures.set(++seq,parent);types.set(seq,kind);return seq;
}
function DialogControlCreateInPanelFromTemplate(panel,kind,layout){
    return DialogControlCreate(DialogControlGetDialog(panel),kind);
}
const UMS_LoadString=x=>bank.get(x)??"",UMS_LoadReal=x=>bank.get(x)??0;
const libA55E0401_gv_ums_src=0,libA55E0401_gv_ums_sec=0;
function UMSX_BankKeyExists(_,__,x){return bank.has(x.slice(x.startsWith("NameT")?5:1))}
const UMS_GetMappedPlayer=p=>p===1?3:0, PlayerType=()=>1,PlayerStatus=()=>1;
const UMSX_UIFlags=()=>15,UMSX_WindowVisibility=()=>false,UMSX_OverlayIndex=()=>0;
const DialogGetWidth=()=>500,DialogGetHeight=()=>500,DialogGetAnchor=()=>4;
const DialogGetOffsetX=()=>0,DialogGetOffsetY=()=>0,DialogIsModal=()=>false;
const DialogIsFullscreen=()=>false,DialogIsOffscreen=()=>false,DialogGetRelativeDialog=()=>0;
const DialogGetChannel=()=>0,DialogGetRenderPriority=()=>2,DialogGetImage=()=>"",DialogGetTransparency=()=>0;
const DialogIsEnabled=()=>true, DialogIsImageVisible=()=>false;
function UMSL47_Widget(key,id,control,save){
    if(save) {bank.set(key+"UILive",id>0);return}
    if(id===0)return;
    const m="UMS.ui."+id+".3";
    if(key===label)table.set(m+"Prop256","Title");
    if(key===icon){
        table.set(m+"Image","");
        table.set(m+"Prop1024",3);
    }
}
function assert(ok){if(!ok)throw Error("broken row: "+JSON.stringify(errors))}
function rows(save){
    gv_rows[1]=UMSP49_Root(r,gv_rows[1],k,gv_frame,save);
    gv_names[1]=UMSP49_Transfer(label,gv_names[1],r,gv_rows[1],3,"Label",save);
    gv_items[1][1]=UMSP49_Transfer(icon,gv_items[1][1],r,gv_rows[1],2,"Image",save);
}
gv_frame=UMSL47_Claim(k,false,UMSL47_DialogCreate(500,500,4,0,0,false));
gv_stack[2]=UMSL47_Claim(other,false,gv_frame);
gv_rows[1]=UMSL47_Claim(r,true,UMSL47_DialogControlCreate(gv_frame,6));
gv_names[1]=UMSL47_Claim(label,true,UMSL47_DialogControlCreateInPanelFromTemplate(gv_rows[1],3,"Label"));
gv_items[1][1]=UMSL47_Claim(icon,true,UMSL47_DialogControlCreateInPanelFromTemplate(gv_rows[1],2,"Image"));
assert(shell(0));rows(true);
for(const key of [k,other]){
    for(const [suffix,x] of Object.entries({UILive:true,Seats47:3,UID47:3,show1:false,
        surfmode:1,surfw:500,surfh:500,surfa:4,surfx:0,surfy:0,surftitle:"",
        surfChannel:"0 0",surfOrder:"2",surfalpha:0,surfimg:""}))bank.set(key+suffix,x)
}
for(const key of [r,label,icon]){
    bank.set(key+"Seats48",3);
    bank.set(key+"u1HasW",true);
    bank.set(key+"u1pos","0 0 0 0");
    bank.set(key+"u1Flags",key===r?15:0);
}
bank.set(label+"u1Prop",272);
bank.set(label+"u1Prop256","Title");
bank.set(icon+"u1Prop",1024);
bank.set(icon+"u1Prop1024",3);
bank.set(icon+"u1HasImage",true);
bank.set(icon+"u1rel",label);
for(let i=0;i<9;i++){
    if(i!==1){
        bank.set(r.slice(0,-1)+i+"RootEmpty50",1);
        bank.set(label.slice(0,-1)+i+"PanelEmpty49",1);
    }
    for(let j=0;j<4;j++) if(i!==1||j!==1)
        bank.set(icon.slice(0,-3)+i+"_"+j+"PanelEmpty49",1);
}
assert(shell(1));
for(const [field,bad] of [[icon+"u1rel",r],[label+"u1Prop",16],[r+"Root49",false],
                           [icon+"u1HasImage",false],[r+"Seats48",7],[label+"u1pos",""]]){
    const old=bank.get(field);
    bank.set(field,bad);assert(!shell(1));bank.set(field,old);
}
for(let n=0;n<100;n++){
    const old=gv_items[1][1], m="UMS.ui."+old+".3";
    table.set(m+"T","Future");table.set(m+"V",false);
    assert(!shell(4));
    assert(shell(1)&&shell(2));rows(false);
    assert(shell(3)&&shell(4));
    for(const [field,bad] of [[label+"u1Prop256","Wrong"],[icon+"u1Prop1024",1]]){
        const original=bank.get(field);
        bank.set(field,bad);assert(!shell(4));bank.set(field,original);
    }
    assert(!pictures.has(old)&&gv_stack[2]===gv_frame&&engine.size===1&&pictures.size===3);
    assert(!table.has("UMS.ui."+gv_items[1][1]+".3T"));
    assert(!errors.length);
}
""")
vm.eval("""
let rawRebuilds=0;
function DialogControlCreateInPanel(panel,kind){
    rawRebuilds++;
    return DialogControlCreate(DialogControlGetDialog(panel),kind);
}
for (let n=0;n<100;n++){
    const old=gv_items[1][1];
    assert(shell(1)&&shell(2));
    gv_rows[1]=UMSP49_Root(r,gv_rows[1],k,gv_frame,false);
    gv_names[1]=UMSP49_Transfer(label,gv_names[1],r,gv_rows[1],3,"",false);
    gv_items[1][1]=UMSP49_Transfer(icon,gv_items[1][1],r,gv_rows[1],2,"",false);
    assert(!pictures.has(old)&&pictures.size===3&&!errors.length);
    assert(shell(3)&&shell(4));
}
assert(rawRebuilds===200);
""")
print("PASS 100 template resets, mapped seat, sparse layout, stale overrides and corrupted anchor")

# A script-only installation renames its entry point. The proof must see
# the *actual* init call, and reject a reset that merely has a similar name.
from pathlib import Path
from tempfile import TemporaryDirectory
from ums_scenario.installation import expose_script

with TemporaryDirectory() as folder:
    root = Path(folder)
    (root/"ComponentList.SC2Components").write_text("<Components/>", "utf-8")
    main = SOURCE + """
void InitGlobals(){
    gv_items[0][0]=c_invalidDialogControlId;
    gv_names[1]=c_invalidDialogControlId;
}
void InitMap(){InitGlobals();}
"""
    (root/"MapScript.galaxy").write_text(main,"utf-8")
    expose_script(root)
    installed=(root/"Base.SC2Data/UMSMapSource.galaxy").read_text("utf-8")
    assert "umsSourceInitGlobals();" in installed and "void umsSourceInit()" in installed
    assert index(main)["widgets"]["panelRows"] == index(installed)["widgets"]["panelRows"]
    assert compile_grid(installed)[2].count("Closed template row.") == 3
    for extra in ("", "if(true){umsSourceInitGlobals();}",
                  "umsSourceInitGlobals();umsSourceInitGlobals();"):
        invalid=installed.replace("umsSourceInitGlobals();",extra)
        assert not index(invalid)["widgets"]["panelRows"]
    for duplicate in ("void InitGlobals(){}", "void InitMap(){}",
                      "void Reset(){umsSourceInitGlobals();}",
                      "void Caller(){umsSourceInit();}",
                      'void Publish(){TriggerCreate("umsSourceInitGlobals");}'):
        assert not index(installed+duplicate)["widgets"]["panelRows"]
print("PASS editor installation keeps the row proof and rejects ambiguous startup routes")
