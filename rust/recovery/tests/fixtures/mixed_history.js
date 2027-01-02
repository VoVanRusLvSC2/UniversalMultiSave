// SC2 substitutes for mixed_history.rs. IDs keep increasing across sessions.
let table = {}, bank = {}, error = "", next = 0;
const live = new Map(), buttons = new Map();
const IntToString = String, c_invalidDialogId = -1, c_invalidDialogControlId = -1;
const c_triggerControlTypeButton = 6, c_triggerControlTypeImage = 4, c_triggerControlTypeEditBox = 7;
const panel = {menu:-1}, left = {action:-1}, right = {action:-1}, overlay = {art:-1};
const seats = [{window:-1,image:-1}, {window:-1,image:-1}];
function require(value, message) { if (!value) throw Error(message + " " + error); }
function DataTableValueExists(_,k) { return k in table; }
function DataTableValueRemove(_,k) { delete table[k]; }
function DataTableGetInt(_,k) { return table[k] || 0; }
function DataTableGetString(_,k) { return table[k] || ""; }
function DataTableSetInt(_,k,v) { table[k] = v; }
function DataTableSetString(_,k,v) { table[k] = v; if (k==="UMS.Block" || k==="UMS.VerifyError") error=v; }
function UMS_SaveInt(k,v) { bank[k]=v; }
function UMS_SaveString(k,v) { bank[k]=v; }
function UMS_SaveBool(k,v) { bank[k]=v; }
function UMS_LoadInt(k) { return bank[k] || 0; }
function UMS_LoadString(k) { return bank[k] || ""; }
function UMS_LoadBool(k) { return !!bank[k]; }
function UMS_RegisterDialog(k,v) { table["dialog."+k]=v; }
function UMS_RegisterControl(k,v) { UMSX_Key(k,0,v); }
function UMSX_Key(k,_,v) { if(v) table["UMS.key."+k]=v; else delete table["UMS.key."+k]; }
function UMSF49_WindowRecord(k) { return !!bank[k+"Live"]; }
function UMSF49_FixedSurface(k,id,before) { return before || live.has(id); }
function UMSF49_VerifyWindow(k,id) { return table["dialog."+k]===id; }
function DialogControlGetDialog(id) { return buttons.get(id)?.parent; }
function DialogControlGetType(id) { return buttons.get(id)?.kind; }
function UMSX_StockPosition47(id) { require(buttons.has(id),"missing child"); }
function UMSX_Control(k,id,save) {
    if(save) bank[k]=buttons.get(id).text;
    else buttons.get(id).text=bank[k];
}
function UMSX_CheckStock47(k,id) { require(buttons.get(id).text===bank[k],"text"); }
function UMSF49_SeatRecord(k,id,parent,kind,before) {
    return k in bank && (before || (DialogControlGetDialog(id)===parent && DialogControlGetType(id)===kind));
}
function UMSF50_MeterRange(_,kind) { return kind===4 || kind===6; }
function UMSL47_ForgetControl(id) { require(buttons.delete(id),"missing control on retire"); }
function UMSX_DialogDestroy(id) { require(live.delete(id),"duplicate retire"); }
function child(parent,kind,text) { buttons.set(++next,{parent,kind,text}); return next; }
function UMSX_UI@panel() {
    panel.menu=++next; live.set(next,"P");
    left.action=child(panel.menu,6,"left"); right.action=child(panel.menu,6,"right");
}
function UMSX_UI@art() { overlay.art=++next; live.set(next,"A"); }
function UMSX_UI@seat(i) {
    seats[i].window=++next; live.set(next,String(i));
    seats[i].image=child(seats[i].window,4,"image"+i);
}
function UMSX_Retire@panel() {
    require(DialogControlGetDialog(left.action)===panel.menu && DialogControlGetDialog(right.action)===panel.menu,"owner");
    UMSL47_ForgetControl(left.action); UMSL47_ForgetControl(right.action);
    UMSX_DialogDestroy(panel.menu); panel.menu=left.action=right.action=-1;
}
function UMSX_Retire@art() { UMSX_DialogDestroy(overlay.art); overlay.art=-1; }
// @journal
function libA55E0401_gf_GuiGet(k) { return String(bank[k.slice(1)] ?? ""); }
bank={gapRaw48:1};
require(UMSF57_UnusedRaw("gap"),"explicitly vacant index");
for (const value of [0,2,8,"01","1 ",undefined]) {
    bank.gapRaw48=value;
    require(!UMSF57_UnusedRaw("gap") && error!=="","bad unused index");
    error="";
}
for (const present of [false,true]) {
    bank={windowLive:present,windowLife:present?2:1,buttonRaw48:present?8:1};
    require(UMSF57_ConditionalRaw("window","button",6),"raw family");
    for (const corrupt of [present?1:8,6,0,"08",undefined]) {
        bank.buttonRaw48=corrupt;
        require(!UMSF57_ConditionalRaw("window","button",6) && error!=="","raw mismatch");
        error="";
    }
}
bank={};
function publish(order) {
    for (const tag of order) {
        const [key,owner,field,create] = tag==="P" ? ["@panel",panel,"menu",UMSX_UI@panel] :
            tag==="A" ? ["@art",overlay,"art",UMSX_UI@art] : ["@seat_"+tag,seats[tag],"window",UMSX_UI@seat];
        const old=owner[field];
        if (old>0) UMSF50_Keep(key);
        create(+tag);
        owner[field]=UMSF49_ArtHandoff(key,old,owner[field]);
    }
}
function save() {
    bank={"@panelLive":panel.menu>0,"@artLive":overlay.art>0,
          "@seat_0Live":seats[0].window>0,"@seat_1Live":seats[1].window>0};
    require(UMSF50_FamilyHistory(0),"save");
    return bank;
}
function restore(record,expected) {
    bank=record;
    for(const phase of [1,3,2]) require(UMSF50_FamilyHistory(phase),"phase "+phase);
    require([...live.values()].join("")===expected,"creation order");
    require(buttons.size===[...expected].reduce((n,t)=>n+(t==="A"?0:t==="P"?2:1),0),"leaked child");
    if (panel.menu>0) {
        require(DialogControlGetDialog(left.action)===panel.menu && DialogControlGetDialog(right.action)===panel.menu,"recipient");
        require(left.action!==right.action,"duplicate target");
    }
}
const empty=save();
publish("P0A");
const first=save(), firstLeft=left.action, firstRight=right.action;
buttons.get(firstLeft).text="changed left";
buttons.get(firstRight).text="changed right";
publish("P10A");
const second=save();
restore(first,"P0A");
require(left.action===firstLeft && right.action===firstRight,"lost surviving prefix");
publish("A01P");
const other=save();
for(let i=0;i<100;i++) {
    restore(second,"P0AP10A");
    require(buttons.get(firstLeft).text==="changed left" && buttons.get(firstRight).text==="changed right","archived fields");
    restore(other,"P0AA01P");
    restore(first,"P0A");
    require(left.action===firstLeft && right.action===firstRight,"changed recipient");
}
restore(empty,"");
table={};
restore(second,"P0AP10A");
require(firstLeft!==left.action && !buttons.has(firstLeft),"stale ID");
const ids=[...live.keys()].join();
bank={...second,"@panel_Old1_C1Raw48":6};
require(!UMSF50_FamilyHistory(1) && ids===[...live.keys()].join(),"wrong control type");
bank={...second,ArtSeq492:"unknown"};
require(!UMSF50_FamilyHistory(1) && ids===[...live.keys()].join(),"unknown generation");
