from ums_scenario.compiler.dialogs import project_families
from ums_scenario.fields import generate
source="""int gv_ui;
playergroup gv_team;
void Init(){
    DialogCreate(950,225,c_anchorTop,0,130,true);
    libNtve_gf_CreateDialogItemImage(DialogLastCreated(),321,49,c_anchorTop,0,50,StringToText(""),"image.dds",c_triggerImageTypeNormal,false,Color(100,100,100),c_triggerBlendModeNormal);
    DialogSetImageVisible(DialogLastCreated(),false);
    DialogSetTransparency(DialogLastCreated(),100.0);
    DialogSetVisible(DialogLastCreated(),gv_team,true);
    gv_ui=DialogLastCreated();
    Wait(0.125,c_timeGame);
    DialogSetTransparency(gv_ui,40.0);
}
"""
import quickjs
from ums_scenario.frontend.recovery_ast import verify_worker
from widget_vm48 import install

image=next(line for line in source.splitlines() if "CreateDialogItemImage" in line)
double=source.replace(image,image+"\n"+image.replace("image.dds","frame.dds"))
code,report=generate(double,[],[],expanded=True)
verify_worker(code)
start=code.index("void UMSX_UI")
body=code[start:code.index("\n}",start)+2]
assert body.count("UMSX_DialogDestroy(")==2
assert "Wait(" not in body and "gv_team" not in body and "40.0" not in body
assert "Partial\tDialog\tgv_ui" in report
vm=quickjs.Context()
install(vm,body)
vm.eval("""
let gv_ui=0,seq=0,fail=0,images=[],retired=[],errors=0;
const c_anchorTop=1,c_triggerImageTypeNormal=1,c_triggerBlendModeNormal=1;
function DialogCreate(){return ++seq}
function DialogLastCreated(){return seq}
function StringToText(x){return x}
function Color(){return 0}
function libNtve_gf_CreateDialogItemImage(id,w,h,a,x,y,label,path){
    if(id!==seq || gv_ui)throw Error("premature handoff");
    images.push(path);
    return images.length===fail ? 0 : images.length;
}
function DialogSetImageVisible(){}
function DialogSetTransparency(){}
function UMSX_DialogDestroy(id){retired.push(id)}
function DataTableSetString(){errors++}
""")
run=body.split("(")[0].split()[1]
assert vm.eval("""
for(let i=0;i<100;i++){
    gv_ui=0;images=[];fail=i%3;
    const count=errors;
    """+run+"""();
    if(fail){
        if(gv_ui || errors!==count+1 || retired[retired.length-1]!==seq)throw Error("leak");
    } else if(gv_ui!==seq || images.join(",")!=="image.dds,frame.dds")throw Error("order");
}
errors===66 && retired.length===errors
""")
for bad in (source.replace(image,"    Wait(0.0,c_timeGame);\n"+image),
            source.replace("321,49","ReadSize(),49"),
            source.replace("gv_team,true","GetTeam(),true"),
            source.replace("gv_ui=DialogLastCreated();","gv_ui=DialogLastCreated(); Use(DialogControlLastCreated());")):
    assert "gv_ui" not in project_families(bad)[0],bad
print("PASS static artwork before publication, failed allocations x100, escapes and waits")

# The public variable is an integer member. A copied record escapes just
# like a copied member, and cannot be retired by the single-owner path.
record=source.replace("int gv_ui;", "struct Panel {int lv_window;}; Panel gv_panel;").replace("gv_ui","gv_panel.lv_window")
record+="""
void InitGlobals(){gv_panel.lv_window=c_invalidDialogId;}
void InitMap(){InitGlobals();Init();}
"""
field="gv_panel.lv_window"
assert project_families(record)[2]=={field:[]}
for bad in (record+"void Borrow(){Other(gv_panel);}",
            record+"void Borrow(){Other(gv_panel.lv_window);}",
            record+"void Borrow(){DialogDestroyAll();}",
            record+"void Borrow(){DialogDestroy(gv_panel.lv_window);}",
            record.replace("InitGlobals();Init();","Init();"),
            record.replace("InitGlobals();Init();","InitGlobals();InitGlobals();Init();"),
            record.replace("gv_panel.lv_window=c_invalidDialogId;", "gv_panel.lv_window=0;")):
    assert field not in project_families(bad)[2],bad
