// Exercise the Galaxy comparison against a changed world and a remapped player.
import fs from "node:fs";
import vm from "node:vm";

export const world={life:40,minerals:50,upgrade:1};
const binding={
    UnitTestState:()=>false,c_unitStateIsTransport:1,UnitInventoryGroup:()=>[],
    UnitGroupCount:g=>g.length,c_unitCountAll:0,UnitGroupUnit:(g,i)=>g[i-1],
    UnitGroupEmpty:()=>new Set(),UnitGroupAdd:(g,u)=>g.add(u),UnitGroupHasUnit:(g,u)=>g.has(u),
    ums_dest:[0,3], ums_actual:[], ums_expected:[], c_maxPlayers:4,
    ums_tableCount:0,ums_tableSkipped:0,c_gameCatalogUpgrade:1,c_techCountCompleteOnly:0,
    c_unitAttributeStructure:0, CatalogEntryCount:()=>1,CatalogEntryGet:()=>"Weapons",
    CatalogEntryIsDefault:()=>false,TechTreeUpgradeCount:()=>world.upgrade,
    ums_record:()=>"Marine 1 11 22 90 0 0 40",ums_ref:()=>world,
    ums_checkBuffs(){}, UnitIsValid:()=>true,UnitIsAlive:()=>true,UnitGetType:()=>"Marine",
    UnitGetOwner:()=>3, UnitGetPosition:()=>"11 22", UnitGetPropertyFixed:u=>u.life,
    UnitTypeTestAttribute:()=>false,ums_num:String,ums_fix:String,ums_pos:String,
    ums_int:k=>Number(["active1","up1_Weapons"].includes(k)),
    ums_get:k=>k==="res1_0"?"50":"0",
    PlayerGetPropertyFixed:(player,index)=>player===3&&index===0?world.minerals:0,
    StringLength:s=>s.length, StringSub:(s,a,b)=>s.slice(a-1,b),
    StringFind:(s,v)=>s.indexOf(v)+1, StringWord:(s,i)=>s.split(" ")[i-1],
    ums_i:(s,i)=>Number(s.split(" ")[i-1]),
    DataTableSetString:(_,key,value)=>binding[key]=value
};
function install(binding){
    for(const [file,fn] of [["Core","ums_hash"],["Report","ums_verifyIdentity"],["Report","ums_liveContents"],["Report","ums_verifyContents"],["Report","ums_measure"]]){
        const source=fs.readFileSync("mod/"+file+".galaxy","utf8");
        const code=source.match(new RegExp("^\\w+ "+fn+"\\([^]*?^}","m"))[0];
        vm.runInNewContext(code.replace(/^\w+ (\w+)\(([^)]*)\)/,(_,name,args)=>"function "+name+"("+args.replace(/\w+ /g,"")+")")
            .replace(/^(\s*)(int|string|unit|unitgroup) /gm,"$1let "),binding);
    }
}
install(binding);
export function compare(){
    if (!binding.ums_measure(1)) throw new Error(binding.ums_error);
    return binding["UMS.Compare"].match(/^World sample (\d+) \/ (\d+) (.*)$/).slice(1);
}

export function testOwner(saved, mapped, current, allowChange=true){
    const fixture={...binding,ums_dest:[0,mapped],ums_record:()=>"Marine "+saved+" 11 22 90 0 0 40",
        UnitGetOwner:()=>current,UnitSetOwner:(_,slot)=>{if(allowChange) current=slot;}};
    install(fixture);
    return [fixture.ums_measure(1),current];
}

export function testUnexpectedChild(cargo) {
    const fixture={...binding, UnitTestState:()=>cargo, UnitCargoGroup:()=>[world],
        UnitInventoryGroup:()=>cargo ? [] : [world]};
    install(fixture);
    return fixture.ums_measure(1) ? "" : fixture.ums_error;
}
