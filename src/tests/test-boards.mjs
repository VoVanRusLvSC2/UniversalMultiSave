// Execute the runtime against write-only SC2 boards, including negative header rows.
import fs from 'node:fs';
import vm from 'node:vm';
import assert from 'node:assert/strict';
const source=fs.readFileSync('mod/Boards.galaxy','utf8');
const code=source.slice(source.indexOf('int UMSX_BoardSlot'))
 .replace(/^(bool|string|void|int) (\w+)\(([^)]*)\) \{/gm,(_,t,n,p)=>'function '+n+'('+p.replace(/\w+ (\w+)/g,'$1')+') {')
 .replace(/^    (int|string|color|text|bool) /gm,'    let ');
const bank={}, table={}, boards=new Map(), visible={};
let next=10;
const a={uxBoards:0,uxBoard:Array(129).fill(0),uxSkipped:0,c_maxPlayers:3,IntToString:String,
 BoardCreate:(cols,rows,title,tint)=>{boards.set(++next,{cols,rows,title,tint});return next},
 BoardSetName:(id,title,tint)=>Object.assign(boards.get(id),{title,tint}),
 BoardItemSetBackgroundColor:(id,c,r,v)=>boards.get(id)['bg'+c+','+r]=v,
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
for(let i=0;i<100;i++){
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
a.UMSX_BoardDestroy(id);
// ums_write clears the section before starting another snapshot.
for(const key of Object.keys(bank)) delete bank[key];
const old=a.UMSX_BoardCreate(2,2,"Original","red");
a.UMSX_BoardIO(true);
a.UMSX_BoardDestroy(old);
const replacement=a.UMSX_BoardCreate(2,2,"Future","blue");
a.UMSX_BoardIO(false);
const restored=a.UMSX_BoardHandle(slot);
assert.notEqual(restored,replacement);
assert.equal(boards.get(restored).title,"Original");
assert.equal(boards.get(restored).tint,"red");
a.UMSX_BoardSetAnchor(restored,1,1,1);
a.UMSX_BoardIO(false);
assert.equal(boards.get(a.UMSX_BoardHandle(slot)).anchor,undefined);
assert.equal(a.uxSkipped,0);
console.log('PASS wave header, icon, styling, player visibility and recreated board x100');

a.BoardItemSetSortValue=(id,c,r,v)=>boards.get(id)['score'+c+','+r]=v;
a.BoardSort=(id,c,asc,priority)=>boards.get(id)['sort'+priority]=[c,asc];
a.BoardSetState=(id,pg,state,value)=>pg.forEach(p=>boards.get(id)['flag'+p+','+state]=value);
a.BoardMinimizeSetState=(id,pg,value)=>pg.forEach(p=>boards.get(id)['min'+p]=value);
// A fresh game may allocate the same creation number and dimensions
// with a different header. A matching slot alone cannot authorize reuse.
const current=a.UMSX_BoardHandle(slot);
const header=a.UMSX_BoardKey(current);
boards.get(current).tint='blue';
table[header+'tint']='blue';
a.UMSX_BoardIO(false);
assert.equal(boards.get(a.UMSX_BoardHandle(slot)).tint,'red');
assert.equal(boards.size,1);
const originalBank={...bank};
id=a.UMSX_BoardHandle(slot);
a.UMSX_BoardItemSetSortValue(id,2,1,0);
a.UMSX_BoardItemSetSortValue(id,2,2,-45);
a.UMSX_BoardSort(id,1,true,1);
a.UMSX_BoardSort(id,1,true,0);
a.UMSX_BoardSort(id,2,false,0);
a.UMSX_BoardSetState(id,[1,2],0,true);
a.c_boardStateShowing=0;
a.UMSX_libNtve_gf_ShowHideLeaderboard(id,false,[2]);
a.UMSX_BoardSetState(id,[1],3,false);
a.UMSX_BoardMinimizeSetState(id,[1],true);
a.UMSX_BoardIO(true);
assert.equal(bank.BD1_sorts,2);
for(let cycle=0;cycle<100;cycle++){
 a.UMSX_BoardSetState(id,[2],4,true);
 a.UMSX_BoardItemSetSortValue(id,2,1,555);
 a.UMSX_BoardSort(id,2,false,9);
 if(cycle%2===0)a.UMSX_BoardDestroy(id);
 a.UMSX_BoardIO(false);
 id=a.UMSX_BoardHandle(slot);
 assert.deepEqual(boards.get(id),{cols:2,rows:2,title:'Original',tint:'red',
  'score2,1':0,'score2,2':-45,sort0:[2,false],sort1:[1,true],
  'flag2,0':true,'flag1,0':false,'flag2,3':false,min2:true});
 assert.equal(boards.size,1);
}
for(const key of Object.keys(bank)) delete bank[key];
Object.assign(bank,originalBank);
a.UMSX_BoardIO(false);
assert.deepEqual(boards.get(a.UMSX_BoardHandle(slot)),{cols:2,rows:2,title:'Original',tint:'red'});
assert.equal(a.uxSkipped,0);
console.log('PASS board state x100 with remapped seats, zero and negative scores, sort priorities and inherited defaults');

// A fresh party can create the same two boards in the opposite order.
for (const key of Object.keys(bank)) delete bank[key];
a.UMSX_BoardDestroy(a.UMSX_BoardHandle(1));
const waves=a.UMSX_BoardCreate(2,2,'Waves','red');
const kills=a.UMSX_BoardCreate(3,17,'Kills','red');
a.UMSX_BoardItemSetText(waves,1,-1,'4');
a.UMSX_BoardItemSetText(kills,1,-1,'31');
a.UMSX_BoardShowAll(true,[1,2]);
a.UMSX_BoardIO(true);
for(let cycle=0;cycle<100;cycle++){
 for (const pos of [1,2]) a.UMSX_BoardDestroy(a.UMSX_BoardHandle(pos));
 table['UMS.board.birth']=bank.BD1_birth-1;
 a.UMSX_BoardCreate(3,17,'Kills','red');
 a.UMSX_BoardCreate(2,2,'Waves','red');
 a.UMSX_BoardShowAll(false,[1,2]);
 a.UMSX_BoardIO(false);
 assert.equal(boards.size,2);
 for(const [pos,title,value] of [[1,'Waves','4'],[2,'Kills','31']]){
   const handle=a.UMSX_BoardHandle(pos), board=boards.get(handle);
   assert.equal(board.title,title);
   assert.deepEqual(board['Text1,-1'],[value]);
   a.UMSX_BoardItemSetText(handle,1,-1,'next');
   assert.deepEqual(board['Text1,-1'],['next']);
 }
 assert.deepEqual(visible,{1:true,2:true});
}
console.log('PASS reordered scoreboard creation, repeated rollback and continuation x100');

// Same allocation, same tint, different text. A future background must
// disappear on rollback even for an already materialized cell.
for(const key of Object.keys(bank)) delete bank[key];
id=a.UMSX_BoardHandle(1);
a.UMSX_BoardSetName(id,"","red");
a.UMSX_BoardIO(true);
for(let cycle=0;cycle<100;cycle++){
 a.UMSX_BoardSetName(id,"Wave 8","red");
 if(cycle%2)a.UMSX_BoardItemSetBackgroundColor(id,1,-1,"green");
 a.UMSX_BoardIO(false);
 id=a.UMSX_BoardHandle(1);
 assert.equal(boards.get(id).title,"");
 assert(!("bg1,-1" in boards.get(id)));
}
for(const key of Object.keys(bank)) delete bank[key];
a.UMSX_BoardItemSetBackgroundColor(id,1,-1,0);
a.UMSX_BoardSetName(id,"Wave 9","blue");
a.UMSX_BoardIO(true);
for(let cycle=0;cycle<100;cycle++){
 a.UMSX_BoardItemSetBackgroundColor(id,1,-1,77);
 a.UMSX_BoardSetName(id,"Wave 10",cycle%2?"blue":"red");
 a.UMSX_BoardIO(false);
 id=a.UMSX_BoardHandle(1);
 assert.equal(boards.get(id).title,"Wave 9");
 assert.equal(boards.get(id).tint,"blue");
 assert.equal(boards.get(id)["bg1,-1"],0);
}
console.log("PASS title, tint, absent background and explicit zero over 200 rollbacks");
