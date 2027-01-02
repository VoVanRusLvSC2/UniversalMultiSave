from ums_scenario.fields import generate
from ums_scenario.frontend.recovery_ast import index
from ums_scenario.parser.lexer import tokens,pairs
from ums_scenario.verification.live_owners import verify_live_owners
source="""int gv_win;
int gv_pic;
int gv_text;
int gv_end;
void Build(int size){
    DialogCreate(200,20,c_anchorCenter,0,0,false);
    gv_win=DialogLastCreated();
    DialogSetVisible(gv_win,PlayerGroupAll(),true);
    if (size>0) {
    libNtve_gf_CreateDialogItemImage(DialogLastCreated(),size,15,c_anchorTopLeft,0,0,StringToText(""),"frame.dds",c_triggerImageTypeNormal,false,Color(100,100,100),c_triggerBlendModeNormal);
    gv_pic=DialogControlLastCreated();
    libNtve_gf_CreateDialogItemLabel(DialogLastCreated(),size,20,c_anchorCenter,0,0,StringToText("Shop"),Color(100,100,100),false,0.0);
    gv_text=DialogControlLastCreated();
    libNtve_gf_CreateDialogItemLabel(DialogLastCreated(),size,20,c_anchorCenter,0,0,StringToText("End"),Color(100,100,100),false,0.0);
    gv_end=DialogControlLastCreated();
    }
}"""
code,report=generate(source,[],[],expanded=True)

assert not index(code)["errors"]
assert report.count("Supported\tControl\t")==3, report

# The external call invalidates the static cursor for both the decoration
# codec and the builder codec. Neither report may overwrite the other.
guard_script,guard_rows=generate(source.replace("if (size>0)", "Foreign(); if (size>0)"),[],[],expanded=True)
assert guard_rows.count("CursorGuard49\t")==3
assert guard_rows.count("Partial\tControl\t")==3
assert guard_rows.count("Decoration49\t")==2
assert guard_rows.count("BuilderControl49\t")==1

# Only this startup trigger calls the builder. Work is synchronous but may
# generate unit events, which cannot enter the startup callback.
from ums_scenario.analysis.globals import ScriptState
state=ScriptState()
state.library_graph.providers["LibX"]="void Foreign(){UnitRemove(null);}"
state.library_graph["Foreign"]=("LibX",["UnitRemove"])
boot=source.replace("if (size>0)", "Foreign(); if (size>0)") + """
trigger gv_start;
bool Launch(bool c,bool r){Build(50);return true;}
void Init(){gv_start=TriggerCreate("Launch");TriggerAddEventMapInit(gv_start);}
"""
boot_script,boot_report=generate(boot,[],[],expanded=True,scripts=state)
assert boot_report.count("CursorOwner49\t")==3,boot_report
assert boot_report.count("Supported\tControl\t")==3
boot_tokens=list(tokens(boot+boot_script))
assert verify_live_owners(boot_tokens,pairs(boot_tokens),boot_report.splitlines())==3

guard_tokens=list(tokens(guard_script))
assert verify_live_owners(guard_tokens,pairs(guard_tokens),guard_rows.splitlines())==3
assert "BuilderControl49\tControl\tgv_end\tgv_win\tc_triggerControlTypeLabel\tRaw48" in report
assert "UMSF49_Built(k,gv_end,gv_win,c_triggerControlTypeLabel,false,true)" in code
escaped = source.replace("gv_end=DialogControlLastCreated();", "gv_end=DialogControlLastCreated(); External(gv_end);")
assert "Partial\tControl\tgv_end" in generate(escaped,[],[],expanded=True)[1]

def verify(script):
    stream=list(tokens(script))
    verify_live_owners(stream,pairs(stream),report.splitlines())

verify(code)
for old in ("UMSF49_Decoration(k,0,0,", "UMSF49_Decoration(k,gv_pic,"):
    try:
        verify(code.replace(old, "Bad(k,0,0,",1))
    except ValueError as error:
        assert "decoration" in str(error),error
    else:
        raise AssertionError("unverified guard")
for use in ("External(gv_pic);", "DialogControlDestroy(gv_pic);",
            "TriggerAddEventDialogControl(gt_test,c_playerAny,gv_pic,c_triggerControlEventTypeClick);",
            "External(DialogControlLastCreated());"):
    changed=source.replace("gv_pic=DialogControlLastCreated();","gv_pic=DialogControlLastCreated();"+use)
    assert "Supported\tControl\tgv_pic\t" not in generate(changed,[],[],expanded=True)[1]
print("PASS split image and caption contracts reject escapes, missing guards and direct events")

