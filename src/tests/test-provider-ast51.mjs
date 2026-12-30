import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import vm from "node:vm";
import {local,root,sdk_parser,sdk_utils} from "./galaxy-sdk.mjs";
const read=(dir,name)=>fs.readFileSync(path.join(dir,name+".js"),"utf8");
const run=vm.runInNewContext(read(root,"analysis_file")+"\n"+read(local,"provider_windows")+"\numsProviderWindows",{sdk_parser,sdk_utils});
const map="void OnStart(){ DialogDestroyAll(); Wait(1.0, c_timeGame); InitUI(); }";
const provider='UI hud; void Demo_InitVariables(){hud.panel = c_invalidDialogId;} void CreateUI(){ DialogCreate(90, 50, c_anchorTopLeft, -2, 0, true); DialogSetImage(DialogLastCreated(), "art.dds"); hud.panel=DialogLastCreated(); DialogCreate(5,6,c_anchorTop,0,0,false); } void InitUI(){CreateUI();} void Press(){DialogSetVisible(hud.panel,PlayerGroupAll(),true);}';
const inspect=(p,m=map)=>JSON.parse(run(m+"\n"+p,'["hud.panel"]',m));
assert.deepEqual(inspect(provider),[["hud.panel","InitUI",["90","50","c_anchorTopLeft","-2","0","true"],'"art.dds"']]);
for(const p of [
    provider+' void Other(){Use(hud);}',
    provider+' void Other(){DialogDestroy(hud.panel);}',
    provider+' void Other(){Use(DialogLastCreated());}',
    provider+' void Other(){InitUI();}',
    provider.replace("90,","Width(),"),
    provider.replace("CreateUI();","if(true){ CreateUI(); }"),
    provider.replace("hud.panel=DialogLastCreated();","Wait(1.0,c_timeGame); hud.panel=DialogLastCreated();"),
    provider.replace("DialogCreate(5","Button(DialogLastCreated()); DialogCreate(5")
]) assert.deepEqual(inspect(p),[]);
assert.deepEqual(inspect(provider,map.replace("DialogDestroyAll();","")),[]);
console.log("Provider window. Isolated AST accepted, nine unsafe variants rejected.");
