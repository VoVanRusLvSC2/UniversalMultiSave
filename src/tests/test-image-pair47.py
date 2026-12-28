"""Projected image pairs retire together and use the exact slot on reconstruction."""
from pathlib import Path
import sys
import quickjs

from ums_scenario.analysis.ui_factory import image_builders
from ums_scenario.fields import generate
from ums_scenario.frontend.recovery_ast import index
from ums_scenario.presentation import binding_key
from ums_scenario.templates import galaxy
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from check_preset_layout import function

source="""struct Window { int panel; int art; };
Window[3] gv_windows;
void InitGlobals() {
    int i;
    for (i=0;i<3;i+=1) {
        gv_windows[i].panel=c_invalidDialogId;
        gv_windows[i].art=c_invalidDialogControlId;
    }
}
void Build(string path, int width) {
    DialogCreate(750, 250, c_anchorCenter, 0, 0, true);
    DialogSetVisible(DialogLastCreated(),PlayerGroupAll(),true);
    DialogSetImageVisible(DialogLastCreated(),false);
    libNtve_gf_CreateDialogItemImage(DialogLastCreated(),width,100,c_anchorTop,30,20,StringToText(""),path,c_triggerImageTypeNormal,false,Color(100.0,100.0,100.0),c_triggerBlendModeAdd);
}
void Open(int slot) {
    Build("timer.dds",350);
    gv_windows[slot].panel=DialogLastCreated();
    gv_windows[slot].art=DialogControlLastCreated();
    DialogControlSetVisible(gv_windows[slot].art,PlayerGroupAll(),true);
    Reward();
}
"""
parent="gv_windows[i0].panel"
child="gv_windows[i0].art"
pairs={}
image_builders(source,pairs)
assert pairs=={parent:child}
retained=galaxy("RetainDialogControl")+source.replace("Reward();","UMSL47_HideDialogControl(gv_windows[slot].art);")
owned={}
image_builders(retained,owned)
assert owned==pairs
scalar=source.replace("Window[3] gv_windows;", "Window gv_windows;").replace("gv_windows[i]","gv_windows").replace("gv_windows[slot]","gv_windows")
scalars={}
image_builders(scalar,scalars)
assert scalars=={"gv_windows.panel":"gv_windows.art"}
from ums_scenario.compiler.image_pairs import bind
rows=[(parent,"Dialog",[("i0","3")]),(child,"Control",[("i0","3")])]
assert not bind(pairs,rows,set(),{"gv_windows"},[],[])
assert not bind(pairs,rows,{child},set(),[],[])
assert not bind(pairs,rows[:-1],set(),set(),[],[])
assert not bind(pairs,rows[:1]+[(child,"Control",[("i0","2")])],set(),set(),[],[])
fake="/*"+galaxy("RetainDialogControl")+"*/\n"+retained.replace("DialogControlSetVisible(handleId,PlayerGroupAll(),false);","Store(handleId);")
unsafe={}
image_builders(fake,unsafe)
assert not unsafe
for bad in (
    "Use(gv_windows[slot].art);",
    "Use(gv_windows[slot]);",
    "DialogControlCreate(gv_windows[slot].panel,c_triggerControlTypeImage);",
    "DialogControlDestroy(gv_windows[slot].art);",
    "DialogDestroyAll();",
    "gv_windows[slot].art=77;",
    "Observe(DialogControlLastCreated());",
    "UMSL47_HideDialogControl(gv_windows[slot].art);",
):
    found={}
    image_builders(source.replace("Reward();",bad),found)
    assert not found,bad
print("PASS exclusive image pair AST excludes escaping records, direct destruction, extra children and implicit aliases")

