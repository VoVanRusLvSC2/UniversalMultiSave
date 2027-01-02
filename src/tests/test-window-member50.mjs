// Execute the actual suspended-window recipe, lifetime stamps, preflight and
// readback. Only the engine, bank and stock-control I/O are simulated.
import assert from "node:assert/strict";
import fs from "node:fs";
import vm from "node:vm";

const read = name => fs.readFileSync(
    new URL("../ums_scenario/galaxy/" + name + ".galaxy", import.meta.url), "utf8");
const fragments = read("WindowChild49").split(/^\/\/ @(\w+)\r?\n/m);
const keys = ["A", "B", "C", "D"];
const children = section => {
    const index = fragments.indexOf(section);
    assert(index > 0);
    return keys.map((key,i) => fragments[index+1].replaceAll("@key", JSON.stringify(key))
        .replaceAll("@field", "items["+i+"]").replaceAll("@bit", String(1<<i))
        .replaceAll("@kind","Image").replaceAll("@args","0")).join("\n");
};
const recipe = read("WindowRecipe49").replace("@sample", children("sample"))
    .replace("@reuse", children("reuse"))
    .replace("@clear", children("clear")).replace("@check", children("check"))
    .replace("@build", children("named")).replaceAll("@site","7").replaceAll("@cell","int2")
    .replace("@limit","15").replaceAll("@required","3").replace("@args","80,40,1,0,0,false")
    .replace("@visible","true").replace("@back","false");
assert.doesNotMatch(recipe, /@\w+/);
const code = [...["WidgetIdentity","WidgetSlot","ObservedWidget","WidgetPreflight","GraphControl49",
    "StockSample49","WaitWindow49","WindowMember50","WindowReuse55"].map(read), recipe].join("\n")
    .replace(/^(?:int|bool|string|void) UMS/gm,"function UMS")
    .replace(/\b(?:string|playergroup|fixed|bool|int) (?=\w+[,)])/g,"")
    .replace(/^(\s*)string (\w+);/gm,'$1let $2="";')
    .replace(/^(\s*)(?:int|string|fixed|bool|playergroup) /gm,"$1let ");

const table = new Map(), bank = new Map(), panels = new Set(), controls = new Map();
const items = [0,0,0,0], image = 4, sample = 32768, cell = "UW18_1_int2";
let serial = 10, reuse = 0;
const next = () => { const id = reuse || ++serial; reuse = 0; return id; };
const env = {
    items, IntToString:String, c_invalidDialogControlId:-1,
    c_triggerControlTypeImage:image, c_triggerControlTypeLabel:2, c_triggerControlTypeButton:3,
    c_triggerControlTypeListBox:5, c_triggerControlTypePulldown:6, c_triggerControlTypeEditBox:7,
    c_triggerControlTypeCheckBox:8, c_triggerControlPropertyDesaturationColor:9,
    c_maxPlayers:3, c_playerTypeUser:1, c_playerStatusActive:1,
    PlayerType:p=>p===1?1:0, PlayerStatus:()=>1, PlayerGroupSingle:p=>p,
    PlayerGroupAll:()=>1, UMS_GetMappedPlayer:p=>p,
    libA55E0401_gv_ums_src:1, libA55E0401_gv_ums_sec:1,
    UMSX_BankKeyExists:(_,__,k)=>bank.has(k),
    DataTableValueExists:(_,k)=>table.has(k), DataTableValueRemove:(_,k)=>table.delete(k),
    DialogCreate() { const id=next(); panels.add(id); return id; },
    DialogDestroy(id) {
        assert(panels.delete(id));
        for (const [c,v] of controls) if (v.parent===id) controls.delete(c);
    },
    DialogSetVisible:id=>assert(panels.has(id)), DialogSetImageVisible:id=>assert(panels.has(id)),
    DialogControlDestroy:id=>assert(controls.delete(id)),
    UMSX_libNtve_gf_CreateDialogItemImage(parent) {
        assert(panels.has(parent));
        const id=next();
        controls.set(id,{parent,kind:image,color:0});
        return id;
    },
    DialogControlGetDialog:id=>controls.get(id).parent, DialogControlGetType:id=>controls.get(id).kind,
    DialogControlGetPropertyAsColor:id=>controls.get(id).color,
    UMSX_StandardControl:id=>controls.has(id), UMSX_StockPosition47:id=>assert(controls.has(id)),
    UMSX_CheckStock47:(_,id)=>assert(controls.has(id)), UMSX_FadePayload:()=>true,
    UMSX_ControlPayload:k=>bank.has("C"+k+"Prop32768"),
    UMSX_ObserveColor(id,prop,p,value) {
        assert.equal(prop,9);
        const m="UMS.ui."+id+"."+p+"Prop";
        table.set(m,sample);
        table.set(m+sample,value);
    },
    UMSL_Widget(key,id,parent,control,save) {
        const c=controls.get(id), k=key+"u1", m="UMS.ui."+id+".1Prop";
        assert(control && c.parent===parent);
        if (save) {
            env.UMS_SaveBool(key+"UILive",true);
            env.UMS_SaveInt(key+"Seats48",3);
            env.UMS_SaveInt(k+"Type",c.kind+1);
            env.UMS_SaveInt(k+"Flags",10);
            env.UMS_SaveInt(k+"full",2);
            env.UMS_SaveInt(k+"Prop",table.get(m));
            env.UMS_SaveColor(k+"Prop32768",table.get(m+sample));
        } else {
            c.color=env.UMS_LoadColor(k+"Prop32768");
            env.UMSX_ObserveColor(id,9,1,c.color);
        }
    }
};
for (const [type,empty] of Object.entries({Int:0,Bool:false,String:"",Color:0})) {
    env["DataTableGet"+type]=(_,k)=>table.get(k)??empty;
    env["DataTableSet"+type]=(_,k,v)=>table.set(k,v);
    env["UMS_Load"+type]=k=>bank.get(type[0]+k)??empty;
    env["UMS_Save"+type]=(k,v)=>bank.set(type[0]+k,v);
}
vm.runInNewContext(code,env);
const transfer = (i,save) => env.UMSL50_FrameTransfer(keys[i],items[i],7,1<<i,image,sample,save);
const check = before => keys.every((key,i)=>env.UMSL50_FrameRecord(
    key,before?0:items[i],7,"int2",1<<i,image,sample,before));
