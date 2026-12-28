from ums_scenario.fields import generate
source="""int gv_Menu;
int gv_Help;
void InitGlobals(){gv_Menu=c_invalidDialogId;gv_Help=c_invalidDialogControlId;}
void InitMap(){InitGlobals();}
void Show(){
DialogCreate(350,120,c_anchorTop,0,10,true);
gv_Menu=DialogLastCreated();
DialogSetTitle(DialogLastCreated(),StringExternal("Title"));
libNtve_gf_CreateDialogItemButton(DialogLastCreated(),100,50,c_anchorBottom,0,25,StringExternal("a"),StringExternal("b"),"");
gv_Help=DialogControlLastCreated();
}
void Close(){DialogSetVisible(gv_Menu,PlayerGroupAll(),false);}
"""
adapter,report=generate(source,("gv_Menu",),("gv_Help",),expanded=True)

from pathlib import Path
import quickjs
from widget_vm48 import install
from ums_scenario.templates import galaxy
from ums_scenario.verification.builder_surfaces import verify
from ums_scenario.parser.lexer import tokens,pairs

def check(code):
    stream=list(tokens(code))
    verify(stream,pairs(stream),report.splitlines())

check(adapter)
assert "BuilderSurface50\tDialog\tgv_Menu" in report
for old,new in (("UMSF50_BuilderSurface(k,gv_Menu,false)","UMSF50_BuilderSurface(k,gv_Help,false)"),
                ("slot,p,false,false","slot,p,true,false"),
                ('k+"Live",gv_Menu>0','k+"Live",gv_Menu>=0'),
                ('DialogGetAnchor(id)!=','DialogGetAnchor(id)==')):
    assert old in adapter
    try:
        check(adapter.replace(old,new))
    except ValueError:
        continue
    raise AssertionError("altered builder accepted "+old)

vm=quickjs.Context()
mod=Path(__file__).resolve().parents[1]/"mod"
def function(file, signature):
    source=(mod/file).read_text("utf-8-sig")
    start=source.index(signature)
    return source[start:source.index("\n}",start)+2]

install(vm,function("Interface.galaxy","void ums_overlaySeat("))
install(vm,function("tracked/DialogControls.galaxy","bool UMSX_WindowVisibility("))
install(vm,galaxy("WindowGraph49"))
install(vm,galaxy("BuilderSurface50"))
vm.eval("""
let bank=new Map(),error="",ums_overlayVisible=[0],actual=[false,false,false],x=-3;
let libA55E0401_gv_ums_masked=true;
const libA55E0401_gv_ums_browsing=[],libA55E0401_gv_ums_overlayVisible=ums_overlayVisible;
const libA55E0401_gf_GuiOverlaySeat=ums_overlaySeat,libA55E0401_gf_GuiHuman=()=>true;
const c_maxPlayers=3,c_playerTypeUser=1,c_playerStatusActive=1,PlayerType=()=>1,PlayerStatus=()=>1;
const UMS_GetMappedPlayer=p=>3-p, UMSX_OverlayIndex=()=>0;
const PlayerGroupSingle=p=>p,DialogSetVisible=(id,p,v)=>actual[p]=v,DialogIsVisible=(id,p)=>actual[p];
const libA55E0401_gv_ums_src=1,libA55E0401_gv_ums_sec="a",libA55E0401_gf_GuiGet=k=>bank.get(k)||"";
const UMSX_BankKeyExists=(b,s,k)=>bank.has(k),UMS_LoadBool=k=>bank.get("B"+k)==="1";
const DataTableSetString=(_,k,v)=>error=k;
const StringWord=(s,n)=>s.split(" ")[n-1]||"",StringToInt=Number,IntToString=String,StringToFixed=Number;
const StringLength=s=>s.length,StringSub=(s,a,b)=>s.slice(a-1,b),StringFind=(s,c)=>s.indexOf(c)+1;
const DialogIsFullscreen=()=>false,DialogGetRelativeDialog=()=>0,DialogGetAnchor=()=>4;
const DialogGetOffsetX=()=>x,DialogGetOffsetY=()=>0,DialogGetHeight=()=>120,DialogGetWidth=()=>350;
const DialogIsEnabled=()=>true,DialogGetTransparency=()=>0,DialogIsImageVisible=()=>false;
const DialogGetImage=()=>"",DialogGetRenderPriority=()=>0,DialogGetChannel=()=>0;
const DialogIsOffscreen=()=>false,DialogIsModal=()=>true;
const before=()=>UMSF50_BuilderSurface("D",0,true),after=()=>UMSF50_BuilderSurface("D",7,false);
function expect(value){if(!value)throw Error("unexpected builder state "+error)}
const row="2 1 350 120 4 -3 0 0 0 0 0 0 0 1";
for(let n=0;n<100;n++){
    error="";bank.clear();bank.set("BDLive","0");
    ums_overlayVisible[0]=6;
    expect(before()&&ums_overlayVisible[0]===6);
    expect(after()&&ums_overlayVisible[0]===0);
    libA55E0401_gv_ums_masked=false;actual[1]=actual[2]=true;
    expect(after()&&!actual[1]&&!actual[2]);
    libA55E0401_gv_ums_masked=true;
    bank.set("BDLive","1");bank.set("dialog_D",row);bank.set("layoutdialog_D","0 absolute");
    bank.set("imgdialog_D","");bank.set("NameUIdialog_D","");
    ums_overlayVisible[0]=4;
    expect(before()&&after()&&!error);
    ums_overlayVisible[0]=2;expect(!after()&&error==="UMS.VerifyError");
    ums_overlayVisible[0]=4;x=0;expect(!after());x=-3;
    for(const k of [...bank.keys()]){
        let old=bank.get(k);bank.delete(k);expect(!before()&&error==="UMS.Block");bank.set(k,old);
    }
    bank.set("BDLive","2");expect(!before());
}
""")
print("PASS builder snapshots, overlay release, both seats, 100 cycles, changed layout and damaged bank")

from ums_scenario.fields import ScriptState
scripts=ScriptState()
scripts.widgets["gv_Menu"]="Dialog"
isolated, isolated_rows = generate(source,("gv_Menu",),("gv_Help",),expanded=True,scripts=scripts)
assert "IsolatedBuilder50\tDialog\tgv_Menu\t" in isolated_rows
assert "Partial\tDialog\tgv_Menu\t" in isolated_rows


def validate_isolated(code, rows):
    stream = list(tokens(code))
    verify(stream, pairs(stream), rows.splitlines())


validate_isolated(isolated, isolated_rows)
for code, rows in (
    (isolated.replace("gv_Menu=DialogLastCreated();", "other_gv_Menu=DialogLastCreated();"), isolated_rows),
    (isolated, isolated_rows.replace("IsolatedBuilder50\t", "Missing\t")),
    (isolated, isolated_rows.replace("BuilderSurface50\t", "Missing\t")),
    (isolated.replace("UMSF50_BuilderSurface(k,gv_Menu,false)", "true"), isolated_rows),
):
    try:
        validate_isolated(code, rows)
    except ValueError:
        continue
    raise AssertionError("unverified isolated dialog")
