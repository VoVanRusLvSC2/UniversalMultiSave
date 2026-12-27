"""Per-seat text can precede publication without losing the creator."""
from pathlib import Path
import quickjs
from widget_vm48 import install
from ums_scenario.templates import galaxy
import sys
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from check_compiled import verify_shared_ui, tokens, pairs
from ums_scenario.fields import generate
from ums_scenario.frontend.recovery_ast import index


def publish(field, prefix, before="", after=""):
    return f"""
    group=PlayerGroupAll();
    seat=-1;
    while(true) {{
        seat=PlayerGroupNextPlayer(group,seat);
        if(seat<0) {{ break; }}
        {before}
        {field}[seat]=Dialog{prefix}LastCreated();
        {after}
    }}
"""


text='libNtve_gf_SetDialogItemText(DialogControlLastCreated(),(IntToText(gv_score[seat])+StringExternal("Unit")),PlayerGroupSingle(seat));'
style='libNtve_gf_SetDialogItemStyle(DialogControlLastCreated(),"Title",PlayerGroupSingle(seat));'
source = """int[17] gv_label;
int[17] gv_score;
int[17] gv_host;
void Build() {
    playergroup group;
    int seat;
    DialogCreate(500,400,c_anchorCenter,-10,0,true);
""" + publish("gv_host","") + """
    DialogControlCreate(DialogLastCreated(),c_triggerControlTypeLabel);
    DialogControlSetPosition(DialogControlLastCreated(),PlayerGroupAll(),c_anchorTop,5,0);
    DialogControlSetSize(DialogControlLastCreated(),PlayerGroupAll(),100,20);
""" + publish("gv_label","Control",text,style) + """}
void Change() {
    libNtve_gf_SetDialogItemText(gv_label[EventPlayer()],StringToText(""),PlayerGroupSingle(EventPlayer()));
}"""


def verify(script, report):
    stream=list(tokens(script))
    verify_shared_ui(stream,pairs(stream),report.splitlines())


for candidate in (source,source.replace(text,"").replace(style,style+text)):
    code,report=generate(candidate,(),(),expanded=True)
    assert "SharedSeatCaption50" in report and "Supported\tControl\tgv_label[i0]" in report, report
    assert not index(code)["errors"]
    verify(code, report)
    for probe in ("&272", "UMSF50_CaptureSeatCaption(k,p)", "UMSF50_SeatCaption(k,0,true)", "UMSF50_SeatCaption(k,p,false)"):
        assert probe in code
        try:
            verify(code.replace(probe,"true"), report)
        except ValueError:
            continue
        raise AssertionError(probe)
print("PASS shared seat captions, capture, preflight and readback")

for old,new in (("gv_score[seat]", "gv_score[1]"), ("IntToText","Unknown"),
                ("PlayerGroupSingle(seat)", "PlayerGroupSingle(2)"), ("c_anchorTop","Unknown()"),
                ("c_triggerControlTypeLabel","c_triggerControlTypeImage"), (style,""),
                (text,text+text),("DialogControlSetSize","Unknown")):
    _,bad=generate(source.replace(old,new),(),(),expanded=True)
    assert "SharedSeatCaption50" not in bad, old
print("PASS unsafe caption loops do not qualify")

# Run the emitted validators with a two-user SDK fixture. The engine's text
# handles are opaque, so only the fixture can assert their exact contents.
vm=quickjs.Context()
# Galaxy initializes string locals to the empty string.
install(vm,galaxy("GraphControl49").replace("string issue;", 'string issue="";'))
install(vm,galaxy("SharedSeatCaption50"))
vm.eval("""
const c_triggerControlTypeCheckBox=9,c_triggerControlTypeButton=10;
const c_maxPlayers=4,c_playerTypeUser=1,c_playerStatusActive=1,c_triggerControlTypeLabel=7;
const IntToString=String,PlayerType=p=>p<=2?1:0,PlayerStatus=()=>1;
const DialogControlGetDialog=id=>9, DialogControlGetType=id=>7;
const table=new Map(),bank=new Map(),errors=[];
const DataTableValueExists=(_,k)=>table.has(k), DataTableGetInt=(_,k)=>table.get(k)||0;
const DataTableGetString=(_,k)=>table.get(k),DataTableSetString=(_,k,v)=>errors.push(k);
const UMS_LoadInt=k=>bank.get(k)||0, UMS_LoadString=k=>bank.get(k)||"";
const UMS_LoadBool=k=>!!bank.get(k), UMS_GetMappedPlayer=p=>3-p;
const UMSX_ControlPayload=k=>bank.has(k+"Prop16") && bank.has(k+"Prop256");
const UMSX_FadePayload=()=>true;
function expect(v){if(!v)throw Error(JSON.stringify(errors))}
function write(id,p,text,style){
    const m="UMS.ui."+id+"."+p;
    table.set(m+"Prop",272);table.set(m+"Prop16",text);table.set(m+"Prop256",style);
}
write(3,1,"","Title");write(3,2,"25 C","Title");
UMSF50_CaptureSeatCaption("a",3);
expect(!errors.length);
bank.set("aSeats48",7);
for(let p=1;p<=2;p++){
    let k="au"+p;
    for(let prop of ["Prop","Prop16","Prop256"])bank.set(k+prop,table.get("UMS.ui.3."+p+prop));
    bank.set(k+"Flags",10);bank.set(k+"Type",8);bank.set(k+"full",1);
    bank.set(k+"HasW",true);bank.set(k+"pos","4,1,7");
}
for(let id=4;id<104;id++){
    table.clear();
    expect(UMSF50_SeatCaption("a",0,true));
    for(let p=1;p<=2;p++){
        let k="au"+p;
        write(id,UMS_GetMappedPlayer(p),bank.get(k+"Prop16"),bank.get(k+"Prop256"));
    }
    expect(UMSF50_SeatCaption("a",id,false));
    expect(table.get("UMS.ui."+id+".1Prop16")==="25 C");
    expect(table.get("UMS.ui."+id+".2Prop16")==="");
    write(id,1,"changed","Other");
    expect(!UMSF50_SeatCaption("a",id,false) && errors.pop()==="UMS.VerifyError");
}
table.delete("UMS.ui.103.1Prop16");
UMSF50_CaptureSeatCaption("a",103);
expect(errors.pop()==="UMS.Block");
bank.set("au2Prop",16);
expect(!UMSF50_SeatCaption("a",0,true) && errors.pop()==="UMS.Block");
expect(!errors.length);
""")
print("PASS 100 simulated validator cycles with remapped users and corrupt journal probes")
