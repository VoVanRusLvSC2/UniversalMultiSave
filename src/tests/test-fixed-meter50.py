"""An indexed progress widget can share a window with scalar stock anchors."""
import quickjs

from ums_scenario.frontend.recovery_ast import index
from ums_scenario.templates import galaxy
from widget_vm48 import install

source = """
struct Row { int lv_gauge; };
Row[4] gv_rows;
int gv_panel; int gv_frame;
int gv_icon;
int gv_label;
void Build() {
    Wait(0.1,c_timeGame);
    DialogCreate(480,240,c_anchorCenter,0,0,true);
    gv_panel=DialogLastCreated();
}
void Fill(){
    DialogControlCreate(gv_panel,c_triggerControlTypeImage);
    gv_icon=DialogControlLastCreated();
    libNtve_gf_CreateDialogItemImage(gv_panel,50,50,c_anchorCenter,0,0,StringToText(""),"frame.dds",c_triggerImageTypeNormal,false,Color(100,100,100),c_triggerBlendModeNormal);
    gv_frame=DialogControlLastCreated();
    DialogControlCreate(gv_panel,c_triggerControlTypeProgressBar);
    gv_rows[2].lv_gauge=DialogControlLastCreated();
    DialogControlSetSize(gv_rows[2].lv_gauge,PlayerGroupAll(),100,10);
    DialogControlSetPositionRelative(gv_rows[2].lv_gauge,PlayerGroupAll(),c_anchorTop,gv_icon,c_anchorBottom,0,5);
    libNtve_gf_SetDialogItemMinimumValue(gv_rows[2].lv_gauge,0.0,PlayerGroupAll());
    libNtve_gf_SetDialogItemMaximumValue(gv_rows[2].lv_gauge,100.0,PlayerGroupAll());
    libNtve_gf_SetDialogItemImage(gv_rows[2].lv_gauge,"meter.dds",PlayerGroupAll());
    libNtve_gf_SetDialogItemColor(gv_rows[2].lv_gauge,Color(100,100,100),PlayerGroupAll());
    libNtve_gf_SetDialogItemFillColor(gv_rows[2].lv_gauge,Color(20,30,40),PlayerGroupAll());
    libNtve_gf_CreateDialogItemLabel(gv_panel,50,50,c_anchorCenter,0,0,StringExternal("T"),Color(100,100,100),false,2.0);
    gv_label=DialogControlLastCreated();
    DialogControlSetPositionRelative(gv_label,PlayerGroupAll(),c_anchorTop,gv_rows[2].lv_gauge,c_anchorTop,0,0);
}
void Update() {
    libNtve_gf_SetDialogItemCurrentValue(gv_rows[2].lv_gauge,45.0,PlayerGroupAll());
}
"""

# Tests
from ums_scenario.compiler.live_owners import raw_kinds
from ums_scenario.compiler.selections import linked_constructors
from ums_scenario.analysis.fixed_meters import fixed_links
from ums_scenario.analysis.ui_graph import build
from ums_scenario.verification.graph_controls import describe

q='gv_rows[i0].lv_gauge'
owners={p:'gv_panel' for p in (q,'gv_label','gv_icon')}
dims={p:([('i0',4)] if p==q else []) for p in owners}
rows=[('gv_panel','Dialog',[]),*((p,'Control',dims[p]) for p in owners)]
def check(text):
    tree=index(text)
    raw=dict(raw_kinds(tree,owners,dims))
    linked_constructors(tree,owners,dims,raw,{},set())
    report=[f'Partial\tControl\t{p}\ttest' for p in owners]
    graph=build(rows,owners,raw,set(),report)
    for path,literal in fixed_links(tree['widgets'],owners,dims).values():
        graph.fixed_meters[path]=literal
    describe(text,report,graph,raw,set(),set())
    return raw,graph.profiles,report
variants = [
    source.replace("gv_rows[2]", "gv_rows[4]"),
    source.replace("c_anchorTop,gv_rows[2]", "c_anchorTop,gv_rows[1]"),
    source.replace("SetDialogItemFillColor", "Missing"),
    source.replace('"meter.dds",PlayerGroupAll()', '"meter.dds",PlayerGroupSingle(2)'),
    source+'void Escape(){Unknown(gv_rows[2].lv_gauge);}',
    source+'void Replace(){gv_rows[1].lv_gauge=DialogControlLastCreated();}',
    source.replace("gv_rows[2].lv_gauge,45", "gv_rows[1].lv_gauge,45"),
]

