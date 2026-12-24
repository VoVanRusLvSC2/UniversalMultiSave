"""Replay the compiled singleton-label restore with a simulated SC2 control journal."""
from pathlib import Path
import json
import re
import sys
import quickjs

if __package__:
    from .check_preset_layout import function
else:
    from check_preset_layout import function
from ums_scenario.presentation import binding_key


def exercise(source, row, cycles=100):
    _, child, owner, _ = row.split("\t")
    key = binding_key(child, "Control")
    parent = binding_key(owner, "Dialog")
    for path in (child, owner):
        if not re.fullmatch(r"[a-zA-Z_]\w*(?:\.[a-zA-Z_]\w*)*",path):
            raise ValueError("Expected scalar references")
    start = source.index("UMSL47_LabelReset(k,"+child+")")
    start = source.rindex("if (UMSL47_Owns(k,true,", 0, start)
    end = source.index("\n}", source.index('"Invalid widget presence "', start))+2
    recipe = source[start:end]
    ctor = function(source, "UMSX_Scalar"+key)
    for path, replacement in ((child, "control"), (owner, "panel")):
        recipe = recipe.replace(path, replacement)
        ctor = ctor.replace(path, replacement)
    helpers = "\n".join(function(source, "UMSL47_Label"+n) for n in ("Record","Reset","Applied"))
    ctx = quickjs.Context()
    ctx.set_memory_limit(32*1024*1024)
    ctx.set_time_limit(5)
    ctx.eval("const styleOnCreate="+json.dumps("libNtve_gf_SetDialogItemStyle(" in ctor)+";")
    ctx.eval("const k="+json.dumps(key)+",owner="+json.dumps(parent)+",cycles="+str(int(cycles))+";")
    ctx.eval("""
const c_maxPlayers=4, c_playerTypeUser=1, c_playerStatusActive=1, c_triggerControlTypeLabel=3;
const libA55E0401_gv_ums_src=0,libA55E0401_gv_ums_sec=0;
const panel=12345,c_anchorTop=1,c_anchorCenter=2,c_anchorTopLeft=3,c_anchorTopRight=4;
const IntToString=String, StringToText=String, ColorWithAlpha=()=>0, PlayerGroupAll=()=>7;
let bank={}, db={}, control=0, next=100, owned=0, borrowed=false, dead=[], wrong=false;
function must(v,what){if(!v)throw Error(what);}
function PlayerType(q){return 1;}
function PlayerStatus(q){return 1;}
function UMS_GetMappedPlayer(p){return [0,2,1,3][p];}
function UMS_LoadInt(key){return bank[key]||0;}
function UMS_LoadBool(key){return !!bank[key];}
function UMS_LoadString(key){return bank['S'+key];}
function UMS_LoadColor(key){return bank['C'+key];}
function UMSX_BankKeyExists(_,s,key){return key in bank;}
function DataTableSetString(_,m,x){db[m]=x;}
function DataTableValueExists(_,m){return m in db;}
function DataTableGetInt(_,m){return db[m]||0;}
function DataTableGetString(_,m){return db[m]??"";}
const DataTableGetColor=DataTableGetInt;
function UMSL47_Owns(key,c,id){return c?key===k && id>0 && id===owned:key===owner && id===panel && !borrowed;}
function UMSL47_ChildLive(id,d){return id===owned && d===panel;}
function UMSL47_ImageLive(id){return id>0 && id===owned;}
function UMSL47_DialogLive(id){return id===panel;}
function DialogControlGetType(id){return wrong?7:3;}
function UMSL47_ForgetControl(id){must(id===owned,'forget foreign control');}
function UMSL47_DialogControlDestroy(id){must(id===owned,'destroy foreign control');dead.push(id);owned=0;}
function UMSL47_Claim(key,c,id){must(c && key===k && id===next,'wrong claim');owned=id;return id;}
function libNtve_gf_CreateDialogItemLabel(d){must(d===panel,'wrong parent');return ++next;}
function libNtve_gf_SetDialogItemStyle(id,style){for(let q=1;q<=3;q++)styleSet(id,q,style);}
const UMSX_libNtve_gf_CreateDialogItemLabel=libNtve_gf_CreateDialogItemLabel;
const UMSX_libNtve_gf_SetDialogItemStyle=libNtve_gf_SetDialogItemStyle;
const DialogControlLastCreated=()=>next,UMSL47_DialogControlLastCreated=DialogControlLastCreated;
function prefix(id,q){return "UMS.ui."+id+"."+q;}
function styleSet(id,q,s){let m=prefix(id,q);db[m+'Prop']|=256;db[m+'Prop256']=s;}
function UMSL47_Widget(key,id,c,save){
    must(key===k && id===owned && c && !save,'wrong widget');
    for(let p=1;p<=3;p++){
        let q=UMS_GetMappedPlayer(p),m=prefix(id,q),r=k+"u"+p;
        db[m+"Prop"]|=16;
        db[m+"Prop16"]=bank["NameT"+r+"Prop16"];
        if(bank[r+"Prop"]&256)styleSet(id,q,UMS_LoadString(r+"Prop256"));
        if(bank[r+"HasC"])db[m+"C"]=UMS_LoadColor(r+"C");
    }
}
"""+helpers+"\n"+ctor+"\nfunction rollback(){"+recipe+"}\n"
             +"function before(){"+recipe[recipe.index('if (UMS_LoadInt(k+"Slot47")'): ]+"}")
    ctx.eval("""
bank[owner+'UILive']=bank[k+'UILive']=true;
bank[owner+'Slot47']=bank[k+'Slot47']=2;
bank[owner+'Seats47']=15;
for(let p=1;p<=3;p++){
    let r=k+'u'+p;
    bank[r+'Type']=4;bank[r+'Prop']=272;
    bank['NameT'+r+'Prop16']=p===3?'':'time'+p;
    bank['S'+r+'Prop256']=p===2?'':'Bold'+p;
}
let a=k+'u1',b=k+'u2';
bank[b+'HasC']=true;bank['C'+b+'C']=0;
must(UMSL47_LabelRecord(k,owner),'valid record');
for(let name of ['NameT'+a+'Prop16','S'+b+'Prop256','C'+b+'C',a+'Type',owner+'UILive']){
    let value=bank[name];delete bank[name];must(!UMSL47_LabelRecord(k,owner),'missing '+name);bank[name]=value;
}
rollback();db[prefix(control,2)+'C']=99;
before();must(db['UMS.VerifyError'].includes('color presence'),'missed legacy drift');
delete db['UMS.VerifyError'];
for(let n=0;n<cycles;n++){
    let old=control;
    db[prefix(old,2)+'C']=77;
    styleSet(old,2,'Large');
    rollback();
    must(control!==old && dead.at(-1)===old,'override not cleared');
    must(!(prefix(control,2)+'C' in db) && db[prefix(control,1)+'C']===0,'tint');
    must(db[prefix(control,2)+'Prop256']==='Bold1' && db[prefix(control,1)+'Prop256']==='','style');
    must(db[prefix(control,2)+'Prop16']==='time1' && db[prefix(control,3)+'Prop16']==='','text');
    old=control;rollback();must(control===old,'unnecessary recreation');
    bank[a+'HasC']=true;bank['C'+a+'C']=31;rollback();
    must(control===old && db[prefix(control,2)+'C']===31,'explicit tint');
    delete bank[a+'HasC'];delete bank['C'+a+'C'];
    must(!db['UMS.VerifyError'],db['UMS.VerifyError']);
}
if(!styleOnCreate){
    // No tint changes. Clear only a style introduced after the snapshot.
    const styled=control;
    delete db[prefix(styled,2)+'C'];
    bank[a+'Prop']=16;delete bank['S'+a+'Prop256'];
    must(UMSL47_LabelRecord(k,owner),'implicit style');
    rollback();
    must(control!==styled && !(prefix(control,2)+'Prop256' in db),'style-only rollback');
}
const old=control,count=dead.length;
borrowed=true;rollback();borrowed=false;
must(control===old && dead.length===count && !!db['UMS.VerifyError'],'owner');
delete db['UMS.VerifyError'];wrong=true;rollback();wrong=false;
must(control===old && dead.length===count && !!db['UMS.VerifyError'],'type');
delete db['UMS.VerifyError'];
bank[k+'Slot47']=1;bank[k+'UILive']=false;
must(UMSL47_LabelRecord(k,owner),'absent record');
rollback();rollback();must(!control && dead.length===count+1,'future control');
bank[k+'Slot47']=2;bank[k+'UILive']=true;db={};rollback();
must(control>old && !db['UMS.VerifyError'],'fresh session');
""")
    return cycles


if __name__=="__main__":
    import mpyq
    archive=mpyq.MPQArchive(sys.argv[1])
    script=archive.read_file("MapScript.galaxy").decode("utf-8-sig")
    labels=[r for r in Path(sys.argv[2]).read_text("utf-8-sig").splitlines() if r.startswith("InheritedLabel\t")]
    if not labels:
        raise ValueError("No singleton labels in report")
    for row in labels:
        print(row.split("\t")[1],exercise(script,row))
