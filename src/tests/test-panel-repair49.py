import xml.etree.ElementTree as ET
from ums_scenario.analysis.globals import scan_scripts
from ums_scenario.fields import generate
from ums_scenario.frontend.recovery_ast import index, verify_worker

source="""int[8] gv_hosts;
int[8] gv_icons;
int gv_window;
void Show(int i){
    DialogCreate(Width(),80,0,0,0,false);
    gv_window=DialogLastCreated();
    DialogControlCreate(gv_window,c_triggerControlTypePanel);
    gv_hosts[i]=DialogControlLastCreated();
    DialogControlCreateInPanelFromTemplate(gv_hosts[i],c_triggerControlTypeImage,"TriggerDialogFrame/TriggerControlImageTemplate");
    gv_icons[i]=DialogControlLastCreated();
}
void Drop(){DialogDestroy(gv_window);}
"""

def compile_ui(text):
    files={"ui":text}
    state=scan_scripts(ET.Element("TriggerData"), "", files)
    code,report=generate("",[],[],expanded=True,scripts=state)
    return state,code,report

state,code,report=compile_ui(source)

from ums_scenario.parser.lexer import tokens,pairs
from ums_scenario.verification.panel_repair import verify_panel_repairs


def verify(text,rows):
    stream=list(tokens(text))
    return verify_panel_repairs(stream,pairs(stream),rows.splitlines())


verify_worker(code)
assert verify(code,report)==1
assert "Template child repair under a surviving panel" in report
assert "PanelRoot49\tControl\tgv_hosts[i0]\tgv_window" in report
assert "gv_hosts[i0]=UMSP49_Root(" in code

# A raw child must be rebuilt by the original native constructor. An
# explicitly empty template is still a template and is not interchangeable.
for suffix in ("Image","Label"):
    raw=source.replace("FromTemplate","").replace(',"TriggerDialogFrame/TriggerControlImageTemplate"','').replace("TypeImage","Type"+suffix)
    _,raw_code,raw_report=compile_ui(raw)
    assert verify(raw_code,raw_report)==1
    assert f'c_triggerControlType{suffix},"",false);' in raw_code
    assert 'id=UMSL47_DialogControlCreateInPanel(panel,kind);' in raw_code
    assert not compile_ui(raw.replace("gv_hosts[i],","gv_hosts[i+1],"))[0].panel_templates
assert not compile_ui(source.replace("TriggerDialogFrame/TriggerControlImageTemplate",""))[0].panel_templates

# Recovery uses UTF-16 offsets. A supplementary character in a comment must
# not detach an otherwise identical panel template from its assignment.
for prefix in ("// \U0001f308\U0001f680\n", "// \U0001f4a1\r\n"):
    shifted, shifted_code, shifted_report = compile_ui(prefix + source)
    assert shifted.panel_roots == state.panel_roots
    assert shifted.panel_templates.keys() == state.panel_templates.keys()
    assert verify(shifted_code, shifted_report) == 1
    assert shifted_code == code
for changed in (code.replace("UMSP50_Seats(k,", "Missing(k,"),
                code.replace("UMSP50_Index(", "Missing(", 1),
                code.replace("UMSP50_Index(", "Missing("),
                code.replace("UMSP50_Record(k,", "Missing(k,"),
                code.replace("UMSP50_Result(k,gv_icons[i0]", "UMSP50_Result(k,gv_icons[1]"),
                code.replace('key+"RootEmpty50"', 'key+"Missing"'),
                code.replace("gv_hosts[i0]=UMSP49_Root","other=UMSP49_Root"),
                code.replace("gv_hosts[i0],c_trigger","gv_hosts[1],c_trigger",1),
                code.replace("gv_icons[i0]=UMSP49_Transfer","other=UMSP49_Transfer"),
                code.replace("UMSL47_PanelLive(id) &&",""),
                code.replace("TriggerControlImageTemplate","UnprovenTemplate",1)):
    try:
        verify(changed,report)
    except ValueError:
        continue
    raise AssertionError("altered repair accepted")