assert field not in project_families(record,include_names={"gv_panel"})[2]
code,report=generate(record,[],[],expanded=True)
verify_worker(code)
assert "DialogLifetime\tDialog\t"+field in report
assert "Partial\tDialog\t"+field in report
vm=quickjs.Context()
for prefix in ("void UMSX_Retire","void UMSX_UI"):
    start=code.index(prefix)
    install(vm,code[start:code.index("\n}",start)+2])
prepare=next(l for l in code.splitlines() if "UMSX_Retire" in l and "UMS_LoadInt" in l)
vm.eval("""
let gv_panel={lv_window:-1}, live=false,life=1,retired=[],images=0,seq=0;
const c_invalidDialogId=-1,c_anchorTop=1,c_triggerImageTypeNormal=1,c_triggerBlendModeNormal=1;
function UMS_LoadBool(){return live}
function UMS_LoadInt(){return life}
function DialogCreate(){return ++seq}
function DialogLastCreated(){return seq}
function UMS_RegisterDialog(k,v){if(v!==0)throw Error("detach")}
function UMSX_DialogDestroy(id){retired.push(id)}
function DialogSetVisible(){throw Error("hidden instead of retired")}
function DialogSetImageVisible(){}
function DialogSetTransparency(){}
function Color(){return 0}
function StringToText(){return ""}
function libNtve_gf_CreateDialogItemImage(){return ++images}
function prepare(k){"""+prepare+"""}
""")
assert vm.eval("""
for(let i=1;i<=100;i++){
 live=true;life=2;prepare("k");prepare("k");
 if(gv_panel.lv_window!==i || images!==i)throw Error("duplicate");
 live=false;life=1;prepare("k");prepare("k");
 if(gv_panel.lv_window!==-1 || retired.length!==i || retired[i-1]!==i)throw Error("stale");
}
true
""")
print("PASS record window lifetime x100, restore from absence, repeated preparation and alias exclusions")

from ums_scenario.parser.lexer import tokens,pairs
from ums_scenario.verification.live_owners import verify_live_owners
from ums_scenario.templates import galaxy
def audit(text):
    stream=list(tokens(text))
    verify_live_owners(stream,pairs(stream),report.splitlines())

audit(code)
instrumented=code.replace("libNtve_gf_CreateDialogItemImage(", "UMSX_libNtve_gf_CreateDialogItemImage(")
assert instrumented!=code
audit(instrumented)
for bad in (code.replace("DialogGetTransparency(id)","0.0"),
            code.replace("image.dds","other.dds"),
            code.replace("UMSX_DialogDestroy(umsPair","SkipDestroy(umsPair"),
            code.replace("UMSX_DialogDestroy(gv_panel.lv_window)","UMSX_DialogDestroy(0)"),
            code.replace("DialogSetImageVisible(DialogLastCreated(),false)", "DialogSetImageVisible(DialogLastCreated(),true)"),
            code.replace('UMSF49_ArtRecord("A','UMSF49_ArtRecord("B'),
            code.replace('UMSF49_PrivateWindow(k,gv_panel.lv_window)','true'),
            code.replace('UMS_SaveInt(k+"Life",1)','UMS_SaveInt(k+"Life",2)')):
    assert bad!=code
    try:
        audit(bad)
    except ValueError:
        continue
    raise AssertionError("lifetime transfer missing")
vm=quickjs.Context()
install(vm,galaxy("PrivateWindow49"))
assert vm.eval("""
let row={},payload=true,errors=0;
function libA55E0401_gf_GuiGet(k){return row[k]||""}
function UMS_LoadBool(k){return row["B"+k]==="1"}
function UMSF49_WindowRecord(){return payload}
function DataTableSetString(_,k,msg){if(k!=="UMS.Block")throw Error(msg);errors++}
for (const live of ["","0","1","2"]) {
 for (const life of ["","1","2","3"]) {
    row={BkLive:live,IkLife:life};
    if(UMSF49_ArtRecord("k")!==((live==="0"&&life==="1")||(live==="1"&&life==="2")))throw Error(live+life);
 }
}
row={BkLive:"1",IkLife:"2"};payload=false;
!UMSF49_ArtRecord("k") && errors===15
""")
print("PASS art bank preflight, missing payload, conflicting flags and packed phase mutations")