code,report=generate(source,[],[],expanded=True)
assert "ImagePair\t"+parent+"\t"+child in report
assert "Reward()" not in code and not index(code)["errors"]
constructor="UMSX_UI"+binding_key(parent,"Dialog")
ctx=quickjs.Context()
ctx.set_time_limit(3)
ctx.set_memory_limit(32*1024*1024)
ctx.eval("""
const c_anchorCenter=0,c_anchorTop=1,c_invalidDialogControlId=0,c_invalidDialogId=0,
    c_triggerControlTypeImage=6,c_triggerImageTypeNormal=0,c_triggerBlendModeAdd=2;
let failed=0,gv_windows=[],store={},error="",n=0,panel=0,image=0,live={},released=[],controls={},dialogs={};
const IntToString=String,StringToText=String,Color=()=>0,PlayerGroupAll=()=>1;
function must(v,msg){if(!v)throw Error(msg);}
function fresh(){gv_windows=Array.from({length:3},()=>({panel:0,art:0}));live={};controls={};dialogs={};}
function UMS_SaveInt(k,v){store[k]=v;}
const UMS_SaveBool=UMS_SaveInt,UMS_SaveString=UMS_SaveInt;
function UMS_LoadInt(k){return store[k]||0;}
function UMS_LoadBool(k){return !!store[k];}
function UMS_LoadString(k){return store[k];}
function DataTableSetString(_,k,v){error=v;}
function DataTableValueExists(){return false;}
function DataTableSetBool(){}
function DialogCreate(){return panel=++n;}
function DialogLastCreated(){return panel;}
function DialogControlLastCreated(){return image;}
function DialogSetVisible(){}
function DialogSetImageVisible(){}
function libNtve_gf_CreateDialogItemImage(id){
    must(id===panel,"pair parent");image=++n;live[image]=panel;return image;
}
function DialogControlGetDialog(id){must(id in live,'stale read');return live[id];}
function DialogControlGetType(id){return 6;}
function UMS_RegisterControl(k,id){controls[k]=id;}
function UMS_RegisterDialog(k,id){dialogs[k]=id;}
function UMSX_StockPosition47(id){must(id in live,'layout on dead image');}
function UMSX_Control(k,id,save){must(id in live,'dead image');if(save)store[k+"Seats48"]=3;}
function UMSF50_BuilderSurface(k,id,before){return before||!!id===!!store[k+"Live"];}
function UMSF49_SeatRecord(k,id,parent,kind,before,record) {
 return kind==6 && record==8 && store[k+"Seats48"]===3 && (before||live[id]===parent);
}
function UMSL47_ForgetControl(id){released.push(id);}
function UMSX_DialogDestroy(id){
    if(id===failed){failed=0;return;}
    const art=released.at(-1);
    must(live[art]===id,'cross-slot destroy');
    delete live[art];
}
""")
for name in (constructor,"UMSF50_PairSurface","UMS_AutoRefresh","UMS_AutoSave","UMS_AutoCheckFields","UMS_AutoPrepareFields"):
    ctx.eval(function(code,name))
ctx.eval("const make="+constructor+",pk='"+binding_key(parent,"Dialog")+"_',ck='"+binding_key(child,"Control")+"_';")
ctx.eval("""
fresh();
for(let i=0;i<100;i++){
    store={};fresh();make(1);UMS_AutoRefresh();UMS_AutoSave();
    const first=gv_windows[1].art;
    must(UMSF50_PairSurface(pk+1,ck+1,gv_windows[1].panel,first,false),"readback");
    delete store[ck+"1Seats48"];
    must(!UMS_AutoCheckFields(false,true),"missing image seats");
    store[ck+"1Seats48"]=3;
    must(!error && UMS_AutoCheckFields(false,true),"snapshot");
    make(2);UMS_AutoRefresh();
    const later=gv_windows[2].art;
    UMS_AutoPrepareFields();
    must(released.at(-1)===later && gv_windows[2].art===0 && gv_windows[2].panel===0,"retire pair");
    must(controls[ck+2]===0 && dialogs[pk+2]===0,"detach both keys");
    must(gv_windows[1].art===first && !error,"changed sibling");
    const count=released.length;
    UMS_AutoPrepareFields();
    must(released.length===count,"double retirement");
    fresh();UMS_AutoPrepareFields();
    must(gv_windows[1].art>first && Object.keys(live).length===1 && !error,"fresh session");
}
fresh();
const createImage=libNtve_gf_CreateDialogItemImage;
libNtve_gf_CreateDialogItemImage=(id)=>{failed=id;return 0;};
UMS_AutoPrepareFields();
must(!failed && !gv_windows[1].panel && !gv_windows[1].art && error,"failed constructor cleanup");
libNtve_gf_CreateDialogItemImage=createImage;error="";
UMS_AutoPrepareFields();
must(gv_windows[1].art && !error,"retry failed");
delete store[pk+"1Pair47"];
must(!UMS_AutoCheckFields(false,true) && error.includes("Invalid image pair"),"missing marker");
store[pk+"1Pair47"]=1;error="";
must(!UMS_AutoCheckFields(false,true) && error.includes("Invalid image pair"),"inconsistent marker");
store[pk+"1Pair47"]=2;error="";
make(2);live[gv_windows[2].art]=123456;
const count=released.length;
UMS_AutoPrepareFields();
must(error.includes("foreign image") && released.length===count,"retired foreign control");
error="";UMS_AutoSave();
must(error.includes("Inconsistent image"),"captured foreign control");
""")
print("PASS generated image pair x100 with indexed detach, empty snapshot, replay, remapped IDs, bad owner and damaged bank")

