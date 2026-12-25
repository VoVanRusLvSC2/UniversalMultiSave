// Exercise registration, swaps and the two independent ways to hide a dialog.
import fs from 'node:fs';
import vm from 'node:vm';
import assert from 'node:assert/strict';

const ui=fs.readFileSync('mod/Interface.galaxy','utf8');
const presentation=fs.readFileSync('mod/Presentation.galaxy','utf8');
const section=(s,a,b)=>s.slice(s.indexOf(a),s.indexOf(b,s.indexOf(a)));
const code=(section(ui,'// Register persistent','// Update the progress')+
            section(ui,'void ums_browserLayer(','// Close one player')+
            section(presentation,'void UMS_RegisterDialog(','// Track a live control'))
    .replace(/^(void|int|bool) (\w+)\(([^)]*)\) \{/gm,(_,type,name,args)=>
        'function '+name+'('+args.replace(/\w+ (\w+)/g,'$1')+') {')
    .replace(/^    (int|string|bool|playergroup) /gm,'    let ');
const layers=new Map();
const seats=[1,3,15];
const visible=(id,p)=>(id+2*p)%5<3;
const table=new Map();
const env={
    ums_overlayCount:0,ums_overlays:[],ums_overlayVisible:[],
    ums_busy:false,ums_holdActive:false,ums_browsing:[],ums_masked:false,ums_hud:Array.from({length:16},()=>[]),
    ums_kind:[],ums_widget:[],ums_reg:0,c_maxPlayers:16,ums_users:seats,
    ums_register(kind,key){
        if(!table.has(key)){
            table.set(key,env.ums_reg++);
            env.ums_kind.push(kind);env.ums_widget.push(0);
        }
        return table.get(key);
    },
    ums_human:p=>seats.includes(p),ums_num:String,PlayerGroupSingle:p=>[p],
    DialogIsVisible:(id,p)=>layers.get(id)[p],
    DialogSetVisible(id,pg,show){for(const p of pg)layers.get(id)[p]=show},
    UIFrameVisible:()=>false,UISetFrameVisible(){},DataTableSetBool(){},
    DataTableValueExists:()=>false,ums_fail:m=>{throw Error(m)}
};
for(const name of code.match(/c_syncFrameType\w+/g))env[name]=-1;
vm.runInNewContext(code,env);
function add(id){
    layers.set(id,Array.from({length:16},(_,p)=>visible(id,p)));
    env.UMS_RegisterDialog('D'+id,id);
}
function browser(p,on){env.ums_browsing[p]=on;env.ums_browserLayer(p,on)}
function verify(hidden){
    for(let i=0;i<env.ums_overlayCount;i++){
        const id=env.ums_overlays[i];
        for(const p of [...seats,2])
            assert.equal(layers.get(id)[p],!hidden.includes(p)&&visible(id,p),'dialog '+id+' seat '+p);
    }
}
for(let id=1;id<=128;id++)add(id);
assert.equal(env.ums_overlayCount,128);
env.UMS_RegisterDialog('shared',4);
env.UMS_RegisterDialog('D4',0);
assert.equal(env.ums_overlayCount,128);
for(let n=0;n<100;n++){
    browser(1,true);
    add(129+n);
    verify([1]);
    env.ums_maskHud(true);
    env.ums_maskHud(true);
    verify(seats);
    browser(1,false);
    browser(15,true);
    env.UMS_RegisterDialog('D'+(5+n),0);
    env.ums_maskHud(false);
    verify([15]);
    browser(15,false);
    verify([]);
}
env.UMS_RegisterDialog('shared',0);
assert.equal(env.ums_overlayCount,127);
console.log('PASS 128 dialog slots, mixed masks, alias retirement, late windows and 100 visibility cycles');

// Fill every slot remaining in the shared registry. Exercise the highest
// index with an active high seat, then reuse the tail while masked.
for(let id=400;env.ums_overlayCount<2048;id++){
    if(id===2450)throw Error('overlay table stopped growing');
    layers.set(id,Array.from({length:16},(_,p)=>visible(id,p)));
    env.UMS_SetLoadingOverlay(id,true);
}
assert.equal(env.ums_overlays.length,2048);
const full=env.ums_overlays.slice();
env.UMS_SetLoadingOverlay(1,true);
assert.throws(()=>env.UMS_SetLoadingOverlay(3000,true),/registry full/);
assert.equal(env.ums_overlayCount,2048);
assert.deepEqual(env.ums_overlays,full);
env.ums_maskHud(true);
env.UMS_SetLoadingOverlay(1,false);
layers.set(3000,Array.from({length:16},(_,p)=>visible(3000,p)));
env.UMS_SetLoadingOverlay(3000,true);
verify(seats);
env.ums_maskHud(false);
verify([]);
console.log('PASS 2048 overlay slots with high-seat visibility and masked compaction');
