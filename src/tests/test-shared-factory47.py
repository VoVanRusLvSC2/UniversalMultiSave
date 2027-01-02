"""Recreate group-wide UI references in constructor order across sessions."""
import re
import sys
from pathlib import Path
import quickjs

sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from check_compiled import verify_shared_ui, tokens, pairs
from ums_scenario.frontend.recovery_ast import index
from ums_scenario.fields import generate
def group(root,kind):
    return """
    group=PlayerGroupAll();
    seat=-1;
    while(true) {
        seat=PlayerGroupNextPlayer(group,seat);
        if(seat<0) { break; }
        %s[seat]=Dialog%sLastCreated();
    }
""" % (root,kind)


source = """int[17] gv_button;
int[17] gv_panel;
void Setup() {
    playergroup group;
    int seat;
    DialogCreate(500,400,c_anchorCenter,-10,0,true);
    DialogSetFullscreen(DialogLastCreated(),true);
    DialogSetVisible(DialogLastCreated(),PlayerGroupAll(),false);
""" + group("gv_panel","") + """
    DialogControlCreate(DialogLastCreated(),c_triggerControlTypeButton);
    DialogControlSetPosition(DialogControlLastCreated(),PlayerGroupAll(),c_anchorTop,5,0);
    DialogControlSetSize(DialogControlLastCreated(),PlayerGroupAll(),100,20);
    libNtve_gf_SetDialogItemText(DialogControlLastCreated(),StringExternal("Button/Text"),PlayerGroupAll());
""" + group("gv_button","Control") + """}
void Click() {
    DialogControlSetEnabled(gv_button[EventPlayer()],PlayerGroupSingle(EventPlayer()),false);
    DialogSetVisible(gv_panel[EventPlayer()],PlayerGroupAll(),false);
}"""


code, report = generate(source, (), (), expanded=True)
assert "Requires live handle." not in report and report.count("SharedFactory") == 2
assert "DialogLastCreated" not in code and "DialogControlLastCreated" not in code

# The factory template uses @create internally. It is also a legal string key.
literal_code, literal_report = generate(source.replace("Button/Text", "@create"), (), (), expanded=True)
assert literal_report.count("SharedFactory") == 2
assert 'StringExternal("@create")' in literal_code
assert not index(literal_code)["errors"]

for old, new in [
    ("-10,0,true", "GetX(),0,true"),
    ("DialogSetFullscreen", "Other"),
    ("DialogLastCreated(),true", "GetHandle(),true"),
    ("DialogCreate(", "Make("),
    ("group=PlayerGroupAll();", "Wait(0,0);group=PlayerGroupAll();"),
]:
    assert not index(source.replace(old, new))["sharedFactories"], old
for old,new in [
    ("DialogControlCreate(", "Wait(0,0);DialogControlCreate("),
    ("DialogControlCreate(DialogLastCreated()", "DialogControlCreate(1"),
    ("StringExternal(", "CustomText("),
    ("100,20", "gv_width,20"),
    ("DialogControlLastCreated();", "DialogLastCreated();")
]:
    assert len(index(source.replace(old,new))["sharedFactories"]) == 1, old
for name in ("c_anchorCenter", "PlayerGroupAll", "DialogCreate"):
    assert not index(source.replace("void Setup()",f"void Setup(int {name})"))["sharedFactories"]
assert not index(source+"void DialogCreate(){}")["sharedFactories"]
assert len(index(source+"void StringExternal(){}")["sharedFactories"]) == 1
print("PASS shared factory projection rejects dynamic arguments, wrong parents, waits and shadowing")


def packed(text):
    stream = list(tokens(text))
    return verify_shared_ui(stream, pairs(stream), report.splitlines())


assert packed(code) == 2
for old in ("DialogControlGetDialog(id)==owner","UMSF48_Owner","DialogControlGetDialog(id)!=owner", "UMSX_DialogControlCreate(", "id=DialogCreate(",
            "owner=gv_panel[slot]", "p=UMSF47_Shared"):
    try:
        packed(code.replace(old, "Bad"))
    except ValueError:
        continue
    raise AssertionError(old)
print("PASS packed shared family rejects missing constructors, parent scans, identity checks and binding")