import quickjs
from widget_vm48 import install
from ums_scenario.templates import galaxy
vm=quickjs.Context()
install(vm,galaxy("Decoration49").replace("string issue;",'string issue="";'))
vm.eval("""
const c_maxPlayers=3,c_triggerControlTypeLabel=3,c_triggerControlTypeImage=2,c_triggerControlTypeCheckBox=4,c_playerTypeUser=1,c_playerStatusActive=1;
const bank=new Map(),table=new Map(),errors=[];
let parent,child,kind;
const UMS_LoadInt=k=>bank.get(k)||0, UMS_LoadBool=k=>!!bank.get(k);
const UMS_LoadString=k=>bank.get(k),UMS_LoadColor=UMS_LoadString;
const DialogControlGetType=id=>kind,DialogControlGetDialog=id=>id===child?parent:0;
const PlayerType=()=>1,PlayerStatus=()=>1,UMS_GetMappedPlayer=p=>3-p,IntToString=String;
const DataTableValueExists=(_,k)=>table.has(k),DataTableGetString=(_,k)=>table.get(k);
const DataTableGetInt=DataTableGetString,DataTableGetBool=DataTableGetString,DataTableGetColor=DataTableGetString;
const DataTableSetString=(_,k,v)=>errors.push(v);
const libA55E0401_gv_ums_src=0,libA55E0401_gv_ums_sec=0;
const UMSX_BankKeyExists=(a,b,k)=>bank.has(k.replace(/^(NameT|[SCIBF])/,""));
const DataTableGetFixed=DataTableGetString,UMS_LoadReal=UMS_LoadString;
for(kind of [2,3])for(let n=0;n<100;n++){
    bank.clear();table.clear();
    parent=n+10;child=n+200;
    bank.set("kRaw48",kind+2);bank.set("kSeats48",7);
    for(let p=1;p<=2;p++){
        const key="ku"+p,id="UMS.ui."+child+"."+(3-p);
        const row=kind===2?{Prop:7168,Image:p===1?"":"art",C:p,Prop1024:0,Prop2048:1,Prop4096:false}:{Prop:16|256|67108864|134217728,Prop16:"",Prop256:"style"+p,Prop67108864:true,Prop134217728:p/10};
        for(const [suffix,v] of Object.entries({Type:kind+1,Flags:10,HasW:true,HasImage:true,HasC:true,...row}))
            bank.set(key+suffix,v);
        for(const [suffix,v] of Object.entries(row))table.set(id+suffix,v);
    }
    const check=()=>UMSF49_Decoration("k",child,parent,kind,false);
    if(!UMSF49_Decoration("k",0,0,kind,true)||!check()||!check())throw Error(errors);
    if(kind===3)for(const prop of ["Prop256","Prop67108864","Prop134217728"]){
        const id="UMS.ui."+child+".1"+prop;
        const expected=table.get(id);
        table.set(id,false);
        if(check())throw Error("wrong "+prop);
        table.set(id,expected);
        bank.delete("ku2"+prop);
        if(UMSF49_Decoration("k",0,0,kind,true))throw Error("missing "+prop);
        bank.set("ku2"+prop,expected);
    }
    const suffix=kind===2?"Prop4096":"Prop16";
    table.delete("UMS.ui."+child+".1"+suffix);
    if(check())throw Error("missing journal");
    bank.delete("ku2"+suffix);
    if(UMSF49_Decoration("k",0,0,kind,true))throw Error("missing bank payload");
}
""")
print("PASS stock image and caption guards x100 each with remapped seats and damaged records")

# Execute generated dispatch and factories with an in-memory engine and codec.
from widget_vm48 import widget_vm
from ums_scenario.presentation import binding_key
vm=widget_vm("int umsl47DialogEpoch;\nbool UMSL47_DialogSurface")
from widget_vm48 import install_dialog_registry
install_dialog_registry(vm,builder=True)
install(vm,galaxy("GraphControl49").replace("string issue;",'string issue="";'))
for name in ("UMSX_UI"+binding_key("gv_win","Dialog"),"UMSF48_LiveOwner","UMSF48_SaveRaw",
             "UMSF48_CheckRaw","UMSF48_PrepareRaw","UMS_AutoSave","UMS_AutoPrepareFields",
             "UMS_AutoCheckFields","UMSF49_Decoration","UMSX_Prepare"):
    start=code.index(" "+name+"(")
    install(vm,code[code.rfind("\n",0,start)+1:code.index("\n}",start)+2].replace("string issue;",'string issue="";'))
