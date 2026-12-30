// Run the actual bank and anchor guards, including a new session where
// parent and child have different handles but the same storage keys.
import assert from "node:assert/strict";
import fs from "node:fs";
import vm from "node:vm";

const read = f=>fs.readFileSync(f,"utf8").replaceAll("\r\n","\n");
const packed=process.argv[2] && read(process.argv[2]);
const helper=(file, name)=>{
    const text=read("ums_scenario/galaxy/"+file+".galaxy");
    const start=text.indexOf("bool "+name+"("), end=text.indexOf("\n}",start);
    assert.ok(start>=0 && end>start);
    let code=text.slice(start,end+2);
    // Dynamic table keys are instrumented in the linked script. An error
    // routed through the journal would be lost during emergency recovery.
    if(packed && name==="UMSF50_Relative"){
        code=code.replace("DataTableSetString(true,error,", "DataTableSetString(true,UMSX_TableKey(error),");
    }
    if(packed) assert.ok(packed.includes(code), "Missing or rewritten "+name);
    return code.replace(/^bool /,"function ")
        .replace(/(?<=[(,])(string|int) /g,"")
        .replace(/^(\s+)(string|int|bool) /gm,"$1let ");
};
const bank=new Map();
let error;
const window={};
const ctx={
    libA55E0401_gv_ums_src:1, libA55E0401_gv_ums_sec:2,
    libA55E0401_gf_GuiGet:k=>bank.get(k)??"",
    UMSX_BankKeyExists:(_,__,k)=>bank.has(k),
    StringLength:s=>s.length,DataTableValueExists:()=>assert.fail("journaled a UMS key"),
    UMS_LoadBool:k=>bank.get(k)===true,
    StringWord:(s,n)=>s.split(" ")[n-1]??"",
    StringFind:(s,c)=>s.indexOf(c)+1,StringSub:(s,a,b)=>s.slice(a-1,b),
    IntToString:String,StringToInt:Number,
    DialogIsFullscreen:()=>false, DialogGetRelativeDialog:()=>window.parent,
    DialogGetAnchor:()=>window.anchor, DialogGetRelativeAnchor:()=>window.other,
    DialogGetOffsetX:()=>window.x,DialogGetOffsetY:()=>window.y,
    DataTableSetString:(_,k)=>{error=k;},
};
if(packed){
    const session=read("mod/tracked/Session.galaxy");
    const start=session.indexOf("string UMSX_TableKey(");
    const code=session.slice(start,session.indexOf("\n}",start)+2);
    assert.ok(start>=0 && code && packed.includes(code));
    vm.runInNewContext(code.replace("string UMSX_TableKey(string name)","function UMSX_TableKey(name)")
        .replace("string indexKey;", "let indexKey;"),ctx);
}
vm.runInNewContext([helper("WindowGraph49","UMSF49_WindowRecord"),
    helper("StartupRelative50","UMSF50_Relative")].join("\n"),ctx);
for (let cycle=0;cycle<100;cycle++) {
    const parent=10+cycle,child=parent+1;
    const verify=(phase,expected)=>{
        error="";
        assert.equal(ctx.UMSF50_Relative("c",child,"p",parent,phase),expected);
        assert.equal(error,expected?"":phase===2?"UMS.VerifyError":"UMS.Block");
    };
    Object.assign(window,{parent,anchor:1,other:2,x:0,y:-4});
    bank.clear();
    verify(0,true);
    for(const key of ["p","c"]){
        bank.set(key+"Live",true);
        bank.set("dialog_"+key,"0 1 50 60 1 0 -4 0.125 1 2 0 0 0 0");
        bank.set("NameUIdialog_"+key,"");
        bank.set("imgdialog_"+key,"");
    }
    bank.set("layoutdialog_c","0 relative p");
    window.x=36;
    verify(1,true);
    verify(2,false);
    window.x=0;
    verify(2,true);
    window.other=3;
    verify(2,false);
    window.other=2;
    window.parent=child;
    verify(1,false);
    window.parent=parent;
    bank.set("layoutdialog_c","0 relative other");
    verify(1,false);
    bank.set("layoutdialog_c","0 relative p");
    bank.delete("NameUIdialog_p");
    verify(1,false);
}
console.log("PASS relative dialog records, changed IDs, bad anchors and missing parent data x100");
