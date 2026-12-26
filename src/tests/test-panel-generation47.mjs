// Evaluate the actual include wrappers, including the image continuation guard.
import fs from 'node:fs';
import vm from 'node:vm';
import assert from 'node:assert/strict';

const data=new Map();
let current=0, dialog=7;
const api={
    IntToString:String,
    DataTableSetBool:(_,key,value)=>data.set(key,value),
    DataTableSetInt:(_,key,value)=>data.set(key,value),
    DataTableGetInt:(_,key)=>data.get(key),
    DataTableGetBool:(_,key)=>data.get(key),
    DataTableValueExists:(_,key)=>data.has(key),
    DialogCreate:()=>dialog,
    DialogControlCreate:()=>10,
    DialogControlCreateFromTemplate:()=>12,
    DialogControlCreateInPanel:()=>11,
    DialogControlCreateInPanelFromTemplate:()=>13,
    DialogControlGetDialog:()=>dialog,
    DialogControlLastCreated:()=>current,
    DialogLastCreated:()=>dialog,
    DialogControlDestroy(){},DialogDestroy(){}
};
const galaxy=["WidgetIdentity","ClearDialogChildren48","WidgetSlot","ObservedWidget","PanelRepair49","PanelAudit50"]
    .map(name=>fs.readFileSync("ums_scenario/galaxy/"+name+".galaxy","utf8")).join("\n");
vm.runInNewContext(galaxy.replace(/^(int|bool|void) (\w+)\(([^)]*)\)/gm,
    (_,type,name,args)=>"function "+name+"("+args.replace(/\b(?:int|string|bool) /g,"")+")")
    .replace(/^    (int|string|bool) /gm,"    let "),api);
function register(id,parent){
    current=id;
    if(parent)api.UMSL47_PanelChild(parent,id);
    api.UMSL47_DialogControlLastCreated();
}
api.UMSL47_DialogLastCreated();
for(let i=0;i<100;i++){
    register(1);register(2,1);register(3,2);
    assert(api.UMSL47_ImageLive(3));
    api.UMSL47_DialogControlDestroy(1);
    assert(!api.UMSL47_ImageLive(3));
    register(1);
    assert(!api.UMSL47_ImageLive(2));
    register(2,i%2?1:0);
    assert(api.UMSL47_ImageLive(2));
    assert(!api.UMSL47_ImageLive(3));
    register(3,2);
    api.UMSL47_DialogControlLastCreated();
    assert(api.UMSL47_ImageLive(3));
    api.UMSL47_DialogDestroy(dialog);
    api.UMSL47_DialogLastCreated();
    assert(!api.UMSL47_ImageLive(3));
    register(2);
    assert(api.UMSL47_ImageLive(2));
    assert(!api.UMSL47_ImageLive(3));
}

// A constructor result can be used directly, without LastCreated().
assert.equal(api.UMSL47_DialogCreate(1,2,3,4,5,false),dialog);
assert.equal(api.UMSL47_DialogControlCreate(dialog,1),10);
assert.equal(api.UMSL47_DialogControlCreateInPanel(10,2),11);
assert.equal(api.UMSL47_DialogControlCreateFromTemplate(dialog,3,"Label"),12);
assert.equal(api.UMSL47_DialogControlCreateInPanelFromTemplate(10,4,"Button"),13);
for(const id of [10,11,12,13])assert(api.UMSL47_ImageLive(id));
api.UMSL47_DialogDestroy(dialog);
api.UMSL47_DialogLastCreated();
register(11);
register(10);
api.UMSL47_DialogControlDestroy(10);
assert(api.UMSL47_ImageLive(11), "recycled top-level control inherited an old panel");
console.log("PASS panel descendants and image waits reject deleted ancestors and recycled IDs x100");