def execute(text,extra="",setup="",clear=""):
    vm=quickjs.Context()
    block=text[:text.index("// Save map state after the unit index")]
    block=re.sub(r"int\[1\] (umsHost47\w+);",r"let \1=[0];",block)
    block=re.sub(r"(?m)^(void|int|bool|string) (UMS\w+)\(",r"function \2(",block)
    block=re.sub(r"\b(int|bool|string) (?=\w+[,)]|\w+, )","",block)
    block=re.sub(r"\bstring (\w+);",r'let \1="";',block)
    block=re.sub(r"\b(int|bool|string) ","let ",block)
    vm.eval("""
        let gv_panel=Array(17).fill(-1),gv_button=Array(17).fill(-1);
        let bank={},errors=[],creates=[],effects=[],parents={},next=30,fail='';
        const c_invalidDialogId=-1,c_invalidDialogControlId=-1,c_anchorCenter=1,c_anchorTop=2,c_triggerControlTypeButton=3;
        function DialogCreate(){creates.push('panel');return fail==='panel'?0:next++;}
        function UMSX_DialogControlCreate(owner,kind){
            creates.push('button');if(fail==='button')return 0;
            parents[next]=fail==='parent'?owner+10:owner;return next++;
        }
        function DialogControlGetDialog(id){return parents[id];}
        function DialogSetFullscreen(id){effects.push(id);}
        function DialogSetVisible(id){effects.push(id);}
        function UMSX_DialogControlSetPosition(id){effects.push(id);}
        function UMSX_DialogControlSetSize(id){effects.push(id);}
        function UMSX_libNtve_gf_SetDialogItemText(id){effects.push(id);}
        function PlayerGroupAll(){return 1;}
        function StringExternal(x){return x;}
        function UMS_SaveInt(k,v){bank[k]=v;}
        function UMS_SaveBool(k,v){bank[k]=v;}
        function UMS_LoadBool(k){return !!bank[k];}
        let layout="1 absolute";
        const StringLength=s=>s.length, StringSub=(s,a,b)=>s.slice(a-1,b);
        const StringFind=(s,v)=>s.indexOf(v)+1;
        const StringWord=(s,i)=>s.split(" ")[i-1]||"",IntToString=String,StringToInt=Number;
        const libA55E0401_gv_ums_src=1,libA55E0401_gv_ums_sec="test";
        const UMSX_BankKeyExists=(src,sec,k)=>src===1 && sec==="test" &&
            (k in bank || k.startsWith("NameUIdialog_") || k.startsWith("imgdialog_"));
        const DialogGetImage=()=>"",DialogGetTransparency=()=>0,StringToFixed=Number;
        const libA55E0401_gf_GuiGet=k=>k.startsWith("imgdialog_") ? "" : k.startsWith("layoutdialog_") ? layout :
            "0 1 500 400 1 -10 0 0 1 0 0 0 0 1";
        const DialogIsFullscreen=()=>true, DialogIsEnabled=()=>true,DialogIsImageVisible=()=>true;
        const DialogGetRenderPriority=()=>0, DialogGetChannel=()=>0,DialogIsOffscreen=()=>false;
        const DialogIsModal=()=>true,UMSX_OverlayIndex=()=>1,c_maxPlayers=5;
        const UMS_GetMappedPlayer=p=>5-p,PlayerType=()=>1,PlayerStatus=()=>1;
        const c_playerTypeUser=1,c_playerStatusActive=1,UMSX_WindowVisibility=()=>false;
        function UMS_SaveString(k,v){bank[k]=v;}
        function UMS_LoadInt(k){return bank[k]||0;}
        function UMS_LoadString(k){return bank[k]||"";}
        const layoutData={},c_triggerControlTypeCheckBox=4,c_triggerControlTypeLabel=5;
        globalThis.c_triggerControlTypeListBox=51; globalThis.c_triggerControlTypePulldown=52;
        const UMSX_StandardControl=()=>true, DialogControlIsFullDialog=()=>false;
        const DialogControlGetWidth=()=>100,DialogControlGetHeight=()=>20;
        const UMSX_LayoutKey=(id,p)=>"Layout."+id+"."+p;
        const DialogControlGetRelativeControl=()=>0, DialogControlGetAnchor=()=>2;
        const DialogControlGetOffsetX=()=>5,DialogControlGetOffsetY=()=>0;
        const UMSX_LayoutParent=(key,id)=>layoutData[key+"P"]=id;
        function DataTableValueExists(_,k){return k in layoutData;}
        const DataTableSetInt=(_,k,v)=>layoutData[k]=v,DataTableSetBool=DataTableSetInt;
        function DataTableSetString(_,k,msg){
            if(k.startsWith("Layout."))layoutData[k]=msg;
            else errors.push([k,msg]);
        }
        const UMSX_FadePayload=()=>true,UMSX_ControlPayload=()=>true;
        function UMSX_Control(k,p,save){
            if(!save){effects.push(p);return;}
            if(p<=0)return;
            bank[k+"Seats48"]=31;
            for(let seat=1;seat<5;seat++){
                const rec=k+"u"+seat;
                bank[rec+"Type"]=4;bank[rec+"Prop"]=16;bank[rec+"Flags"]=10;
                bank[rec+"full"]=1;bank[rec+"HasW"]=true;
                bank[rec+"pos"]=layoutData[UMSX_LayoutKey(p,seat)];
            }
        }
    """+extra+block)
    vm.eval("""
        gv_panel[2]=gv_panel[4]=11;gv_button[1]=gv_button[6]=12;parents[12]=11;
        """+setup+"""
        UMS_AutoSave();gv_panel.fill(-1);gv_button.fill(-1);
        """+clear+"""
        if(!UMS_AutoCheckFields(false,true))throw Error("preflight failed "+JSON.stringify(errors));
    """)
    return vm