for expr in ("gv_hosts[i+1]","gv_hosts[1]","GetPanel()"):
    state,_,_=compile_ui(source.replace("Template(gv_hosts[i]", "Template("+expr))
    assert not state.panel_templates
for unsafe in (source.replace("TriggerControlImageTemplate","Other"),
               source.replace("int[8] gv_hosts","int[3] gv_hosts"),
               source.replace("gv_icons[i]=Dialog", "gv_icons[i]=Other();gv_icons[i]=Dialog")):
    _,_,rows=compile_ui(unsafe)
    assert "PanelRepair49" not in rows
_,code,report=compile_ui(source.replace("Template(gv_hosts[i]", "Template(DialogControlLastCreated()"))
assert verify(code,report)==1
print("PASS panel repair requires matched cell, layout, parent claim and both transfer phases")

# Declaration order is intentionally opposite to the layout order.
sibling=source.replace("int[8] gv_icons;", "int[8] gv_second; int[8] gv_icons;")
block=source[source.index("    DialogControlCreateInPanel"):source.index("}")]
sibling=sibling.replace(block,block+block.replace("gv_icons","gv_second"))
_,code,report=compile_ui(sibling)
assert verify(code,report)==2
order="PanelOrder49\tControl\tgv_hosts[i0]\tgv_icons[i0],gv_second[i0]"
assert order in report,report
assert code.index("gv_icons[i0]=UMSP49_Transfer")<code.index("gv_second[i0]=UMSP49_Transfer")
try:
    verify(code,report.replace(order,order.replace("gv_icons[i0],gv_second[i0]","gv_second[i0],gv_icons[i0]")))
except ValueError:
    pass
else:
    raise AssertionError("incorrect panel order accepted")
print("PASS template siblings replay in constructor order despite reversed declarations")

import sys
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from check_compiled import verify as verify_compiled
inventory={}
verify_compiled(code,startup=report.splitlines(),inventory=inventory)
assert inventory["panelRepairs"]==2
print("PASS panel repair coexists with the existing ownership verifier")

block=source[source.index("    DialogControlCreateInPanel"):source.index("}")]
grid=source.replace("int[8] gv_icons","int[8][5] gv_icons").replace(block,"".join(
    block.replace("gv_icons[i]",f"gv_icons[i][{col}]") for col in (1,2,3,4)))
state,code,report=compile_ui(grid)
assert verify(code,report)==1
verify_compiled(code,startup=report.splitlines())
assert 'IntToString(i1);' in code
_,renamed,renamed_report=compile_ui("int i1; int umsLocal_i1;\n"+grid)
assert "IntToString(umsLocal_i1_)" in renamed
assert verify(renamed,renamed_report)==1
verify_compiled(renamed,startup=renamed_report.splitlines())
for changed in (grid.replace("[i][1]", "[i][3]"),grid.replace("[i][1]","[i][i]"),
                grid.replace("Template(gv_hosts[i]", "Template(gv_hosts[0]",1),
                grid.replace("ImageTemplate", "DifferentTemplate",1)):
    assert not compile_ui(changed)[0].panel_templates
try:
    verify(code.replace("gv_hosts[i0],c_trigger", "gv_hosts[i1],c_trigger",1),report)
except ValueError:
    pass
else:
    raise AssertionError("wrong parent axis accepted")
print("PASS template grid requires complete, ordered writers under the first axis")

from ums_scenario.verification.widget_claims import verify_observed_claims
files={"ui":source}
state=scan_scripts(ET.Element("TriggerData"), "", files)
_,report=generate("",[],[],expanded=True,scripts=state)
assert verify_observed_claims(files.values(),report.splitlines())==3
try:
    verify_observed_claims([files["ui"].replace("gv_window=UMSL47_Claim(", "other=UMSL47_Claim(")],report.splitlines())