two=record.replace(image,image+"\n"+image.replace("image.dds","frame.dds"))
code,report=generate(two,[],[],expanded=True)
audit(code)
swapped=code.replace("image.dds","temp.dds").replace("frame.dds","image.dds").replace("temp.dds","frame.dds")
try:
    audit(swapped)
except ValueError as error:
    assert "artwork constructor" in str(error)
else:
    raise AssertionError("reversed decorations accepted")
print("PASS packed art constructor, draw order, retirement and failed child cleanup mutations")

from ums_scenario.compiler.displaced import Handoffs
hand=Handoffs(record)
code,report=generate(record,[],[],expanded=True,handoffs=hand)
assert field in hand.art
packed=hand.apply()+"\n"+code
verify_worker(packed)
audit(packed)
from ums_scenario.presentation import index_table_names
audit(index_table_names(packed))

for old in ("UMSF49_ArtHistory(k,2,", "UMSF49_ArtHistory(k,0,0)", "previous==", "UMSF49_ArtHandoff("):
    try:
        audit(packed.replace(old,"Missing("))
    except ValueError:
        pass
    else:
        raise AssertionError(old)

vm=quickjs.Context()
install(vm,galaxy("ArtHistory49"))
install(vm,galaxy("ArtPrepare49").replace("@key","Head").replace("@owner","head"))
vm.eval("""
let head=0, seq=0, table={}, reg={}, bank={}, live=new Set(), error="";
const c_invalidDialogId=-1,IntToString=String;
function DataTableValueExists(_,k){return k in table}
function DataTableGetInt(_,k){return table[k]||0}
function DataTableSetInt(_,k,v){table[k]=v}
function DataTableSetString(_,k,v){error=k}
function DataTableValueRemove(_,k){delete table[k]}
function UMS_RegisterDialog(k,v){reg[k]=v}
function UMS_SaveInt(k,v){bank[k]=v}
function UMS_SaveBool(k,v){bank[k]=v}
function UMS_LoadInt(k){return bank[k]||0}
function UMS_LoadBool(k){return !!bank[k]}
function UMSF49_FixedSurface(k,id,before){return before||reg[k]===id}
function UMSF49_WindowRecord(k){return bank[k+"Live"]}
function UMSF49_VerifyWindow(k,id){return id===reg[k] && live.has(id)}
function UMSX_UIHead(){head=++seq; live.add(head)}
function UMSX_RetireHead(){live.delete(head);head=0}
function publish(){
    live.add(++seq);
    head=UMSF49_ArtHandoff("Head",head,seq);
    reg.Head=head;
}
function save(){
    bank={HeadLive:head>0};
    if(!UMSF49_ArtHistory("Head",0,head)) throw Error(error);
    return bank;
}
function restore(snapshot,n){
    bank=snapshot;
    if(!UMSF49_ArtHistory("Head",1,head)||!UMSF49_ArtPrepareHead())throw Error(error);
    if(bank.HeadLive && head<=0)UMSX_UIHead();
    if(!bank.HeadLive && head>0)UMSX_RetireHead();
    reg.Head=head;
    if(!UMSF49_ArtHistory("Head",2,head)||live.size!==n ||
       [...live].join()!==Array.from({length:n},(_,i)=>i===n-1?head:reg["Head_Old"+(i+1)]).join())
        throw Error("history mismatch "+n);
}
let empty=save();
publish();let first=save();
publish();publish();let third=save();
for(let i=0;i<100;i++){
    restore(first,1);publish();restore(third,3);restore(third,3);restore(empty,0);restore(third,3);
}
delete bank.Head_Old2Live;
if(UMSF49_ArtHistory("Head",1,head)||error!=="UMS.Block")throw Error("missing slot");
delete table["UMS.art.Head_Old2"];
if(UMSF49_ArtHistory("Head",0,head)||error!=="UMS.Block")throw Error("bad save");
""")
print("PASS repeated artwork publications, rollback, empty state, history corruption x100")

# Resume workers separate the publication from the original constructor.
worker='void Resume(){if(true){gv_panel.lv_window = DialogLastCreated();}}'
handoff=Handoffs('// 🚀', worker)
assert handoff.bind_art(field)
assert handoff.workers().count('UMSF49_ArtHandoff(')==1
assert not Handoffs(worker, worker.replace("Resume","Second")).bind_art(field)