from check_scalar_widgets import verify_image_pairs
from ums_scenario.parser.lexer import tokens, pairs as token_pairs

def validate(body):
    seq=list(tokens(body))
    from ums_scenario.verification.builder_surfaces import verify
    verify(seq,token_pairs(seq),report.splitlines())
    return verify_image_pairs(seq,token_pairs(seq),report.splitlines())

assert validate(code)==1
for broken in (code.replace("UMSF50_PairSurface(k,","Wrong(k,"),
               code.replace("UMSX_StockPosition47("+child+");",""),
               code.replace("c_triggerControlTypeImage+2","c_triggerControlTypeImage+1"),
               code.replace("UMSX_DialogDestroy("+parent+");",""),
               code.replace("UMSX_DialogDestroy(umsPair"+binding_key(parent,"Dialog")+");",""),
               code.replace("UMSL47_ForgetControl("+child+");",""),
               code.replace('UMS_LoadInt(k+"Pair47")!=1','false'),
               code.replace('UMS_RegisterControl("'+binding_key(child,"Control")+'"+', 'UMS_RegisterControl("other"+')):
    try:
        validate(broken)
    except ValueError:
        continue
    raise AssertionError("Accepted incomplete image pair")
print("PASS packed image pairs require exact keys, preflight, release order and reconstruction")


from ums_scenario.compiler.displaced import Handoffs
from ums_scenario.verification.builder_surfaces import verify

handoffs = Handoffs(source)
adapter, review = generate(source,[],[],expanded=True,handoffs=handoffs)
archive = handoffs.apply()+adapter
key = binding_key(parent,"Dialog")
assert review.count("\tPaired image history.")==2
assert report.count("Displaced instances unverified.")==2


def check_history(body, evidence):
    seq=list(tokens(body))
    verify(seq,token_pairs(seq),evidence.splitlines())


check_history(archive,review)
for broken,evidence in (
    (archive.replace("UMSF50_FamilyHistory(3)","true"),review),
    (archive.replace(f"UMSX_UI{key}(1);",f"UMSX_UI{key}(2);"),review),
    (archive.replace("IntToString(slot)","IntToString(0)"),review),
    (archive.replace("while (i0<3)","while (i0<2)"),review),
    (archive, review.replace("PairHistory50\t","Missing\t")),
    (archive, review.replace("Paired image history.","Missing.",1)),
    (archive, review.replace("\t3\tslot\t","\t2\tslot\t")),
):
    assert (broken,evidence)!=(archive,review)
    try:
        check_history(broken,evidence)
    except ValueError:
        continue
    raise AssertionError("Accepted invalid pair history")

for unsafe in (source.replace("[slot].art=","[0].art="),
               source.replace("Reward();","Unknown(gv_windows[slot].art);"),
               source.replace("Window[3]","Window[65]")):
    _, evidence = generate(unsafe,[],[],expanded=True,handoffs=Handoffs(unsafe))
    assert "PairHistory50\t" not in evidence and "Paired image history." not in evidence
print("PASS indexed history rejects missing steps, mismatched slots, unknown consumers and incomplete claims")