# Retirement runs after every child rebind.
closed="trigger gt_make;\n"+source.replace("void Setup()", "bool Make(bool cond,bool run)").replace("}\nvoid Click", "    DialogCreate(1,1,c_anchorCenter,0,0,false);\n    return true;\n}\nvoid Click")+"""
void Register(){gt_make=TriggerCreate("Make");TriggerAddEventMapInit(gt_make);}
void InitMap(){Register();}
"""

closed_code,closed_report=generate(closed,(),(),expanded=True)
assert "SharedRetire49" in closed_report,closed_report
terminal=closed.replace("DialogCreate(1,1,c_anchorCenter,0,0,false);","")
terminal_code,terminal_report=generate(terminal,(),(),expanded=True)
assert "SharedRetire49" in terminal_report,terminal_report
stream=list(tokens(terminal_code))
assert verify_shared_ui(stream,pairs(stream),terminal_report.splitlines())==2
for consumer in ("int Leak(){return DialogLastCreated();}",
                 "int Leak(){return DialogControlLastCreated();}",
                 "int Leak(){if(true){DialogCreate(1,1,c_anchorCenter,0,0,false);}return DialogLastCreated();}"):
    assert "SharedRetire49" not in generate(terminal+consumer,(),(),expanded=True)[1]
for extra in ("Wait(1,c_timeGame);","DialogControlCreate(DialogLastCreated(),c_triggerControlTypeButton);"):
    assert "SharedRetire49" not in generate(terminal.replace("return true;",extra+" return true;"),(),(),expanded=True)[1]

def audit_family(script):
    stream=list(tokens(script))
    return verify_shared_ui(stream,pairs(stream),closed_report.splitlines())
assert audit_family(closed_code)==2
mapped=closed_code.replace("DataTableSetString(true,channel,","DataTableSetString(true,UMSX_TableKey(channel),")
assert mapped!=closed_code and audit_family(mapped)==2
try:
    audit_family(mapped.replace("UMSX_TableKey(channel)","UMSX_TableKey(other)"))
except ValueError:
    pass
else:
    raise AssertionError("altered error channel")
wrong_listener=closed_report.replace("\tMake\t1","\tOther\t1")
assert wrong_listener!=closed_report
try:
    seq=list(tokens(closed_code))
    verify_shared_ui(seq,pairs(seq),wrong_listener.splitlines())
except ValueError as exc:
    assert "Incomplete shared window family" in str(exc)
else:
    raise AssertionError("mismatched startup callback")
for clause in ("UMSX_DialogDestroy(umsFuture", "Zero49", "(3,p,mask)", "gv_panel[slot]=value"):
    changed=closed_code.replace(clause,"Bad")
    assert changed!=closed_code
    try:
        audit_family(changed)
    except ValueError:
        pass
    else:
        raise AssertionError(clause)