from ums_scenario.compiler import art_order
from ums_scenario.presentation import binding_key
sibling=record.replace("int lv_window;", "int lv_window; int lv_other;")
sibling=sibling.replace("void InitGlobals(){","void Other(){"+source.split("void Init(){")[1].replace("gv_ui","gv_panel.lv_other")+"void InitGlobals(){gv_panel.lv_other=c_invalidDialogId;")
hand=Handoffs(sibling)
code,report=generate(sibling,[],[],expanded=True,handoffs=hand)
from ums_scenario.verification.layout import verify_layout_transaction
assert len(hand.art)==2, hand.art
packed=hand.apply()+"\n"+code
verify_worker(packed)
audit(packed)
audit(index_table_names(packed))
stream=list(tokens(packed))
assert verify_layout_transaction(stream,pairs(stream))
for phase in range(4):
    try:
        audit(packed.replace(f"UMSF49_ArtOrder({phase})","true"))
    except ValueError:
        pass
    else:
        raise AssertionError(phase)

vm=quickjs.Context()
vm.eval("""
let gv_panel={lv_window:-1,lv_other:-1},table={},reg={},bank={},live=new Map(),seq=0,error='';
const IntToString=String,c_invalidDialogId=-1;
function DataTableValueExists(_,k){return k in table}
function DataTableValueRemove(_,k){delete table[k]}
function DataTableGetInt(_,k){return table[k]||0}
function DataTableGetString(_,k){return table[k]||''}
function DataTableSetInt(_,k,v){table[k]=v}
function DataTableSetString(_,k,v){table[k]=v;if(k==='UMS.Block'||k==='UMS.VerifyError')error=v}
function UMS_SaveInt(k,v){bank[k]=v}
function UMS_SaveString(k,v){bank[k]=v}
function UMS_LoadInt(k){return bank[k]||0}
function UMS_LoadString(k){return bank[k]||''}
function UMS_LoadBool(k){return !!bank[k]}
function UMS_RegisterDialog(k,v){reg[k]=v}
""")
install(vm,art_order.history(hand.art))
for path in hand.art:
    k=binding_key(path,"Dialog")
    install(vm,galaxy("ArtPrepare49").replace("@key",k).replace("@owner",path))
    vm.eval("""
    function UMSX_UI@key(){@owner=++seq;live.set(seq,'@symbol')}
    function UMSX_Retire@key(){live.delete(@owner);@owner=-1}
    function publish@symbol(){let old=@owner;UMSX_UI@key();UMSF49_ArtHandoff('@key',old,@owner)}
    function save@symbol(){
        bank['@keyLive']=@owner>0;
        bank['@keyArtCount']=1+UMSF49_ArtCount('@key');
    }
    """.replace('@key',k).replace('@owner',path).replace('@symbol','A' if path==field else 'B'))
install(vm,art_order.order(hand.art))
vm.eval("""
function snapshot(){
    bank={};saveA();saveB();
    if(!UMSF49_ArtOrder(0))throw Error(error);
    return bank;
}
function load(b,want){
    bank=b;
    for(let phase of [1,3,2])if(!UMSF49_ArtOrder(phase))throw Error(error);
    if([...live.values()].join('')!==want)throw Error('wrong order '+want);
}
const empty=snapshot();
publishA();publishB();publishA();publishB();const abab=snapshot();
load(empty,'');
publishA();publishB();publishB();publishA();const abba=snapshot();
for(let j=0;j<100;j++){
    const ids=[...live.keys()].slice(0,2).join();
    load(abab,'ABAB');load(abba,'ABBA');
    if([...live.keys()].slice(0,2).join()!==ids)throw Error('prefix recreated');
    load(empty,'');load(abba,'ABBA');
}
bank.ArtSeq491=bank.ArtSeq492;
if(UMSF49_ArtOrder(1))throw Error('bad counts');
""")
print("PASS interleaved artwork window order, prefix reuse and fresh sessions x100")

assert report.count("Private artwork window.")==2
good=report
report="\n".join(row for row in good.splitlines() if not row.startswith("ArtHistory49\t"))
try:
    audit(packed)
except ValueError:
    pass
else:
    raise AssertionError("lost history claims")
report=good
missing=Handoffs(sibling.replace("gv_panel.lv_other=DialogLastCreated();",""))
_,review=generate(sibling,[],[],expanded=True,handoffs=missing)
assert "Private artwork window." not in review
print("PASS complete publication coverage required before artwork certification")
