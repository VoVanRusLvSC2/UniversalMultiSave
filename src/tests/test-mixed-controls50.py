"""Per-slot effects cannot borrow a baseline or a click from a sibling."""
from types import SimpleNamespace
import quickjs

from ums_scenario.compiler.cell_ranges import selector
from ums_scenario.frontend.recovery_ast import index
from ums_scenario.templates import galaxy
from ums_scenario.verification.mixed_controls import bind, contracts, verify
from widget_vm48 import install, install_meter_range


source = """
int gv_frame;
int[5] gv_items;
void Init(){
    int i;
    const int last=3;
    DialogCreate(480,240,c_anchorCenter,0,0,true);
    gv_frame=DialogLastCreated();
    i=0;
    for(;i<=last;i+=1){
        libNtve_gf_CreateDialogItemButton(gv_frame,200,50,c_anchorTopLeft,0,0,StringToText(""),StringExternal("Key"),"image.dds");
        gv_items[i]=DialogControlLastCreated();
    }
    DialogControlCreate(gv_frame,c_triggerControlTypeProgressBar);
    gv_items[4]=DialogControlLastCreated();
    libNtve_gf_SetDialogItemMinimumValue(gv_items[4],0.0,PlayerGroupAll());
    libNtve_gf_SetDialogItemMaximumValue(gv_items[4],100.0,PlayerGroupAll());
    libNtve_gf_SetDialogItemCurrentValue(gv_items[4],12.0,PlayerGroupAll());
    DialogControlSetPosition(gv_items[4],PlayerGroupAll(), c_anchorCenter, 0, 0);
    DialogControlSetSize(gv_items[4],PlayerGroupAll(),100,30);
}
"""
path = "gv_items[i0]"
native = selector(path)+"(i0)"
facts = index(source)["widgets"]
effects = next(r[1:] for r in facts["controlEffects"] if r[0]=="gv_items[]")
records = contracts(facts,path,effects)
assert len(records)==2, (facts["slotEffects"],facts["cellRanges"],effects)
rows = ["LiveControl48\tControl\t"+path+"\tgv_frame\t"+native]
rows.extend("\t".join(("CellRange48","Control",path,*r[:3])) for r in records)
facts["localClicks"] = [["Pick","gv_items[1]","cursor"]]
graph = SimpleNamespace(built={})
assert not bind(facts,path,"gv_frame",native,effects,rows,graph,set())
rows.append(f"LocalClick49\tControl\t{path}\tgt\tPick\tgv_items[1]\t1\tcursor")
assert bind(facts,path,"gv_frame",native,effects,rows,graph,set())
built = [rows[-1].split("\t")]
assert verify(rows,built)=={path}
for tag in ("LocalClick49","SlotClick50","SlotEffects50","CellRange48"):
    try:
        verify([r for r in rows if not r.startswith(tag)],built)
    except ValueError:
        continue
    raise AssertionError(tag)
# A second report entry claiming the same bad slot cannot corroborate
# the first. Both the binding step and the packed audit check the range.
bad = [row.replace("gv_items[1]", "gv_items[5]") for row in rows]
try:
    verify(bad, built)
except ValueError as exc:
    assert "Invalid mixed click" in str(exc), exc
else:
    raise AssertionError("out-of-range event accepted by two matching records")
for key in ("cellRanges","rawControls","slotEffects"):
    assert not contracts({**facts,key:facts[key]*2},path,effects)
for slot in ("*", "0", "5"):
    extra = [["gv_items[]",slot,"libNtve_gf_SetDialogItemCurrentValue"]]
    assert not contracts({**facts,"slotWrites":facts["slotWrites"]+extra},path,effects)

vm = quickjs.Context()
install_meter_range(vm)
code = galaxy("GraphControl49")
start = code.index("bool UMSF49_Built(")
install(vm,code[start:code.index("\n}",start)+2])
vm.eval("""
let c_triggerControlTypeProgressBar=9, c_maxPlayers=3;
let data={aRaw48:11,aSeats48:6}, errors=[];
function IntToString(n){return String(n)}
function UMSF49_GraphControl(){return true}
function UMS_LoadInt(k){return data[k]||0}
function UMS_LoadReal(k){return data[k]||0}
function DataTableSetString(_,k,v){errors.push(k)}
for(let n=0;n<100;n++){
    for(let p=1;p<=2;p++){
        let k="au"+p+"Prop";
        data[k]=14;data[k+"2"]=0;data[k+"4"]=100;data[k+"8"]=n;
    }
    for(let before of [true,false]){
        let check=()=>UMSF49_Built("a",10,2,9,before,true);
        if(!check())throw Error("valid");
        for(let key of ["au1Prop","au2Prop8","au2Prop2"]){
            let saved=data[key];
            data[key]=key==="au1Prop"?6:101;
            if(check()||errors.pop()!==(before?"UMS.Block":"UMS.VerifyError"))throw Error(key);
            data[key]=saved;
            if(!check())throw Error("retry");
        }
    }
}
""")
print("PASS mixed slot evidence, click coverage and progress corruption x100")
