// Native getters for unset FullDialog and RelativeControl raise Galaxy errors.
import assert from "node:assert/strict";
import {stockControls} from "./stock-controls.mjs";

const {game:g,createWindow,createChild,seat,table,state}=stockControls();
const parent=createWindow();
const kind=g.c_triggerControlTypeButton;
const button=createChild(parent,kind);
const other=createChild(parent,kind);
for (const id of [button,other]) {
    g.DialogControlSetSize(id,[1,2],110,35);
    g.DialogControlSetPosition(id,[1,2],4,25,60);
}
g.DialogControlGetRelativeControl=()=>{throw Error("unset relative control")};
g.DialogControlIsFullDialog=(id,p)=>{
    assert.ok("full" in seat(id,p),"unset stretch");
    return seat(id,p).full;
};
table.set("UMS.absoluteMenu."+button,true);
g.UMSX_DialogControlSetEnabled(button,[1],false);
g.UMSX_DialogControlSetEnabled(button,[2],true);
g.UMSX_StockPosition47(button);
g.UMS_SaveInt("mRaw48",kind+2);
g.UMSX_Control("m",button,true);
assert.equal(g.UMS_LoadInt("mu1full"),1);
assert.equal(g.UMS_LoadString("mu1pos"),"4 0 25 60");
for(let cycle=0;cycle<20;cycle++){
    state.swap=!!(cycle%2);
    g.UMSX_DialogControlSetEnabled(button,[1,2],false);
    g.UMSX_Control("m",button,false);
    g.UMSX_CheckStock47("m",button);
    assert.equal(table.get("UMS.VerifyError"),undefined);
    assert.equal(seat(button,1).Enabled,state.swap);
    assert.equal(seat(button,2).Enabled,!state.swap);
}
// Geometry is still checked. Unrelated controls must retain their native
// attachment checks even when they are children of the same window.
seat(button,1).OffsetX++;
g.UMSX_CheckStock47("m",button);
assert.match(table.get("UMS.VerifyError"),/offset X/);
assert.throws(()=>g.UMSX_StockPosition47(other),/unset stretch/);
g.DialogControlSetFullDialog(other,[1,2],false);
assert.throws(()=>g.UMSX_StockPosition47(other),/unset relative control/);