assert check(source)[1] == set(owners)
assert check(source+'void Init(int i){gv_rows[i].lv_gauge=c_invalidDialogControlId;}')[1] == set(owners)
for altered in variants:
    assert not check(altered)[1], altered
tree=index(source)
assert not fixed_links(tree['widgets'],dict(owners,gv_label="other",gv_icon="other"),dims)

vm=quickjs.Context()
# Galaxy initializes local strings to empty, JavaScript leaves them undefined.
install(vm,galaxy("GraphControl49").replace("string issue;", 'string issue="";'))
vm.eval("""
const c_maxPlayers=4,IntToString=String;
let bank={},errors={};
function UMS_LoadInt(key){return bank[key]||0;}
function UMS_LoadBool(key){return !!bank[key];}
function DataTableSetString(_,key,msg){errors[key]=msg;}
function valid(){return UMSF50_FixedMeter("m",127,2,2,false);}
bank.mRaw48=10;
bank.mSeats48=15;
for(let p=1;p<=3;p++){
    bank["mu"+p+"HasC"]=true;
    bank["mu"+p+"HasImage"]=true;
    bank["mu"+p+"Prop"]=16777216;
}
""")
assert vm.eval("valid()")
assert not vm.eval('UMSF50_FixedMeter("m",0,1,2,true)')
assert vm.eval('errors["UMS.Block"]')
for seat in range(1,4):
    for prop in ("HasC","HasImage","Prop"):
        key=f"mu{seat}{prop}"
        assert not vm.eval(f'bank.{key}=0;valid()')
        assert vm.eval('errors["UMS.VerifyError"]')
        assert vm.eval(f'bank.{key}=16777216;valid()')
assert vm.eval('bank.mRaw48=1;UMSF50_FixedMeter("m",0,1,2,true)')
assert not vm.eval('UMSF50_FixedMeter("m",127,1,2,false)')
# Run both production guards against a remapped, three-seat journal.
vm.eval("""
const c_triggerControlTypeButton=7,c_triggerControlTypeCheckBox=9,c_triggerControlTypeLabel=10,c_triggerControlTypeProgressBar=8, c_playerTypeUser=1,c_playerStatusActive=1;
const UMS_LoadColor=UMS_LoadInt,UMS_LoadReal=UMS_LoadInt,UMS_LoadString=k=>bank[k]||"";
let journal={};
const DataTableValueExists=(_,k)=>k in journal, DataTableGetInt=(_,k)=>journal[k];
const DataTableGetColor=DataTableGetInt,DataTableGetString=DataTableGetInt;
const UMS_GetMappedPlayer=p=>4-p, PlayerType=()=>1,PlayerStatus=()=>1;
const DialogControlGetDialog=()=>5,DialogControlGetType=()=>8;
const UMSX_ControlPayload=()=>true,UMSX_FadeMatches=()=>true,UMSX_FadePayload=()=>true;
function verify(before){
    return UMSF50_Meter("m",127,5,8,before) && UMSF50_FixedMeter("m",127,2,2,before);
}
bank.mRaw48=10;
for(let p=1;p<=3;p++){
    let k="mu"+p, m="UMS.ui.127."+(4-p);
    bank[k+"Type"]=9;
    bank[k+"Flags"]=10;
    bank[k+"full"]=2;
    bank[k+"Prop4"]=100;
    bank[k+"Prop8"]=p*10;
    bank[k+"Prop"]=16777216|14;
    bank[k+"Prop16777216"]=p+10;
    bank[k+"C"]=p;
    bank[k+"Image"]="fill"+p;
    for(let prop of ["Prop","C","Image","Prop16777216"]) journal[m+prop]=bank[k+prop];
}
""")
assert vm.eval("verify(true) && verify(false)")
assert not vm.eval('bank.mu2Prop8=101;verify(true)')
assert vm.eval('bank.mu2Prop8=0;verify(true)')
for prop in ("C","Image","Prop16777216"):
    assert not vm.eval(f'journal["UMS.ui.127.3{prop}"]=0;verify(false)')
    assert vm.eval(f'journal["UMS.ui.127.3{prop}"]=bank["mu1{prop}"];verify(false)')
print("PASS fixed progress layout, selector isolation and per-seat record guards")
