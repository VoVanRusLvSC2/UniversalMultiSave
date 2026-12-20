// Execute the runtime against write-only SC2 boards, including negative header rows.
import fs from 'node:fs';
import vm from 'node:vm';
import assert from 'node:assert/strict';
const source=fs.readFileSync('Boards.galaxy','utf8');
const code=source.slice(source.indexOf('int UMSX_BoardSlot'))
 .replace(/^(bool|string|void|int) (\w+)\(([^)]*)\) \{/gm,(_,t,n,p)=>'function '+n+'('+p.replace(/\w+ (\w+)/g,'$1')+') {')
 .replace(/^    (int|string|color|text|bool) /gm,'    let ');
const bank={}, table={}, boards=new Map(), visible={};
let next=10;
const a={uxBoards:0,uxBoard:Array(129).fill(0),uxSkipped:0,c_maxPlayers:3,IntToString:String,
 BoardCreate:(cols,rows,title,tint)=>{boards.set(++next,{cols,rows,title,tint});return next},
 BoardDestroy:id=>assert(boards.delete(id)),BoardSetAnchor:(id,...v)=>boards.get(id).anchor=v,
 PlayerGroupHasPlayer:(pg,p)=>pg.includes(p),PlayerGroupSingle:p=>[p],UMS_GetMappedPlayer:p=>3-p,
 BoardShowAll:(show,pg)=>pg.forEach(p=>visible[p]=show),DataTableValueExists:(_,k)=>k in table};
for(const t of ['Int','String','Text','Bool','Color']){
 a['UMS_Save'+t]=(k,v)=>bank[k]=v;
 a['UMS_Load'+t]=k=>bank[k]??0;
 a['DataTableSet'+t]=(_,k,v)=>table[k]=v;
 a['DataTableGet'+t]=(_,k)=>table[k]??0;
}
for(const t of ['Text','TextColor','FontSize','Icon']){
 a['BoardItemSet'+t]=(id,col,row,...v)=>boards.get(id)[t+col+','+row]=v;
}
vm.runInNewContext(code,a);
let id=a.UMSX_BoardCreate(2,2,'Waves','green');
const slot=a.UMSX_BoardSlot(id);
a.UMSX_BoardSetAnchor(id,2,7,-10);
a.UMSX_BoardShowAll(true,[1]);
a.UMSX_BoardShowAll(false,[2]);
a.UMSX_BoardItemSetIcon(id,1,-1,'wave.dds',true);
a.UMSX_BoardItemSetTextColor(id,2,-1,'white');
a.UMSX_BoardItemSetFontSize(id,2,-1,16);
for(let wave=1;wave<=5;wave++) a.UMSX_BoardItemSetText(id,2,-1,String(wave));
const expected=structuredClone(boards.get(id));
a.UMSX_BoardIO(false); // old bank
assert.equal(a.UMSX_BoardHandle(slot),id);
a.UMSX_BoardIO(true);
assert.equal(bank.BD1_live,3);
for(let i=0;i<20;i++){
 a.UMSX_BoardItemSetText(id,2,-1,'10');
 a.UMSX_BoardItemSetIcon(id,1,-1,'later.dds',false);
 if(i===1) a.UMSX_BoardDestroy(id);
 if(i===2) a.UMSX_BoardItemSetText(id,1,1,'future');
 if(i===3) a.UMSX_BoardCreate(2,2,'future','red');
 a.UMSX_BoardIO(false);
 if(i===0) assert.equal(a.UMSX_BoardHandle(slot),id);
 id=a.UMSX_BoardHandle(slot);
 assert.deepEqual(boards.get(id),expected);
 assert.equal(boards.size,1);
 assert.deepEqual(visible,{1:false,2:true});
}
assert.equal(a.uxSkipped,0);
console.log('PASS wave header, icon, styling, player visibility and recreated board x20');