vm.eval("""
let gv_win=0,gv_pic=0,gv_text=0,gv_end=0;
const kinds=new Map(),c_triggerControlTypeImage=2,c_triggerControlTypeCheckBox=4,c_triggerControlTypeLabel=3,c_triggerControlTypeProgressBar=9,c_maxPlayers=3;
const c_invalidDialogControlId=0,c_playerTypeUser=1,c_playerStatusActive=1;
const UMS_LoadString=k=>bank.get(k),UMS_LoadColor=UMS_LoadString;
const PlayerGroupAll=()=>0,PlayerStatus=()=>1,PlayerType=()=>1,UMS_GetMappedPlayer=p=>3-p;
const DialogControlGetType=id=>kinds.get(id),DataTableGetColor=(_,k)=>table.get(k);
const DataTableGetString=(_,k)=>table.get(k)||"";
function UMSX_DialogControlCreate(panel,type){let id=++seq;pictures.set(id,panel);kinds.set(id,type);return id}
function UMS_RegisterControl(key,id){UMSX_Key(key,0,id)}
function DialogSetVisible(){}
function UMSX_BeginLayout(){}
function UMSX_EndLayout(){}
function UMS_AutoRefresh(){}
function UMSX_CheckStock47(){}
function UMSX_StockPosition47(){}
function UMSX_StockLayout47(id,fixed){
 if(id!==gv_end || !fixed)throw Error("unexpected absolute layout");
}
function UMSX_CheckStockLayout47(key,id,fixed){
 if(id!==gv_end || !fixed)throw Error("unexpected absolute readback");
}
function UMSX_ControlPayload(k){return bank.has(k+"Prop16")}
function UMSX_FadePayload(k){return !bank.has(k+"F")}
function UMSX_Control(key,id,save){
 if(pictures.get(id)!==gv_win)throw Error("wrong owner");
 if(save)bank.set(key+"Seats48",7);
 const image=kinds.get(id)===2;
 for(let p=1;p<3;p++){
    let k=key+"u"+p,m="UMS.ui."+id+"."+(save?p:3-p);
    if(save){
        const row=image?{Prop:7168,HasImage:true,HasC:true,Prop1024:0,Prop2048:1,Prop4096:false,C:p}:{Prop:16};
        for(let [suffix,v] of Object.entries({...row,full:1,pos:"0 0 0 0",Flags:10,Type:kinds.get(id)+1,HasW:true}))bank.set(k+suffix,v);
        bank.set(k+(image?"Image":"Prop16"),table.get(m+(image?"Image":"Prop16")));
    }else{
        for(let suffix of (image?["Prop","Image","C","Prop1024","Prop2048","Prop4096"]:["Prop","Prop16"]))
            table.set(m+suffix,bank.get(k+suffix));
    }
 }
}
function mutate(v){
 for(let p=1;p<3;p++){
   table.set("UMS.ui."+gv_pic+"."+p+"Image",v+p);
   table.set("UMS.ui."+gv_end+"."+p+"Prop16",v+"end"+p);
   table.set("UMS.ui."+gv_text+"."+p+"Prop16",v+p);
 }
}
for(let n=0;n<100;n++){
 gv_win=DialogCreate();gv_pic=UMSX_DialogControlCreate(gv_win,2);gv_text=UMSX_DialogControlCreate(gv_win,3);
 gv_end=UMSX_DialogControlCreate(gv_win,3);
 mutate("A");UMS_AutoSave();captureWindows();mutate("B");
 DialogDestroy(gv_win);gv_win=gv_pic=gv_text=gv_end=0;
 if(!UMS_AutoCheckFields(false,true)||!UMSX_Prepare(false,true)||!UMSX_Prepare(false,true))throw Error(JSON.stringify(errors));
 if(pictures.size!==3||table.get("UMS.ui."+gv_end+".1Prop16")!=="Aend2"||table.get("UMS.ui."+gv_pic+".2Image")!=="A1"||
    table.get("UMS.ui."+gv_text+".1Prop16")!=="A2")throw Error("incorrect restore");
 mutate("B");
 if(table.get("UMS.ui."+gv_pic+".2Image")!=="B2")throw Error("repeated action");
 DialogDestroy(gv_win);
}
""")
print("PASS generated save, destructive mutation, double restore and repeated action x100")

# Checkbox evidence must not override an unresolved owner cursor.
from ums_scenario.verification.decorations import describe
rows=["CursorGuard49\tControl\tbox\tparent","Partial\tControl\tbox\tPending"]
describe(rows,{"box":"CheckBox"})
assert rows[1].startswith("Partial\tControl\tbox\t") and "cursor" in rows[1]

# Stable styles require an unconditional all-seat write. Animated text
# remains Partial until we can restore the displayed character position.
setter='libNtve_gf_SetDialogItemStyle(DialogControlLastCreated(),"Title",PlayerGroupAll());'
styled=source.replace("gv_text=DialogControlLastCreated();",setter+"gv_text=DialogControlLastCreated();")
for script,eligible in [(styled,True),(styled.replace("PlayerGroupAll());","PlayerGroupSingle(2));"),False)]:
    result=index(script)["widgets"]["decorations"]
    assert any(x[0]=="gv_text" for x in result)==eligible
animated=source.replace("false,0.0);","true,0.2);",1)
program,rows=generate(animated,[],[],expanded=True)
assert "Partial\tControl\tgv_text\tStock decoration" in rows and "Character position unavailable" in rows, rows
stream=list(tokens(program))
verify_live_owners(stream,pairs(stream),rows.splitlines())
print("PASS unconditional label style and explicit writeout limitation")
