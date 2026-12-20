// Exercise generated Galaxy across a rewind with a hand-written map state.
import assert from "node:assert/strict";
import {execFileSync} from "node:child_process";
import vm from "node:vm";

const local = String.raw`
const int MaxSlot=2;
struct Status { int crystals; bool open; string label; };
struct Chapter { Status[MaxSlot+1] stages; };
Chapter[2] story;
int k;
int p;
int i0;
int mask;
trigger onCrystal;
bool Crystal(bool test, bool run) {
    int delta=Initialize();
    if (run) { story[1].stages[2].crystals+=delta; }
    return true;
}
void Register() {
    onCrystal=TriggerCreate("Crystal");
    TriggerAddEventChatMessage(onCrystal,c_playerAny,"-crystal",true);
}
void Unrelated() {
    int gv_fake;
    int score;
    // int coins;
    Print("int unbound;");
}
`;
const probe = String.raw`
import json,sys,xml.etree.ElementTree as ET
from pathlib import Path
from ums_scenario.analysis.globals import scan_scripts
from ums_scenario.compiler.custom import gate_callbacks
from ums_scenario.fields import generate
root=ET.fromstring('<TriggerData><Root/></TriggerData>')
path=Path('Base.SC2Data/story.galaxy')
source=sys.stdin.read()
files={path:source}
state=scan_scripts(root,'',files)
assert state.roots=={'story','k','p','i0','mask','onCrystal'}
adapter,report=generate(source,[],[],expanded=True,scripts=state)
assert 'gv_fake' not in adapter and 'unbound' not in adapter
assert 'UMS_RegisterTrigger(umsLocal_k,onCrystal)' in adapter
_,guards=gate_callbacks(root,'',files,state.handles)
assert len(guards)==1
print(json.dumps([adapter,files[path]]))
`;
const [adapter, file]=JSON.parse(execFileSync("python",["-B","-c",probe],{input:local,encoding:"utf8"}));
const raw = adapter.match(/void UMS_Auto(?:Save|Restore)\(\) \{[\s\S]*?\n\}/g).join("\n");
const callback=file.slice(file.indexOf("bool Crystal("),file.indexOf("void Register("));
const executable = (raw+"\n"+callback)
    .replace(/^(void|bool) (\w+)\(([^)]*)\) \{/gm,(_,kind,name,params)=>
        "function "+name+"("+params.replace(/bool /g,"")+") {")
    .replace(/^(\s*)(int|string) /gm,"$1let ");
let held=false,starts=0;
const bank = new Map();
const state = {
    k:5,p:18,i0:7,mask:15, IntToString:String,
    story:Array.from({length:2},(_,i)=>({stages:Array.from({length:3},(_,j)=>({
        crystals:0,open:false,label:"Глава "+i+" / "+j
    }))})),
    Initialize(){starts++;return 1},
    UMSX_Held:()=>held
};
for(const kind of ["Int","Bool","String"]){
    state["UMS_Save"+kind]=(key,value)=>bank.set(kind+key,value);
    state["UMS_Load"+kind]=key=>bank.get(kind+key);
}
vm.runInNewContext(executable,state);
state.Crystal(false,true);
const reference=structuredClone(state.story);
state.UMS_AutoSave();
assert.equal(bank.size,1+4+2*3*3);
for(let rewind=0;rewind<20;rewind++){
    state.Crystal(false,true);
    assert.equal(state.story[1].stages[2].crystals,2);
    state.story[1].stages[2].open=true;
    state.story[0].stages[0].label="future";
    state.k=state.p=state.mask=state.i0=0;
    held=true;
    assert.equal(state.Crystal(false,true),false);
    state.UMS_AutoRestore();
    held=false;
    assert.deepEqual(state.story,reference);
    assert.deepEqual([state.k,state.p,state.mask,state.i0],[5,18,15,7]);
}
assert.equal(starts,21);
console.log("PASS hand-written globals, nested records, script hold before initializers and 20 crystal rewinds");
