// StaticChild owns identity, not the stock property codec. The latter runs
// in test-ordered-window50.mjs with the real tracked library.
import {readFileSync} from "node:fs";
import assert from "node:assert/strict";
import vm from "node:vm";

const source=readFileSync(new URL("../ums_scenario/galaxy/StaticChild50.galaxy",import.meta.url),"utf8");
const bank=new Map();
const windows=new Map();
const controls=new Map();
const errors=new Map();
let readbacks=0;
const api = {
    UMS_SaveInt:(k,v)=>bank.set(k,v),
    UMS_LoadInt:k=>bank.get(k)??0,
    DataTableSetString:(_,k,v)=>errors.set(k,v),
    UMSX_StandardControl:id=>controls.get(id).standard,
    DialogControlGetType:id=>controls.get(id).kind,
    DialogControlGetDialog:id=>controls.get(id).parent,
    DialogGetWidth:id=>windows.get(id).width,
    DialogGetHeight:id=>windows.get(id).height,
    DialogIsFullscreen:id=>windows.get(id).full,
    DialogGetRelativeDialog:id=>windows.get(id).target,
    UMSF49_SeatRecord(k,id,parent,kind,before,record) {
        assert.equal(parent,controls.get(id).parent);
        assert.equal(record,kind+2);
        if (!before) readbacks++;
        return controls.get(id).valid;
    }
};
vm.runInNewContext(source.replace(/^bool (\w+)\(([^)]*)\)/m,
    (_,n,a)=>"function "+n+"("+a.replace(/\w+ (\w+)/g,"$1")+")")
    .replace(/^    (int|string) /gm,"    let "),api);
const slots=["Open","Page_0","Page_1","Caption"];
for (let run=0;run<=100;run++) {
    controls.clear();
    windows.clear();
    const first=10+run*10, second=first+1;
    windows.set(first,{width:210,height:56,full:false,target:0});
    windows.set(second,{width:400,height:550,full:false,target:0});
    for (const [i,key] of slots.entries()) {
        const which=i===0?first:second;
        const id=first+2+i;
        const {width,height}=windows.get(which);
        const kind=i===3?2:1;
        const control={parent:which,kind,standard:true,valid:true};
        controls.set(id,control);
        const test=phase=>api.UMSF50_StaticChild(key,id,kind,width,height,phase);
        if (!run) assert(test(0));
        else {
            assert(test(1));assert(test(2));
            control.parent=i===0?second:first;
            assert(!test(1)); assert(!test(2));
            control.parent=which;
            control.standard=false; assert(!test(1));control.standard=true;
            control.valid=false; assert(!test(2));control.valid=true;
            const token=key+"Raw48";
            assert(bank.delete(token));assert(!test(1));bank.set(token,kind+2);
        }
    }
}
assert.equal(readbacks,800);
assert.equal(bank.size,4);
assert(errors.has("UMS.Block")&&errors.has("UMS.VerifyError"));
console.log("PASS startup control parent witnesses x100, shared slot, fresh IDs and rejected mismatches");
