import xml.etree.ElementTree as ET
from ums_scenario.analysis.globals import scan_scripts
from ums_scenario.fields import generate
from ums_scenario.frontend.recovery_ast import index, verify_worker

def compile_ui(text):
    files={"ui":text}
    state=scan_scripts(ET.Element("TriggerData"), "", files)
    code,report=generate("",[],[],expanded=True,scripts=state)
    return state,code,report


source='''int[8] gv_hosts;
int[8] gv_icons;
int gv_window;
int[5] gv_pages;
void Show(int i){
    DialogCreate(Width(),80,c_anchorTop,0,0,false);
    gv_window=DialogLastCreated();
    gv_pages[3]=DialogLastCreated();
    DialogSetImageVisible(gv_window,false);
    libNtve_gf_CreateDialogItemImage(gv_window,50,50,c_anchorTop,0,0,StringToText(""),"bg.dds",c_triggerImageTypeNormal,false,Color(100,100,100),c_triggerBlendModeNormal);
    DialogControlFadeTransparency(DialogControlLastCreated(),PlayerGroupAll(),0.0,12.0);
    while(i<8){
        DialogControlCreate(gv_window,c_triggerControlTypePanel);
        gv_hosts[i]=DialogControlLastCreated();
        DialogControlCreateInPanelFromTemplate(gv_hosts[i],c_triggerControlTypeImage,"TriggerDialogFrame/TriggerControlImageTemplate");
        gv_icons[i]=DialogControlLastCreated();
        i+=1;
    }
    libNtve_gf_CreateDialogItemImage(gv_window,50,50,c_anchorTop,0,0,StringToText(""),"top.dds",c_triggerImageTypeNormal,false,Color(100,100,100),c_triggerBlendModeNormal);
}
int gv_extra;
void D(){DialogDestroy(gv_extra);}
void Other(){
    DialogCreate(50,80,c_anchorTop,0,0,false);
    gv_pages[2]=DialogLastCreated();
}
'''
state,code,report=compile_ui(source)

from ums_scenario.parser.lexer import tokens, pairs
from ums_scenario.presentation import binding_key, index_table_names
from ums_scenario.verification.panel_repair import verify_panel_repairs


def verify(script):
    stream = list(tokens(script))
    assert verify_panel_repairs(stream,pairs(stream),report.splitlines()) == 1


assert "PanelShell50\tDialog\tgv_window\tgv_pages[3]" in report,report
verify(code)
verify(index_table_names(code))
key=binding_key("gv_window","Dialog")
for before,after in [("aliasId=gv_pages[3]","aliasId=gv_pages[2]"),("bg.dds","bad.dds"),
                     ("UMSP50_Shell"+key+"(2)","Skip()")]:
    assert before in code
    try:
        verify(code.replace(before,after))
    except ValueError:
        continue
    raise AssertionError(before)
print("PASS panel host and overlay order verification")

import quickjs
from widget_vm48 import install