except ValueError:
    pass
else:
    raise AssertionError("unbound window accepted")
other=source.replace("int[8] gv_icons;", "int[8] gv_icons; int[8] gv_extra;")
other=other.replace(block,block+block.replace("gv_icons","gv_extra").replace("ImageTemplate","OtherTemplate"))
assert not compile_ui(other)[0].panel_roots
print("PASS panel root needs an exact window assignment and known named children")

# Execute the actual panel validator independently of the save/load mocks.
import quickjs
from widget_vm48 import install
from ums_scenario.templates import galaxy

vm=quickjs.Context()
install(vm,galaxy("PanelSeats50"))
vm.eval("""
const c_maxPlayers=5,c_playerTypeUser=1,c_playerStatusActive=1;
const libA55E0401_gv_ums_src=0,libA55E0401_gv_ums_sec=0;
const bank={xUILive:true,xSeats48:7,xu1Type:3,xu2Type:3,xu1Flags:10,xu2Flags:0,
            xu1HasW:true,xu1W:0,xu1H:5,xu1HasImage:true,xu1Image:""};
const table={},errors=[],m="UMS.ui.8.3";
const IntToString=String, UMS_LoadInt=k=>bank[k]??0,UMS_LoadBool=k=>!!bank[k],
    UMS_LoadString=k=>bank[k]??"",UMSX_BankKeyExists=(a,b,k)=>k.slice(1) in bank,
    UMSX_ControlPayload=k=>true,UMSX_FadePayload=k=>true;
const UMS_GetMappedPlayer=p=>p===1?3:0,PlayerType=q=>1,PlayerStatus=q=>1;
const DataTableSetString=(g,k,v)=>errors.push([k,v]),DataTableValueExists=(g,k)=>k in table,
    DataTableGetInt=(g,k)=>table[k],DataTableGetBool=DataTableGetInt,DataTableGetString=DataTableGetInt;
function must(v){if(!v)throw Error(JSON.stringify(errors))}
const UMSX_LayoutKey=(id,q)=>id+"."+q,StringWord=(s,n)=>s.split(" ")[n-1];
function check(b){return UMSP50_Seats("x",b?0:8,2,b)}
for(let i=0;i<100;i++){
    must(check(true));
    for(let [suffix,value] of Object.entries({V:false,E:false,W:0,H:5,Image:""}))table[m+suffix]=value;
    must(check(false));
    for(let key of Object.keys(table)){
        let value=table[key];delete table[key];
        must(!check(false)&&errors.pop()[0]==="UMS.VerifyError");
        table[key]=value;
    }
    table[m+"V"]=true;must(!check(false)&&errors.pop()[1].includes("visibility"));
    for(let k of ["xSeats48","xu1Type","xu2Flags"]){
        let value=bank[k];delete bank[k];
        must(!check(true)&&errors.pop()[0]==="UMS.Block");bank[k]=value;
    }
}
Object.assign(bank,{xu1pos:"0 0 -7 0 R",xu1rel:"sibling"});
Object.assign(table,{[m+"V"]:false,"8.3":"0 0 -7 0","8.3P":18,"8.3G":4,
                    "UMS.anchor.18":4,"UMS.key.sibling":18});
must(check(false));
for(let key of ["8.3G","UMS.anchor.18","UMS.key.sibling","8.3","8.3P"]){
    let value=table[key];table[key]=key==='8.3'?'0 0 99 0':99;
    must(!check(false)&&errors.pop()[0]==="UMS.VerifyError");
    table[key]=value;
}
bank.xu1pos="0 0 -7 0";must(check(false));
delete bank.xu1rel;must(!check(false)&&errors.pop()[1].includes("absolute"));
table["8.3P"]=0;must(check(false));
must(!errors.length);
""")
print("PASS panel seat validation x100, mapped flags, missing payload, zero size and empty artwork")
