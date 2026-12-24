"""Only journal inherited absolute positions of proven movable stock panels."""
import quickjs
from ums_scenario.fields import generate, layout_recipes
from ums_scenario.templates import galaxy

source="""int gv_ui;
void Init(){
    DialogControlHookupStandard(c_triggerControlTypePanel,"UI/Body");
    gv_ui=DialogControlLastCreated();
    DialogControlSetPosition(gv_ui,PlayerGroupAll(),c_anchorTop,0,50);
}"""
seen=set()
assert layout_recipes(source,seen) and seen=={"gv_ui"}
for bad in (source.replace("Panel","Image"),source+"void X(){Other(gv_ui);}"):
    seen=set()
    layout_recipes(bad,seen)
    assert not seen
code,report=generate(source,(),(),expanded=True)
assert "StockPosition\tControl\tgv_ui" in report
assert code.index("UMSX_StockPosition47(gv_ui)") < code.index("UMSX_Control(k,gv_ui,true)")
vm=quickjs.Context()
vm.eval("""
let c_maxPlayers=6,c_playerTypeUser=1,c_playerStatusActive=1,bag={};
const PlayerType=p=>1,PlayerStatus=p=>p==5?0:1,UMSX_LayoutKey=(id,p)=>id+"."+p;
const DataTableValueExists=(_,k)=>k in bag,DataTableSetString=(_,k,v)=>bag[k]=v;
const DataTableSetInt=DataTableSetString,IntToString=String;
const DialogControlGetRelativeControl=(id,p)=>p==3?89:0,DialogControlIsFullDialog=(id,p)=>p==4;
const DialogControlGetAnchor=(id,p)=>p,DialogControlGetOffsetX=(id,p)=>-p,DialogControlGetOffsetY=(id,p)=>0;
""")
vm.eval(galaxy("StockPosition").replace("void ","function ").replace("int id","id").replace("int p","let p").replace("string key","let key"))
assert vm.eval("""for(let i=0;i<100;i++){
    bag={"9.1":"original"};UMSX_StockPosition47(9);
    if(bag["9.1"]!="original"||bag["9.2"]!="2 0 -2 0"||bag["9.2P"]!==0||Object.keys(bag).length!=3)throw Error();
} true""")
print("PASS stock panel first placement x100, player separation, relative and full-dialog exclusion")