vm=quickjs.Context()
vm.eval("""
let gv_window=1,gv_pages=[0,0,0,1],id=1;
const live=new Set([1]), claims={}, images=[], bank={};
const libA55E0401_gv_ums_src=0,libA55E0401_gv_ums_sec=0;
const c_anchorTop=1,c_triggerImageTypeNormal=2,c_triggerBlendModeNormal=0;
const StringToText=String,Color=()=>0,PlayerGroupAll=()=>1;
let dropClaim="";
function UMSL47_Claim(k,_,v){if(dropClaim===k)return 0;claims[k]=v;return v;}
function UMSL47_Owns(k,_,v){return claims[k]===v&&live.has(v);}
function UMSL47_DialogLive(v){return live.has(v);}
function UMSL47_DialogDestroy(v){if(!live.delete(v))throw Error('double retire')}
function UMSL47_DialogCreate(w,h,a,x,y,m){
    if(w!=100||h!=200||a!=1||x!=0||y!=0||m)throw Error('geometry');
    live.add(++id);return id;
}
function UMSX_libNtve_gf_CreateDialogItemImage(v,w,h,a,x,y,t,name){
    if(!live.has(v))throw Error('dead parent');
    return images.push(name)
}
function UMSX_DialogControlFadeTransparency(id,pg,span,alpha){
    if(images[id-1]!=="bg.dds"||span!==0||alpha!==12)throw Error("wrong artwork")
}
function UMS_SaveInt(k,v){bank["I"+k]=v}
function UMS_LoadInt(k){return bank["I"+k]||0}
function UMS_LoadBool(k){return !!bank["B"+k]}
function UMSX_BankKeyExists(_,__,k){return k in bank}
const DialogGetWidth=()=>100,DialogGetHeight=()=>200,DialogGetAnchor=()=>1;
const DialogGetOffsetX=()=>0,DialogGetOffsetY=()=>0,DialogIsModal=()=>false;
const c_maxPlayers=5, c_playerTypeUser=1,c_playerStatusActive=1,IntToString=String;
const UMS_LoadReal=k=>bank["F"+k],UMS_LoadString=k=>bank["S"+k];
const UMS_GetMappedPlayer=s=>s===1?3:(s===2?1:0),PlayerType=()=>1,PlayerStatus=()=>1;
const audience={1:true,3:false};
function UMSX_WindowVisibility(w,layer,p,read){
    if(!live.has(w)||layer!==7||!(p in audience)||!read)throw Error('wrong visibility route');
    return audience[p];
}
const UMSX_OverlayIndex=()=>7,DialogIsOffscreen=()=>false,DialogIsFullscreen=()=>false;
const DialogGetRelativeDialog=()=>0,DialogGetChannel=()=>0,DialogGetRenderPriority=()=>2;
const DialogGetImage=()=>"",DialogGetTransparency=()=>0;
const DialogIsEnabled=()=>true,DialogIsImageVisible=()=>false;
""")
start=code.index("bool UMSP50_New"+key)
end=code.index("\n}",code.index("bool UMSP50_Shell",start))+2
install(vm," "+code[start:end])
peer=binding_key("gv_pages[i0]","Dialog")+"_3"
vm.eval(f"const k='{key}',p='{peer}',io=UMSP50_Shell{key};")
vm.eval("""
function must(v){if(!v)throw Error("panel contract")}
UMSL47_Claim(k,false,1);UMSL47_Claim(p,false,1);
must(io(0));
bank["B"+k+"UILive"]=bank["B"+p+"UILive"]=true;
for(const name of [k,p]){
    for(const [suffix,v] of Object.entries({mode:1,w:100,h:200,a:1,x:0,y:0}))
        UMS_SaveInt(name+"surf"+suffix,v);
    UMS_SaveInt(name+"UID47",3);
    UMS_SaveInt(name+"Seats47",7);
    bank["S"+name+"surfChannel"]="0 0";bank["S"+name+"surfOrder"]="2";
    bank["S"+name+"surfimg"]="";bank["F"+name+"surfalpha"]=0;
    bank["NameT"+name+"surftitle"]="";
    bank["B"+name+"show1"]=false;bank["B"+name+"show2"]=true;
}
must(io(1));
for(const prop in bank){
    const value=bank[prop];
    delete bank[prop];must(!io(1));bank[prop]=value;
}
for(const [prop,value] of [["B"+p+"show1",true],["I"+p+"Seats47",3],["I"+p+"UID47",5],
                          ["I"+p+"surfx",21],["S"+p+"surfimg","new"],["F"+p+"surfalpha",77],
                          ["B"+p+"UILive",false]]){
    const old=bank[prop];bank[prop]=value;must(!io(1));bank[prop]=old;
}
must(io(4));audience[3]=true;must(!io(4));audience[3]=false;
const checkpoint={...bank};
live.clear();gv_window=0;gv_pages[3]=-1;
must(io(0));bank["B"+k+"UILive"]=bank["B"+p+"UILive"]=false;
const vacancy={...bank};
Object.assign(bank,checkpoint);
for (const missing of [k,p]){
    dropClaim=missing;
    must(io(1)&&!io(2));
    must(live.size===0&&images.length===0);
    gv_window=0;gv_pages[3]=-1;
}
dropClaim="";
for(let i=0;i<100;i++){
    Object.assign(bank,checkpoint);
    must(io(1)&&io(2));
    must(gv_window===gv_pages[3]&&live.size===1);
    images.push("panel");
    must(io(3)&&io(4));
    must(io(2)&&io(3)&&io(4));
    must(images.join(",")==="bg.dds,panel,top.dds");images.length=0;
    Object.assign(bank,vacancy);
    must(io(1)&&io(2)&&io(3)&&io(4));
    must(gv_window===0&&gv_pages[3]===-1&&live.size===0);
}
""")
print("PASS 100 cold loads, dual publication, missing zero, split presence, ordering and future retirement")

for old,new in (("gv_pages[3]=", "gv_pages[i]="),
                ("gv_pages[2]=", "gv_pages[3]="),
                ('"bg.dds"', "UserTexture()"),
                ("PlayerGroupAll(),0.0,12.0","PlayerGroupAll(),3.0,12.0"),
                ("gv_pages[3]=DialogLastCreated();","Wait(1.0,0);gv_pages[3]=DialogLastCreated();")):
    assert old in source
    assert "PanelShell50" not in compile_ui(source.replace(old,new))[2]
print("PASS ambiguous publishes, dynamic artwork, noninstant fades and suspension reject shell replay")

# Registered widgets generate their own ownership guards between shell phases.
_,mixed,mixed_report=compile_ui(source+"""
int gv_dialog; int gv_meter;
void Meter() {
    DialogCreate(480,240,c_anchorCenter,0,0,true);
    gv_dialog=DialogLastCreated();
    DialogControlCreate(gv_dialog,c_triggerControlTypeProgressBar);
    gv_meter=DialogControlLastCreated();
    libNtve_gf_SetDialogItemMinimumValue(gv_meter,0.0,PlayerGroupAll());
    libNtve_gf_SetDialogItemMaximumValue(gv_meter,100.0,PlayerGroupAll());
}
""")
assert "WidgetPreflight\tControl\tgv_meter" in mixed_report
assert "UMSP50_Shell"+binding_key("gv_window","Dialog")+"(3)" in mixed
verify_worker(mixed)