for change in ("Other(DialogLastCreated());", "Wait(0,c_timeGame);"):
    unsafe=closed.replace("DialogCreate(1,1",change+" DialogCreate(1,1")
    assert "SharedRetire49" not in generate(unsafe,(),(),expanded=True)[1]

family=execute(closed_code,extra="""
    const gt_make=1,TriggerGetFunction=()=>"Make";
    let removed=[],released=[];
    function UMS_RegisterControl(k,id){if(id!==0)throw Error("unexpected control");}
    function DialogControlDestroy(id){if(id!==12)throw Error("wrong child");released.push(id);}
    function DataTableValueExists(){return false;}
    function DataTableValueRemove(){}
    function DialogControlSetVisible(id,players,shown){if(shown)throw Error(id);}
    function UMS_RegisterDialog(k,id){if(id!==0)throw Error("unexpected register");}
    function UMSX_DialogDestroy(id){
        if(gv_button.includes(12)||gv_panel.includes(id))throw Error("still referenced");
        removed.push(id);
    }
""",setup="gv_panel.fill(0);gv_button.fill(-1);")
family.eval("""
for(let i=0;i<100;i++){
    gv_panel[1]=gv_panel[3]=11;gv_button[1]=12;
    if(!UMS_AutoCheckFields(false,true))throw Error("preflight");
    UMS_AutoPrepareFields();UMS_AutoRestore();
    UMS_AutoPrepareFields();UMS_AutoRestore();
    if(released.length!==i+1||removed.length!==i+1||gv_panel.some(v=>v!==0)||errors.length)throw Error("bad retirement");
}
""")
print("PASS shared startup retirement, double load x100, alias vacancy and guarded release order")

vm=execute(code,setup="gv_panel[0]=0;")
vm.eval("""
for(let i=0;i<100;i++){
    UMS_AutoPrepareFields();
    UMS_AutoRestore();
    if(gv_panel[0]!==0||gv_panel[3]!==-1)throw Error("lost vacancy");
}
let empty=Object.keys(bank).find(k=>k.endsWith("Zero49"));
let original=bank[empty];
for(let value of [0,5,131073]){
    bank[empty]=value;
    if(UMS_AutoCheckFields(false,true)||errors.pop()[0]!=="UMS.Block")throw Error("bad vacancy");
}
bank[empty]=original;
layout="1 unknown";
if(UMS_AutoCheckFields(false,true)||errors.pop()[0]!=="UMS.Block")throw Error("bad layout");
layout="0 absolute";
UMS_AutoRestore();
if(!errors.pop()[1].includes("fullscreen"))throw Error("bad fullscreen");
layout="1 absolute";
""")
assert vm.eval("creates.join()==='panel,button' && !errors.length && effects.length===105")
assert vm.eval("gv_panel[2]===30 && gv_panel[4]===30 && gv_button[1]===31 && gv_button[6]===31")
vm.eval("gv_button.fill(-1);UMS_AutoPrepareFields()")
assert vm.eval("gv_button[1]===32 && parents[32]===30 && creates.length===3")
vm.eval("parents[32]=11;effects=[];")
assert not vm.eval("UMS_AutoCheckFields(false,true)")
assert vm.eval("effects.length===0 && creates.length===3 && errors.pop()[0]==='UMS.Block'")
vm.eval("UMS_AutoSave()")
assert vm.eval("errors.pop()[1].includes('owner mismatch')")
vm.eval("UMS_AutoPrepareFields()")
assert vm.eval("errors.length===1 && effects.length===0")
for fail in ("panel","button","parent"):
    vm=execute(code)
    vm.eval(f"fail='{fail}';UMS_AutoPrepareFields()")
    assert vm.eval("errors.length===1 && effects.every(x=>x===30) && gv_button[1]===-1")
    if fail=="panel":
        assert vm.eval("creates.length===1 && effects.length===0")
vm=execute(code)
vm.eval("bank[Object.keys(bank).find(k=>bank[k]===21)]=1")
assert not vm.eval("UMS_AutoCheckFields(false,true)")
print("PASS fresh shared family x100, child replacement, orphan preflight and failed or wrong-parent construction")

