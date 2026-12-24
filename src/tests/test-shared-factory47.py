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
    block=re.sub(r"(?m)^(void|int|bool) (UMS\w+)\(",r"function \2(",block)
    block=re.sub(r"\b(int|bool|string) (?=\w+[,)]|\w+, )","",block)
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
        function UMS_SaveString(k,v){bank[k]=v;}
        function UMS_LoadInt(k){return bank[k]||0;}
        function UMS_LoadString(k){return bank[k]||"";}
        function DataTableSetString(_,k,msg){errors.push([k,msg]);}
        function UMSX_Control(k,p,save){if(!save)effects.push(p);}
    """+extra+block)
    vm.eval("""
        gv_panel[2]=gv_panel[4]=11;gv_button[1]=gv_button[6]=12;parents[12]=11;
        """+setup+"""
        UMS_AutoSave();gv_panel.fill(-1);gv_button.fill(-1);
        """+clear+"""
        if(!UMS_AutoCheckFields(false,true))throw Error("preflight failed");
    """)
    return vm


vm=execute(code)
vm.eval("for(let i=0;i<100;i++){UMS_AutoPrepareFields();}")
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
    let gv_message="future",gv_window=11,libA55E0401_gv_ums_src=0,libA55E0401_gv_ums_sec=0;
    const c_maxPlayers=5,IntToString=String;
    function UMS_SaveText(key,value){bank["NameT"+key]=value;}
    function UMSX_BankKeyExists(b,s,key){return key in bank;}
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