// Two dialogs stay alive. Only the child set of the first dialog is reset.
// Recycled IDs must not make old claims valid again, in either reuse order.
let clears=0;
api.DialogControlDestroyAll=id=>{assert.equal(id,7);clears++};
dialog=8;
api.UMSL47_DialogLastCreated();
register(50);
api.UMSL47_Claim("sibling",true,50);
dialog=7;
api.UMSL47_Claim("window",false,dialog);
const saved=new Map();
api.UMS_SaveBool=(k,v)=>saved.set(k,v);
api.UMSL_Widget=()=>assert.fail("read from a cleared control");
for(let cycle=0;cycle<100;cycle++){
    register(21);
    register(22,21);
    api.UMSL47_Claim("panel",true,21);
    api.UMSL47_Claim("child",true,22);
    assert(api.UMSL47_Owns("child",true,22));
    api.UMSL47_DialogControlDestroyAll(dialog);
    assert(api.UMSL47_Owns("window",false,dialog));
    assert(api.UMSL47_Owns("sibling",true,50));
    for(const id of [21,22]){
        assert(!api.UMSL47_ImageLive(id));
        api.UMSL47_Widget("dead"+id,id,true,true);
        assert.equal(saved.get("dead"+id+"UILive"),false);
    }
    for(const id of cycle%2?[21,22]:[22,21])register(id);
    assert(!api.UMSL47_Owns("panel",true,21));
    assert(!api.UMSL47_Owns("child",true,22));
    api.UMSL47_DialogControlDestroy(21);
    api.UMSL47_DialogControlDestroy(22);
}
assert.equal(clears,100);
console.log("PASS scoped clear x100 preserves the window and sibling, rejects stale slots and avoids dead reads");

// A missing stock image can be recreated only inside its claimed panel.
const errors=[];
api.DataTableSetString=(_,key,msg)=>{
    if(key==="UMS.Block" || key==="UMS.VerifyError") errors.push([key,msg]);
    else data.set(key,msg);
};
api.DataTableGetString=(_,key)=>data.get(key)??"";
api.DataTableValueRemove=(_,key)=>data.delete(key);
const subscriptions=fs.readFileSync("mod/tracked/Subscriptions.galaxy","utf8");
vm.runInNewContext(subscriptions.slice(subscriptions.indexOf("void UMSX_Key("))
    .replace(/^void (\w+)\(([^)]*)\)/gm,(_,name,args)=>"function "+name+"("+args.replace(/\b(?:int|string|bool) /g,"")+")")
    .replace(/^    (int|string|bool|playergroup) /gm,"    let "),api);
api.c_triggerControlTypePanel=6;
api.DialogControlGetType=id=>id===60 ? 6 : 2;
api.UMS_LoadBool=k=>saved.get(k);
api.UMS_SaveInt=(k,v)=>saved.set(k,v);
api.UMS_LoadInt=k=>saved.get(k)??0;
api.c_invalidDialogControlId=-1;
let created=0,applied=0;
api.DialogControlCreateInPanelFromTemplate=(panel,kind,layout)=>{
    assert.deepEqual([panel,kind,layout],[60,2,"Image"]);
    created++;
    return 61;
};
api.UMSL_Widget=(key,id,parent,control,save)=>{
    assert.equal(id,61);
    if(save)saved.set(key+"UILive",true);
    else applied++;
};
register(60);
api.UMSL47_Claim("host",true,60);
register(61,60);
api.UMSL47_Claim("pic",true,61);
const transfer=save=>api.UMSP49_Transfer("pic",61,"host",60,2,"Image",save);
for(let i=0;i<100;i++){
    transfer(true);
    api.UMSL47_DialogControlDestroy(61);
    assert.equal(transfer(false),61);
    assert.equal(transfer(false),61);
}
assert.equal(created,100);
assert.equal(applied,200);
assert.deepEqual(errors,[]);
api.UMSL47_DialogControlDestroy(60);
register(60);
transfer(false);
assert.equal(created,100);
assert.equal(applied,200);
assert.match(errors[0][1],/binding mismatch/);
console.log("PASS missing template repair x100 without duplication or stale parent reads");

