// Execute the conditional layer templates with engine handles in a sandbox.
// The complete stock property codec is exercised by test-ordered-window50.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import vm from "node:vm";

const body = name => readFileSync(new URL("../ums_scenario/galaxy/"+name+".galaxy",import.meta.url),"utf8");
const dialogs=new Map(), types=new Map(), bank=new Map(), table=new Map();
let counter=0;
function child(parent,kind){
    const id=++counter;
    dialogs.set(id,parent); types.set(id,kind);
    return id;
}
const env=vm.createContext({
    parent:0, button:0, list:0,
    c_triggerControlTypePulldown:2, c_invalidDialogControlId:-1,
    UMS_RegisterControl(){}, UMSL47_ForgetControl(){},
    DialogControlDestroy(id){assert(dialogs.delete(id)); assert(types.delete(id));},
    DialogControlGetDialog:id=>dialogs.get(id),
    DialogControlGetType:id=>types.get(id),
    UMSX_DialogControlCreate:child,
    UMS_SaveInt:(k,v)=>bank.set(k,v), UMS_LoadInt:k=>bank.get(k)??0,
    UMS_LoadBool:k=>bank.get(k)??false,
    DataTableSetInt:(_,k,v)=>table.set(k,v), DataTableSetString:(_,k,v)=>table.set(k,v),
    DataTableValueExists:(_,k)=>table.has(k), DataTableGetInt:(_,k)=>table.get(k)??0,
    UMSX_Control(){}, UMSX_StockPosition47(){}, UMSX_CheckStock47(){},
    UMSF49_SeatRecord:()=>true, UMSF50_ListCapture:(key,id)=>assert.equal(types.get(id),2),
    UMSF49_ResolveWindow:()=>++counter,
    libA55E0401_gf_GuiGet:()=>"0 absolute",
    DialogIsFullscreen:()=>false, DialogGetRelativeDialog:()=>0
});
const children=[],reset=[];
for (const [kind,id,key] of [[1,"0","image"],[2,"list","options"],[3,"button","button"]]) {
    const hidden=id==="0";
    reset.push('if (!UMSF51_ClearLayer(parent,"'+key+'",'+id+','+hidden+')) {return false;}' +
        (hidden?"":id+"=-1;"));
    const call='if (!UMSF50_OrderedChild(umsOrderedPass,parent,umsOrderedLive,"'+key+'",'+id+','+kind+','+hidden+')) {return false;}' +
        (hidden?"":'if (umsOrderedPass==2) { '+id+'=DataTableGetInt(true,"UMS.ordered.'+key+'"); }');
    children.push(id==="list" ? body("ChoiceItem51").replaceAll("@field",id).replaceAll("@key",'"options"').replace("@call",call):call);
}
const recipe=body("OrderedPanel50")
    .replace("// @choice_decl","bool umsChoiceParent;\n    bool umsChoiceHadOwner;")
    .replace("// @choice_seen","umsChoiceHadOwner=umsOrderedLive;")
    .replace("// @choice_reset",body("ChoiceReset51").replaceAll("@field","list").replaceAll("@key",'"options"').replace("@reset",reset.join("\n")))
    .replaceAll("@key","Panel").replaceAll("@width","1").replaceAll("@count","3")
    .replaceAll("@owner","parent").replaceAll("@address",'"panel"')
    .replace("@children",children.join("\n"));
assert(!recipe.includes("@"));
for(const raw of [body("OrderedWindow50"),body("ChoiceLayers51"),recipe]){
    vm.runInContext(raw.replace(/^bool (\w+)\(([^)]*)\)/gm,(_,name,args)=>"function "+name+"("+args.replace(/\w+ (\w+)/g,"$1")+")")
      .replace(/^(\s*)(int|string|bool) /gm,"$1let "),env);
}
function init(visible){
    env.parent=++counter;
    table.set("UMS.ordered.image",child(env.parent,1));
    env.list=visible?child(env.parent,2):-1;
    env.button=child(env.parent,3);
}
function capture(){
    bank.clear();
    bank.set("panelLive",true);
    bank.set("buttonRaw48",5);
    bank.set("optionsRaw48",env.list>0?4:1);
    assert(env.UMSF50_OrderedPanel(0));
    return new Map(bank);
}
init(true);
const full=capture();
dialogs.clear(); types.clear(); table.clear();
init(false);
const simple=capture();
for(let i=0;i<100;i++){
    const show=i%2===0;
    bank.clear();
    for(const [k,v] of show?full:simple)bank.set(k,v);
    if(i===20){
        dialogs.clear(); types.clear(); table.clear();
        env.parent=env.list=env.button=-1;
    }
    assert(env.UMSF50_OrderedPanel(1));
    assert(env.UMSF50_OrderedPanel(2));
    assert(env.UMSF50_OrderedPanel(3));
    assert.deepEqual([...types.values()],show?[1,2,3]:[1,3]);
    assert.equal(env.list>0,show);
    assert.equal(types.get(env.button),3);
    const n=counter;
    assert(env.UMSF50_OrderedPanel(2));
    assert.equal(counter,n);
}
for (const [key,v] of [["optionsChoice51",2],["optionsRaw48",4],["optionsRaw48",0]]) {
    bank.set(key,v);
    const previous=[...dialogs];
    assert.equal(env.UMSF50_OrderedPanel(1),false);
    assert.deepEqual([...dialogs],previous);
    bank.set(key,simple.get(key));
}
console.log("Conditional list layers: 100 reversals, fresh handles, duplicate replay and corrupt branch rejected");
