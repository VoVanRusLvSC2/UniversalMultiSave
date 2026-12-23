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
    DialogControlGetDialog:()=>dialog,
    DialogControlLastCreated:()=>current,
    DialogLastCreated:()=>dialog,
    DialogControlDestroy(){},DialogDestroy(){}
};
const galaxy=fs.readFileSync("ums_scenario/galaxy/WidgetIdentity.galaxy","utf8");
vm.runInNewContext(galaxy.replace(/^(int|bool|void) (\w+)\(([^)]*)\)/gm,
    (_,type,name,args)=>"function "+name+"("+args.replace(/\b(?:int|string) /g,"")+")")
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
console.log("PASS panel descendants and image waits reject deleted ancestors and recycled IDs x100");