tail = "DialogSetVisible(DialogLastCreated(),PlayerGroupSingle(seat),false);"
decor = 'libNtve_gf_CreateDialogItemLabel(DialogLastCreated(),90,50,c_anchorTop,0,0,StringExternal("Static"),ColorWithAlpha(0,0,0,0),false,2.0);'
layout = source.replace("gv_panel[seat]=DialogLastCreated();", "gv_panel[seat]=DialogLastCreated();"+tail)
layout = layout.replace("DialogControlCreate(",decor+"\n"+decor+"\nDialogControlCreate(")
layout = layout.replace("c_triggerControlTypeButton","c_triggerControlTypePulldown")
layout = layout.replace("gv_button[seat]=DialogControlLastCreated();\n    }", """gv_button[seat]=DialogControlLastCreated();
    }
    DialogControlAddItem(DialogControlLastCreated(),PlayerGroupAll(),StringExternal("First"));
    DialogControlSelectItem(DialogControlLastCreated(),PlayerGroupAll(),1);
    DialogControlAddItem(DialogControlLastCreated(),PlayerGroupAll(),StringExternal("Second"));
    libNtve_gf_SetDialogItemStyle(DialogControlLastCreated(),"Style",PlayerGroupAll());
    libNtve_gf_SetDialogItemColor(DialogControlLastCreated(),Color(0,20,30),PlayerGroupAll());
    libNtve_gf_SetDialogItemTooltip(DialogControlLastCreated(),StringExternal("Tip"),PlayerGroupAll());
""")

code, report = generate(layout, (), (), expanded=True)
assert "SharedLabels\tControl\tgv_button[i0]\t2" in report
assert packed(code) == 2
for old in ("UMSF47_Labels", "umsSharedNew47=p;", "UMSX_libNtve_gf_CreateDialogItemLabel"):
    try:
        packed(code.replace(old, "Bad"))
    except ValueError:
        continue
    raise AssertionError(old)
for bad in (tail.replace("seat","2"),tail.replace("false","GetVisible()"),tail+"Wait(0,0);",tail.replace("DialogLastCreated()","1")):
    assert "gv_panel" not in dict(index(layout.replace(tail,bad))["sharedUI"])
assert "gv_button" not in dict(index(layout.replace('StringExternal("Static")','Caption()'))["sharedFactories"])
extra="""
    const c_triggerControlTypePulldown=8;
    let items=[],labels=[],selected=[],style=[];
    function ColorWithAlpha(){return 0;}
    function Color(){return 0;}
    function UMSX_libNtve_gf_CreateDialogItemLabel(parent){
        labels.push(parent);parents[next]=parent;return next++;
    }
    function UMSX_DialogControlAddItem(id,pg,v){items.push(v);}
    function DialogControlSelectItem(id,pg,i){selected.push([items.length,i]);}
    function UMSX_libNtve_gf_SetDialogItemStyle(id,v){style.push(v);}
    function UMSX_libNtve_gf_SetDialogItemColor(id,v){style.push(v);}
    function UMSX_libNtve_gf_SetDialogItemTooltip(id,v){style.push(v);}
"""
vm=execute(code,extra)
vm.eval("for(let i=0;i<100;i++){UMS_AutoPrepareFields();}")
assert vm.eval("!errors.length && labels.join()==='30,30' && gv_button[1]===33")
assert vm.eval("items.join()==='First,Second' && selected.join()==='1,1' && style.join()==='Style,0,Tip'")
vm.eval("gv_button.fill(-1);UMS_AutoPrepareFields();")
assert vm.eval("labels.length===2 && items.length===4 && gv_button[1]===34")
vm=execute(code,extra)
vm.eval("UMSX_libNtve_gf_CreateDialogItemLabel=()=>0;UMS_AutoPrepareFields();")
assert vm.eval("errors.length===1 && creates.join()==='panel' && !items.length")
print("PASS shared visibility, static labels in draw order, list population, styles and fresh-child retry x100")

anon = source.replace(group("gv_panel",""),"").replace("int[17] gv_panel;", "int gv_side;")
anon = anon.split("void Click")[0].rstrip()[:-1]+"""
    DialogControlCreate(DialogLastCreated(),c_triggerControlTypeButton);
    gv_side=DialogControlLastCreated();
}
void Use() { DialogControlSetVisible(gv_side,PlayerGroupAll(),true); }
"""
code,report=generate(anon,(),(),expanded=True)
assert report.count("SharedFactory")==3,report
assert packed(code)==3
for change in ("candidate!=owner", "UMSF47_Probe", "DialogControlGetDialog(gv_side)"):
    try:
        packed(code.replace(change,"Bad"))
    except ValueError:
        continue
    raise AssertionError(change)
