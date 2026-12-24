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
const galaxy=fs.readFileSync("ums_scenario/galaxy/WidgetIdentity.galaxy","utf8");
vm.runInNewContext(galaxy.replace(/^(int|bool|void) (\w+)\(([^)]*)\)/gm,
    (_,type,name,args)=>"function "+name+"("+args.replace(/\b(?:int|string|bool) /g,"")+")")
    .replace(/^    (int|string) /gm,"    let "),api);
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