// A fresh panel may receive the same number as the deleted one. The
// previous child's claim must still fail before it is recreated.
api.UMSL47_Claim("window",false,dialog);
api.UMSL47_Claim("host",true,60);
register(61,60);
api.UMSL47_Claim("pic",true,61);
let panels=0;
api.DialogControlCreate=(owner,kind)=>{
    assert.equal(owner,dialog);
    assert.equal(kind,6);
    panels++;
    return 60;
};
const order=[];
api.UMSL_Widget=(key,id,parent,control,save)=>{
    assert.equal(id,key==="host"?60:61);
    if(save)saved.set(key+"UILive",true);
    else order.push(key);
};
const root=save=>api.UMSP49_Root("host",60,"window",dialog,save);
errors.length=0;
for(let i=0;i<100;i++){
    root(true);transfer(true);
    api.UMSL47_DialogControlDestroy(60);
    assert.equal(root(false),60);
    assert(!api.UMSL47_Owns("pic",true,61));
    assert.equal(transfer(false),61);
    root(false);transfer(false);
    assert.deepEqual(order.splice(0),["host","pic","host","pic"]);
}
assert.equal(panels,100);
assert.equal(created,200);
assert.deepEqual(errors,[]);
api.UMSL47_DialogDestroy(dialog);
api.UMSL47_DialogLastCreated();
root(false);
assert.match(errors[0][1],/dialog mismatch/);
assert.equal(panels,100);
console.log("PASS panel plus child x100 with recycled handles, duplicate loads and foreign dialog rejection");

api.UMSL47_Claim("window",false,dialog);
register(60);
api.UMSL47_Claim("host",true,60);
const retired=[];
api.UMSL47_ForgetControl=id=>retired.push(id);
api.DialogControlDestroy=id=>assert.equal(retired.at(-1),id);
errors.length=0;
for(let i=0;i<100;i++){
    const empty=i%2?0:-1;
    api.UMSP49_Transfer("pic",empty,"host",60,2,"Image",true);
    register(61,60);
    api.UMSL47_Claim("pic",true,61);
    assert.equal(transfer(false),empty);
    assert.equal(transfer(false),empty);
    assert.equal(retired.length,i+1);
}
assert.deepEqual(errors,[]);
register(61,60);
api.UMSL47_Claim("pic",true,61);
saved.set("picPanelEmpty49",3);
assert.equal(transfer(false),61);
assert.match(errors.pop()[1],/Invalid empty/);
saved.delete("picPanelEmpty49");
assert.equal(transfer(false),61);
assert.equal(retired.length,100);
console.log("PASS empty template rollback x100 preserves zero, invalid, legacy and corrupt slots");

saved.set("picPanelEmpty49",1);
register(62);
api.UMSL47_Claim("host",true,62);
assert.equal(transfer(false),61);
assert.match(errors.pop()[1],/Foreign panel child/);
api.UMSL47_Claim("host",true,60);
api.UMSL47_DialogControlDestroy(61);
register(61,60);
assert.equal(transfer(false),0);
assert.deepEqual(errors,[]);
assert.equal(retired.length,100);
console.log("PASS empty rollback preserves foreign children and recycled IDs");

// A fresh dialog can already contain a panel when loading an earlier save.
const beforeRoots=retired.length;
for(let i=0;i<100;i++){
    const empty=i%2?0:-1;
    api.UMSP49_Root("host",empty,"window",dialog,true);
    register(60);
    api.UMSL47_Claim("host",true,60);
    register(61,60);
    api.UMSL47_Claim("pic",true,61);
    assert.equal(root(false),empty);
    assert(!api.UMSL47_Owns("pic",true,61));
    assert.equal(root(false),empty);
    assert.equal(retired.length,beforeRoots+i+1);
}
assert.deepEqual(errors,[]);
register(60);
api.UMSL47_Claim("host",true,60);
saved.set("hostRootEmpty50",3);
assert.equal(root(false),60);
assert.match(errors.pop()[1],/Invalid empty panel root/);
saved.delete("hostRootEmpty50");
assert.equal(root(false),60);
saved.set("hostRootEmpty50",2);
assert.equal(api.UMSP49_Root("host",60,"other",dialog,false),60);
assert.match(errors.pop()[1],/Foreign panel root/);
api.UMSL47_DialogControlDestroy(60);
register(60);
assert.equal(root(false),-1);
assert.equal(retired.length,beforeRoots+100);
console.log("PASS root absence x100 invalidates descendants, preserves foreign and reused panel IDs");

