// Exercise the mod's owned-goal serializer and the generated verifier together.
import assert from "node:assert/strict";
import fs from "node:fs";
import vm from "node:vm";

const data=new Map(), goals=new Map(), seats=[0,2,1];
let next=1, error="";
const engine={
    c_maxPlayers:3, IntToString:String,
    UMSOpBitOr:(a,b)=>a|b, UMSOpShiftLeft:(a,b)=>a<<b, UMSOpBitAnd:(a,b)=>a&b,
    UMS_GetMappedPlayer:p=>seats[p],
    PlayerGroupEmpty:()=>[], PlayerGroupSingle:p=>[p], PlayerGroupAdd:(g,p)=>g.push(p),
    PlayerGroupHasPlayer:(g,p)=>g.includes(p),
    ObjectiveCreate(name,description,state,primary){
        const id=next++;
        goals.set(id,{name,description,state,primary,priority:0,team:[],visible:[]});
        return id;
    },
    ObjectiveDestroy:id=>goals.delete(id),
    ObjectiveVisible:(id,p)=>goals.get(id).visible.includes(p),
    ObjectiveShow(id,[p],value){
        const g=goals.get(id);
        g.visible=g.visible.filter(v=>v!==p);
        if(value) g.visible.push(p);
    },
    DataTableSetString(_,key,value){ assert.equal(key,"UMS.VerifyError"); error=value; },
    UMSX_BankValueSetFromText:(_,sec,k,v)=>data.set(k,v),
    UMSX_BankValueGetAsText:(_,sec,k)=>data.get(k),
    gv_ums_src:0,gv_ums_sec:0,gv_ums_dest:seats,gv_ums_goalCount:0,gv_ums_goalOK:0,
    gf_GuiPut:(k,v)=>data.set(k,v),gf_GuiGet:k=>data.get(k)??"",
    gf_GuiNum:String,gf_GuiBit:b=>b?"1":"0",gf_GuiI:(s,n)=>Number(s.split(" ")[n-1])
};
for(const [suffix,prop] of Object.entries({PlayerGroup:"team",Name:"name",Description:"description",
    Primary:"primary",Priority:"priority",State:"state"})){
    engine["ObjectiveGet"+suffix]=id=>goals.get(id)[prop];
    engine["ObjectiveSet"+suffix]=(id,v)=>{goals.get(id)[prop]=v;};
}
function load(path,name){
    const src=fs.readFileSync(path,"utf8").replaceAll("libA55E0401_","");
    const body=src.match(new RegExp("^\\w+ "+name+" ?\\([^;]*?\\) *\\{[^]*?^}","m"))[0];
    const fn=body.replace(/^\w+ (\w+) ?\(([^)]*)\)/,(_,n,a)=>
        "function "+n+"("+a.replace(/\w+ (\w+)/g,"$1")+")")
        .replace(/^(\s*)(int|string|playergroup|bool) /gm,"$1let ");
    vm.runInNewContext(fn,engine);
}
load("UniversalMultiSave.SC2Mod/Base.SC2Data/LibA55E0401.galaxy","gf_GuiGoalIO");
load("mod/tracked/Registry.galaxy","UMSX_Objective");
load("ums_scenario/galaxy/ObjectiveMember50.galaxy","UMSF50_CheckObjective");
let id=engine.ObjectiveCreate("Миссия 1/2","",1,false);
Object.assign(goals.get(id),{team:[1],visible:[2],priority:7});
engine.UMSX_Objective(id,"a",true);
engine.UMSX_Objective(0,"b",true);
for(let i=0;i<100;i++){
    engine.ObjectiveSetState(id,2);
    engine.ObjectiveSetName(id,"2/2");
    engine.ObjectiveSetDescription(id,"future");
    if(i%2===0){goals.clear();id=0;}
    const future=engine.ObjectiveCreate("extra","",1,true);
    assert.equal(engine.UMSX_Objective(future,"b",false),0);
    engine.UMSF50_CheckObjective("b",0);
    id=engine.UMSX_Objective(id,"a",false);
    engine.UMSF50_CheckObjective("a",id);
    assert.equal(error,"");
    assert.equal(goals.size,1);
    assert.deepEqual(goals.get(id),{name:"Миссия 1/2",description:"",state:1,primary:false,
        priority:7,team:[2],visible:[1]});
}
for(const [prop,value] of Object.entries({state:2,priority:0,primary:true,visible:[],team:[]})){
    error="";
    engine.UMSX_Objective(id,"a",false);
    goals.get(id)[prop]=value;
    engine.UMSF50_CheckObjective("a",id);
    assert.match(error,/Objective (state|audience) a/);
}
console.log("PASS 100 objective rollbacks, seat swap, absent cells and readback errors");