extra="let gv_side=-1; function DialogControlSetVisible(id){effects.push(id);}"
vm=execute(code,extra,"parents[12]=parents[13]=11;gv_side=13;","gv_side=-1;")
vm.eval("for(let i=0;i<100;i++)UMS_AutoPrepareFields();")
assert vm.eval("creates.join()==='panel,button,button' && gv_side===32 && !errors.length")
vm.eval("parents[32]=55;")
assert not vm.eval("UMS_AutoCheckFields(false,true)")
vm=execute(code,extra,"gv_button.fill(-1);")
vm.eval("UMS_AutoPrepareFields();")
assert vm.eval("!creates.length && !errors.length")
vm.eval("gv_side=15;parents[15]=11;UMS_AutoPrepareFields();")
assert vm.eval("gv_side===-1 && !creates.length && !errors.length")
from ums_scenario.presentation import binding_key
host=next(line.split("\t")[2] for line in report.splitlines() if line.endswith("\tDerived parent"))
vm.eval(f'bank["{binding_key(host,"Dialog")}Slots47"]=2;')
assert not vm.eval("UMS_AutoCheckFields(false,true)") and vm.eval("!creates.length")
assert not index(anon.replace("gv_side=DialogControlLastCreated();", "gv_side=Dynamic();"))["sharedFactories"]
assert not index(anon.replace("gv_side=DialogControlLastCreated();", ""))["sharedFactories"]
print("PASS anonymous window absent, later created, mixed child ownership and one reconstruction x100")

named = "int gv_window;\ntext gv_message;\n"+anon.replace(
    "DialogSetFullscreen(", "gv_window=DialogLastCreated(); DialogSetFullscreen(")
named = named.replace("DialogControlCreate(DialogLastCreated(),c_triggerControlTypeButton);\n    gv_side",
                      decor.replace('StringExternal("Static")','gv_message')+"\n    gv_side")
code,report=generate(named,(),(),expanded=True)
assert "SharedCaption" in report and "gv_message" not in code.split("bool UMSF47_Caption")[0].split("int UMSF47_Shared")[-1], report
assert packed(code)==3

for change in ("Prop16", "UMSX_BankKeyExists", "return found;", "StringToText(\"\")"):
    try:
        packed(code.replace(change,"Bad"))
    except ValueError:
        continue
    raise AssertionError(change)
caption_key=binding_key("gv_side","Control")
vm=execute(code,extra+"""
    let gv_message="future",gv_window=11;

    function UMS_SaveText(key,value){bank["NameT"+key]=value;}
    function StringToText(value){return value;}
    function ColorWithAlpha(){return 0;}
    function UMSX_libNtve_gf_CreateDialogItemLabel(owner,w,h,a,x,y,text){
        if(text!=="")throw Error("re-evaluated label");
        return UMSX_DialogControlCreate(owner,0);
    }
    let labels={};
    function UMSX_Control(key,id,save){
        if(key!=='"""+caption_key+"""')return;
        for(let i=1;i<=2;i++){
            let r=key+'u'+i;
            if(save){
                bank[r+'Type']=3;bank[r+'Prop']=16;
                UMS_SaveText(r+'Prop16',i===1?'':'before');
            }else labels[i]=bank['NameT'+r+'Prop16'];
        }
    }
""","gv_side=13;parents[12]=parents[13]=11;","gv_side=gv_window=-1;")
vm.eval("for(let i=0;i<100;i++)UMS_AutoPrepareFields();")
assert vm.eval("gv_window===30 && gv_side===32 && creates.length===3 && !errors.length")
assert vm.eval("labels[1]==='' && labels[2]==='before'")
vm.eval(f"delete bank['NameT{caption_key}u1Prop16'];")
assert not vm.eval("UMS_AutoCheckFields(false,true)")
vm.eval(f"bank['NameT{caption_key}u1Prop16']='';bank['{caption_key}u2Prop']=0;")
assert not vm.eval("UMS_AutoCheckFields(false,true)")
assert not index(named.replace(",gv_message,",",ReadMessage(),"))["sharedFactories"]
print("PASS named window with shared and scalar controls, journal captions by seat, missing text and missing bit")
