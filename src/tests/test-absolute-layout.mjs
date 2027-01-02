// SC2 raises script errors for unsupported getter reads on a cold control.
// A layout proof belongs to a single field transfer, never to a numeric ID.
import assert from "node:assert/strict";
import {stockControls} from "./stock-controls.mjs";

for (const kind of ["Label", "Image", "Button"]) {
    const {game: g, createWindow, createChild, paint, table, seat} = stockControls();
    const id = createChild(createWindow(), g["c_triggerControlType" + kind]);
    for (const p of [1,2]) paint(id,p,"caption",p,true);
    const full = g.DialogControlIsFullDialog;
    const relative = g.DialogControlGetRelativeControl;
    g.DialogControlIsFullDialog = () => { throw Error("unset full"); };
    g.DialogControlGetRelativeControl = () => { throw Error("unset parent"); };
    g.UMSX_StockLayout47(id,true);
    for (const p of [1,2]) {
        const key = g.UMSX_LayoutKey(id,p);
        assert.equal(table.get(key+"F"), false);
        assert.equal(table.get(key+"P"), 0);
    }
    assert.throws(() => g.UMSX_StockPosition47(id), /unset full/);
    g.DialogControlIsFullDialog = full;
    assert.throws(() => g.UMSX_StockPosition47(id), /unset parent/);
    g.UMSX_Control("k",id,true);
    g.UMS_LoadInt = ((load) => k => k==="kRaw48" ? g.DialogControlGetType(id)+2 : load(k))(g.UMS_LoadInt);
    g.UMSX_CheckStockLayout47("k",id,true);
    assert.equal(table.get("UMS.VerifyError"), undefined);
    assert.throws(() => g.UMSX_CheckStock47("k",id), /unset parent/);
    g.DialogControlGetRelativeControl = relative;
    seat(id,1).Width++;
    g.UMSX_CheckStockLayout47("k",id,true);
    assert.match(table.get("UMS.VerifyError"), /size/);
}
console.log("PASS absolute stock layout, cold getters, reused handles and size readback");

{
    const {game:g,createWindow,createChild,table,seat} = stockControls();
    const id=createChild(createWindow(),g.c_triggerControlTypeImage);
    const raw="UMS.ctor."+id;
    const key=p=>g.UMSX_LayoutKey(id,p);
    table.set(raw,1);
    let parents=0,stretches=0;
    g.DialogControlGetRelativeControl=(_,p)=>{
        assert.equal(p,2);
        parents++;
        return 81;
    };
    g.DialogControlIsFullDialog=(_,p)=>{
        assert.equal(p,2);
        stretches++;
        return seat(id,p).full;
    };
    for (const p of [1,2]) g.UMSX_LayoutParent(key(p),0);
    g.DialogControlGetPropertyAsInt=()=>assert.fail("unwritten blend");
    g.UMSX_StockPosition47(id);
    assert.match(table.get("UMS.Block"),/Incomplete native layout/);
    table.delete("UMS.Block");
    g.UMSX_DialogControlSetSize(id,[1,2],300,100);
    g.UMSX_DialogControlSetPosition(id,[1,2],4,-10,0);
    for(let i=0;i<100;i++)g.UMSX_StockPosition47(id);
    assert.equal(stretches,0);
    assert.equal(parents,0);
    assert.equal(table.has("UMS.Block"),false);
    for(const p of [1,2])assert.equal(table.get(key(p)+"F"),false);
    g.UMSX_DialogControlSetFullDialog(id,[2],false);
    g.DialogControlGetRelativeAnchor=()=>7;
    g.UMSX_Position(id,[2],4,81,7,-10,0);
    g.UMSX_StockPosition47(id);
    assert.equal(stretches,1);
    assert.equal(parents,1);
    assert.equal(table.get(key(2)+"P"),81);
    g.UMSX_DialogControlSetPropertyAsInt(id,g.c_triggerControlPropertyBlendMode,[2],0);
    g.UMSX_Properties("virgin","UMS.ui."+id+".2",id,2,[2],false);
    assert.match(table.get("UMS.VerifyError"),/Unrestored image blend/);
    g.UMSL47_ForgetControl(id);
    assert.equal(table.has(raw),false);
    assert.equal(table.has(key(2)+"FullSet"),false);
}
console.log("PASS new native controls, repeated snapshots, explicit per-seat overrides and reuse");

{
    const {game:g,createWindow,createChild,table}=stockControls();
    const kind=g.c_triggerControlTypePanel;
    const id=createChild(createWindow(),kind);
    g.DialogControlHookupStandard=()=>id;
    const key=p=>g.UMSX_LayoutKey(id,p);
    g.DialogControlIsFullDialog=(_,p)=>{throw Error("full "+p);};
    g.DialogControlGetRelativeControl=(_,p)=>{throw Error("parent "+p);};
    g.UMSX_DialogControlHookupStandard(kind,"Frame/Panel");
    g.UMSX_DialogControlSetPosition(id,[1],4,13,9);
    assert.throws(()=>g.UMSX_StockPosition47(id),/full 2/);
    g.UMSX_DialogControlSetPosition(id,[2],4,-6,9);
    for(let i=0;i<100;i++)g.UMSX_StockPosition47(id);
    assert.equal(table.get(key(2)),"4 0 -6 9");
    g.UMSX_Position(id,[2],4,90,7,-6,9);
    assert.throws(()=>g.UMSX_StockPosition47(id),/parent 2/);
    g.UMSX_DialogControlSetFullDialog(id,[1],true);
    assert.throws(()=>g.UMSX_StockPosition47(id),/full 1/);
    g.UMSL47_ForgetControl(id);
    for(const p of [1,2])assert(!table.has(key(p)+"PanelSet"));
    table.set("UMS.xml."+id,"User/Template");
    g.UMSX_DialogControlSetPosition(id,[1,2],4,0,9);
    assert.throws(()=>g.UMSX_StockPosition47(id),/full 1/);
}
console.log("PASS standard panels, per-seat placement, explicit relative and full requests, XML reuse");

for(const source of ["native","hookup"]){
    const {game:g,createWindow,createChild,table}=stockControls();
    const kind=source==="native"?g.c_triggerControlTypePanel:g.c_triggerControlTypeButton;
    const id=createChild(createWindow(),kind);
    if(source==="native")table.set("UMS.ctor."+id,1);
    else {
        g.DialogControlHookupStandard=()=>id;
        g.UMSX_DialogControlHookupStandard(kind,"Frame/Slot");
    }
    g.DialogControlIsFullDialog=(_,p)=>{throw Error("full "+p);};
    g.DialogControlGetRelativeControl=(_,p)=>{throw Error("parent "+p);};
    g.UMSX_DialogControlSetPosition(id,[1,2],4,-10,0);
    for(let i=0;i<100;i++)g.UMSX_StockPosition47(id);
    g.UMSX_Position(id,[2],4,90,7,-6,9);
    assert.throws(()=>g.UMSX_StockPosition47(id),/parent 2/);
    g.UMSL47_ForgetControl(id);
    for(const p of [1,2])assert(!table.has(g.UMSX_LayoutKey(id,p)+"PanelSet"));
}
console.log("PASS native panels and standard buttons keep the explicit per-seat attachment");