const panel = () => env.UMSL50_FramePanel(7);
const prepare = () => env.UMSW49_PrepareWindow7(false,true);
const create = parent => env.UMSL47_RegisterControl(env.UMSX_libNtve_gf_CreateDialogItemImage(parent));
const windowId=env.UMSL47_DialogCreate(80,40,1,0,0,false);
env.UMSW49_TagWindow(windowId,7);
for (let i=0;i<3;i++) {
    items[i]=env.UMSL47_Claim(keys[i],true,create(windowId));
    controls.get(items[i]).color=i+20;
}
env.UMS_SaveInt("UW18Count",1);
env.UMS_SaveInt("UWSeal",2);
env.UMS_SaveInt("UW18_1_owner",7);
env.UMSW49_SaveWindow(cell,windowId,7,"A","B");
env.UMS_SaveInt(cell+"children",env.UMSW49_Members7(windowId));
items.forEach((_,i)=>transfer(i,true));
assert.equal(bank.get("I"+cell+"children"),7);
assert(check(true) && check(false));
const saved = new Map(bank);
function restore() {
    assert(check(true) && env.UMSW49_CheckWindow(cell,"A","B") && prepare());
    items.forEach((_,i)=>{items[i]=transfer(i,false);});
    assert(check(false));
    assert.equal(env.UMSW49_Window(7,"A","B"),panel());
    assert.deepEqual(items.slice(0,3).map(id=>controls.get(id).color),[20,21,22]);
    assert.equal(items[3],0);
    assert.deepEqual(bank,saved);
}

for (let round=0;round<100;round++) {
    const previous=panel();
    controls.get(items[0]).color=99;
    if (round%2===0) env.UMSL47_DialogDestroy(previous);
    else items[3]=env.UMSL47_Claim("D",true,create(previous)); // future child
    restore();
    assert.notEqual(panel(),previous);
    const ids=[...items];
    restore();
    assert.deepEqual(items,ids);
    assert.equal(panels.size,1);
    assert.equal(controls.size,3);
}

for (const [key,value] of [
    ["IUWSeal",0], ["IUW18_1_owner",8], ["I"+cell+"children",3],
    ["BAWasZero49",true], ["BAUILive"], ["BAWasZero49"], ["IAu1Flags",0],
    ["IAu1Type",2], ["IASeats48",7], ["IAu1Prop",0], ["CAu1Prop32768"], ["IARaw48",1]
]) {
    const old=bank.get(key);
    if (value===undefined) bank.delete(key); else bank.set(key,value);
    assert.equal(check(true),false,key);
    bank.set(key,old);
    table.delete("UMS.Block");
}
bank.set("IUW18Count",2);
bank.set("IUWSeal",3);
bank.set("IUW18_2_owner",7);
bank.set("IUW18_2_int2children",7);
assert(!check(true) && !prepare());
assert.equal(controls.size,3);
table.delete("UMS.VerifyError");
bank.clear();
for (const [k,v] of saved) bank.set(k,v);

const id=items[0], parent=panel();
controls.get(id).color=999;
assert(!check(false));
table.delete("UMS.VerifyError");
restore();
const other=env.UMSL47_DialogCreate(50,50,1,0,0,false);
controls.get(id).parent=other;
assert(!check(false));
transfer(0,true);
assert.match(table.get("UMS.Block"),/Invalid local window child/);
assert.deepEqual(bank,saved);
table.delete("UMS.Block");
controls.get(id).parent=parent;
env.UMSL47_DialogControlDestroy(id);
reuse=id;
assert.equal(create(parent),id);
assert(!check(false));
transfer(0,false);
assert.match(table.get("UMS.VerifyError"),/Local window child mismatch/);
assert.equal(controls.get(id).color,0);
table.delete("UMS.VerifyError");
env.UMSL47_DialogDestroy(parent);
reuse=parent;
assert.equal(env.UMSL47_DialogCreate(50,50,1,0,0,false),parent);
assert.equal(panel(),0);
restore();
assert(panels.has(parent) && panels.has(other));
console.log("WindowMember50: 100 rollbacks, replay, generations, ownership, duplicate frames and corruption passed");