api.libA55E0401_gv_ums_src=0;
api.libA55E0401_gv_ums_sec="test";
api.UMSX_BankKeyExists=(_,section,key)=>saved.has(key.slice(1));
const validate=()=>api.UMSP50_Record("host","",true)&&api.UMSP50_Record("pic","host",false);
register(60);
api.UMSL47_Claim("host",true,60);
register(61,60);
api.UMSL47_Claim("pic",true,61);
root(true);
transfer(true);
assert(validate());
api.UMSP49_Root("host",60,"other",dialog,true);
assert.match(errors.pop()[1],/Panel owner mismatch host/);
assert.equal(saved.get("hostUILive"),false);
root(true);
api.UMSP49_Transfer("pic",61,"other",60,2,"Image",true);
assert.match(errors.pop()[1],/Panel owner mismatch pic/);
assert.equal(saved.get("picUILive"),false);
transfer(true);
assert(validate());
api.UMSP50_Index("host",60,"window",dialog,6,true);
api.UMSP50_Index("pic",61,"host",60,2,false);
assert(api.UMSP50_Result("host",60,"window",dialog,6,true));
assert(api.UMSP50_Result("pic",61,"host",60,2,false));
for(const key of ["hostRoot49","hostRootEmpty50","hostUILive","picPanel49","picPanelEmpty49","picUILive"]){
    const value=saved.get(key);
    saved.delete(key);
    assert(!validate());
    assert.match(errors.pop()[1],/Invalid panel record/);
    saved.set(key,value);
}
api.UMSP49_Root("host",0,"window",dialog,true);
assert(!validate());
assert.match(errors.pop()[1],/Invalid panel record pic/);
api.UMSP49_Transfer("pic",-1,"host",60,2,"Image",true);
assert(validate());
assert(!api.UMSP50_Result("host",60,"window",dialog,6,true));
assert.match(errors.pop()[1],/Panel identity mismatch/);
assert.equal(root(false),0);
assert.equal(transfer(false),-1);
assert(api.UMSP50_Result("host",0,"window",dialog,6,true));
assert(api.UMSP50_Result("pic",-1,"host",0,2,false));
assert.deepEqual(errors,[]);
console.log("PASS missing bank markers, orphaned templates, parent retirement and stale readback");

api.DialogControlDestroy=id=>assert.equal(id,71);
api.PlayerGroupSingle=p=>p;
api.StringWord=(s,i)=>s.split(" ")[i-1];
api.StringToInt=Number;
api.UMS_SaveString=(k,v)=>saved.set(k,v);
api.UMS_LoadString=k=>saved.get(k)??"";
api.UMSX_LayoutKey=(id,p)=>id+":"+p;
api.uxUnknown=0;
let placed;
api.UMSX_DialogControlSetPositionRelative=(...args)=>{placed=args};
function indexIcon(key,id){
    register(id,60);
    api.UMSL47_Claim(key,true,id);
    api.UMSP50_Index(key,id,"host",60,2,false);
}
register(60);
api.UMSL47_Claim("host",true,60);
for(let cycle=0;cycle<100;cycle++){
    indexIcon("left",71);
    indexIcon("right",72);
    data.set("72:1","4 0 -7 5");
    data.set("72:1P",71);
    api.UMSX_Layout("icon",72,1,true);
    assert.equal(saved.get("iconrel"),"left");
    api.UMSL47_DialogControlDestroy(71);
    register(71,60);
    api.UMSX_Key("foreign",0,71);
    api.UMSP50_Index("left",71,"host",60,2,false);
    assert(!data.has("UMS.key.left"));
    assert.equal(data.get("UMS.id.71"),"foreign");
    indexIcon("left",73);
    indexIcon("right",74);
    placed=null;
    api.UMSX_Layout("icon",74,3,false);
    assert.deepEqual(placed,[74,3,4,73,0,-7,5]);
    api.UMSX_Key("foreign",0,0);
}
assert.equal(api.uxUnknown,0);
assert.deepEqual(errors,[]);
console.log("PASS panel sibling placement follows a fresh ID and player seat x100");
