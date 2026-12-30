// Run with no arguments to exercise the templates, or pass MapScript.galaxy
// to use the generated families and check the packed worker hooks as well.
// Only the UI, bank, and public field passes are simulated.
import fs from "node:fs";
import vm from "node:vm";
import assert from "node:assert/strict";

function fixture() {
    const read = name => fs.readFileSync(
        new URL("../ums_scenario/galaxy/" + name + ".galaxy", import.meta.url), "utf8");
    const key = "A" + "1".repeat(16);
    const child = (live, address, field = "0") =>
        "if (!UMSF50_OrderedChild(umsRowPass,panel,umsRow" + live + "," + address +
        "," + field + ",c_triggerControlTypeLabel," + (field === "0") + ")) { return false; }";
    const index = id => JSON.stringify(id) + '+"_"+IntToString(umsRowSeat)';
    const columns = [child("Present", index(key + "m1"))];
    for (const [i, field] of ["plain", "accent"].entries()) {
        const address = index("A" + String(i + 2).repeat(16));
        const cell = field + "[umsRowSeat]";
        columns.push(child("Present", address, cell),
            'if (umsRowPass==2) { ' + cell + '=DataTableGetInt(true,"UMS.ordered."+' + address + '); }');
    }
    const family = read("PlayerRows54")
        .replace("@headers", child("Live", JSON.stringify(key + "m0")))
        .replace("@columns", columns.join("\n"))
        .replaceAll("@owner", "panel").replaceAll("@first", "plain")
        .replaceAll("@key", key).replaceAll("@width", "6")
        .replaceAll("@worker", "24").replaceAll("@capacity", "10");
    assert.doesNotMatch(family, /@\w+/);
    return read("OrderedWindow50") + "\n" + family;
}

const packed = process.argv[2];
const source = packed ? fs.readFileSync(packed, "utf8") : fixture();
const compact = source.replace(/\/\/[^\r\n]*/g, '').replace(/\s+/g,'');
function extract(name) {
  const pattern = new RegExp('\\bbool\\s+'+name+'\\s*\\([^)]*\\)\\s*\\{','g');
  const matches = Array.from(source.matchAll(pattern));
  assert.equal(matches.length,1,'expected one definition of '+name);
  let start=matches[0].index, body=start+matches[0][0].length;
  let depth=1;
  for(let i=body;i<source.length;i++) {
    if(source.slice(i,i+2)==='//'){ i=source.indexOf('\n',i); assert.ok(i>=0); continue; }
    if(source[i]==='{') depth++;
    if(source[i]==='}' && --depth===0) {
      return source.slice(start,i+1)
        .replace(/^bool\b/,'function')
        .replace(/\b(?:bool|int|string)\s+(?=\w+\s*[,\)])/g,'')
        .replace(/\b(?:bool|int|string)\s+(?=\w+\s*[;=])/g,'let ');
    }
  }
  throw Error('Unclosed '+name);
}
function must(re,s) { const m=s.match(re); assert.ok(m,String(re)); return m[1]; }
const keys=Array.from(source.matchAll(/\bbool\s+UMSF54_PlayerRows(A[\da-f]{16})\s*\([^)]*\)\s*\{/g),m=>m[1]);
assert.ok(keys.length,'No PlayerRows54 in delivered script');
for(const key of keys) {
  const name='UMSF54_PlayerRows'+key;
  const rows=extract(name), cells=extract('UMSF54_PlayerCells'+key);
  const scope=rows.replace(/\s+/g,''), body=cells.replace(/\s+/g,'');
  const owner=must(/umsRowLive=(\w+)>0/,scope);
  const width=+must(/umsRowSeat<(\d+)\)/,scope);
  const worker=+must(/"owner"\)==(\d+)/,scope);
  const capacity=+must(/umsRowFrames>(\d+)/,scope);
  const headers=Array.from(body.matchAll(/umsRowLive,"(A[\da-f]{16}m\d+)",0,/g),m=>m[1]);
  const privateKey=must(/umsRowPresent,"(A[\da-f]{16}m\d+)"\+/,body);
  const columns=Array.from(body.matchAll(/umsRowPresent,"(A[\da-f]{16})"\+"_"\+IntToString\(umsRowSeat\),(\w+)\[umsRowSeat\],/g),m=>({key:m[1],field:m[2]}));
  assert.ok(headers.length && columns.length && width>=2 && width<=30);
  for(const [i,prefix] of [...headers,privateKey].entries()) {
    assert.equal(prefix,key+'m'+i);
    if (!packed) continue;
    const tag='DataTableSetInt(true,"UMS.ordered."+"'+prefix+'"';
    assert.equal(compact.split(tag).length,2,'missing or duplicate worker tag '+tag);
  }
  if (packed) for(let i=0;i<4;i++){
    const ret=compact.includes('boolUMSF54_OrderIssue(')?'UMSF54_OrderIssue('+i+',"'+name+'")':'false';
    assert.equal(compact.split('if(!'+name+'('+i+')){return'+ret+';}').length,2);
  }
  if(compact.includes('stringUMSX_TableKey(')){
    const def=compact.slice(compact.indexOf('stringUMSX_TableKey(')).split('indexKey="UMS.table."')[0];
    assert.match(def,/StringSub\(name,1,3\)=="UMS".*\{returnname;\}/);
  }
  if (packed) assert.ok(compact.includes('UMSW_Park('+worker+',1,'));
  const kind=7, vacant=-1, tag='UMS.ordered.';
  let bank,world,journal,registry,top=0,born=0,retired=0;
  let validLayout=true, failWindow=false, failChild=false;
  const ctx=vm.createContext({
    c_invalidDialogControlId:vacant,c_invalidDialogId:vacant,c_triggerControlTypeLabel:kind, IntToString:String,
    UMS_SaveInt:(k,n)=>bank[k]=n, UMS_LoadInt:k=>bank[k]??0, UMS_LoadBool:k=>!!bank[k],
    UMSF49_WindowRecord:k=>k===key && typeof bank[k+'Live']==='boolean',
    libA55E0401_gf_GuiGet:k=>validLayout && k==='layoutdialog_'+key?'0 absolute':'bad',
    UMSX_TableKey:k=>{assert.ok(k.startsWith("UMS"));return k;},
    DataTableSetInt:(_,k,id)=>journal.set(k,id),DataTableGetInt:(_,k)=>journal.get(k)??0,
    DataTableValueExists:(_,k)=>journal.has(k),DataTableSetString:()=>{},
    DialogIsFullscreen:()=>false,DialogGetRelativeDialog:()=>0,
    DialogControlGetDialog:id=>world.get(id)?.owner,DialogControlGetType:id=>world.get(id)?.kind,
    UMS_RegisterControl:(k,id)=>registry.set(k,id),UMS_RegisterDialog:(k,id)=>registry.set(k,id),
    UMSL47_ForgetControl:()=>{},UMSX_StockPosition47:id=>assert.ok(world.has(id)),
    UMSF49_ResolveWindow:k=>{assert.equal(k,key);if(failWindow)return 0; const id=++top;registry.set(k,id);return id;},
    UMSX_DialogDestroy:id=>{assert.equal(ctx[owner],id);retired++;for(const [n,ui] of world)if(ui.owner===id)world.delete(n);},
    UMSX_DialogControlCreate:(owner,kind)=>{if(failChild)return 0;const id=++top;world.set(id,{owner,kind});born++;return id;},
    UMSX_Control:(k,id,save)=>{const ui=world.get(id);assert.ok(ui);if(save)bank[k+'Payload']=ui.text;else ui.text=bank[k+'Payload'];},
    UMSX_CheckStock47:(k,id)=>assert.equal(world.get(id).text,bank[k+'Payload']),
    UMSF49_SeatRecord:(k,id,parent,type,before,rec)=>rec===type+2 && typeof bank[k+'Payload']==='string'
      && (before || (world.get(id)?.owner===parent && world.get(id)?.kind===type && world.get(id)?.text===bank[k+'Payload'])),
  },{codeGeneration:{strings:false,wasm:false}});
  vm.runInContext([extract('UMSF50_OrderedChild'),cells,rows].join('\n'),ctx,{timeout:1000});
  const pass=n=>vm.runInContext(name+'('+n+')',ctx,{timeout:1000});
  function* members(seats){
    if(seats===null)return;
    for(const k of headers)yield {k};
    for(const i of seats) {
      yield {k:privateKey+'_'+i};
      for(const col of columns)yield {k:col.key+'_'+i,i,field:col.field};
    }
  }
  function seed(seats,suffix='new') {
    world=new Map();journal=new Map();registry=new Map();ctx[owner]=seats===null?vacant:++top;
    for(const c of columns)ctx[c.field]=Array(width).fill(vacant);
    for(const {k,i,field} of members(seats)){
      const id=ctx.UMSX_DialogControlCreate(ctx[owner],kind);
      world.get(id).text=k+suffix;
      if(field)ctx[field][i]=id;else journal.set(tag+k,id);
    }
  }
  // Named columns also have a normal field serializer. The child journal
  // alone writes and restores the anonymous headers and name cells.
  function publicPass(save){
    for(const col of columns)for(let i=0;i<width;i++){
      const id=ctx[col.field][i],k=col.key+'_'+i;
      if(save)bank[k+'Raw48']=id>0?kind+2:1;
      if(id>0)ctx.UMSX_Control(k,id,save);
    }
  }
  function capture(seats){
    seed(seats,'saved');
    bank={[key+'Live']:seats!==null,UW18Count:seats===null?1:0};
    if(seats===null)Object.assign(bank,{UW18_1_owner:worker,UW18_1_step:1});
    assert.equal(pass(0),true);publicPass(true);
    assert.equal(bank[key+'Rows54'],1+(seats??[]).reduce((a,p)=>a|(1<<p),0));
    return {...bank};
  }
  function restore(snapshot,seats){
    bank={...snapshot};
    const before=[born,retired];
    assert.equal(pass(1),true,'preflight');assert.deepEqual([born,retired],before);
    assert.equal(pass(2),true,'allocation');
    publicPass(false);
    assert.equal(pass(3),true,'readback');
    assert.equal(ctx[owner]>0,seats!==null);
    const expected=Array.from(members(seats));
    assert.deepEqual([...world.values()].map(v=>v.text),expected.map(m=>m.k+'saved'),'wrong draw order or payload');
    for(const {k,field,i} of expected){
      const id=field?ctx[field][i]:journal.get(tag+k);
      assert.equal(world.get(id)?.owner,ctx[owner]);
      assert.equal(world.get(id)?.text,k+'saved');
      if(field) assert.equal(registry.get(k),id);
    }
    for(const {field} of columns)for(let i=0;i<width;i++)assert.equal(ctx[field][i]>0,!!seats?.includes(i));
  }

  // null means the initial worker is waiting. [] means it built the headings
  // with no active players. The banks and expected child sets must differ.
  const roster = [...new Set([1, 3, width - 1].filter(i => i < width))];
  const saved = capture(roster), empty = capture(null), zero = capture([]);

  seed(null);restore(saved,roster);
  const old=ctx[owner],stamp=born;restore(saved,roster);assert.equal(ctx[owner],old);assert.equal(born,stamp);
  seed([2,3].filter(i=>i<width));const mismatch=ctx[owner];restore(saved,roster);assert.notEqual(ctx[owner],mismatch);
  restore(zero,[]);restore(saved,roster);restore(empty,null);restore(empty,null);restore(saved,roster);
  const unchanged=[born,retired,ctx[owner]];
  let corruptions=0;
  // Corrupt snapshots must fail before any allocation or destruction.
  function reject(snapshot,patch){
    bank={...snapshot,...patch};assert.equal(pass(1),false,JSON.stringify(patch));
    assert.deepEqual([born,retired,ctx[owner]],unchanged);corruptions++;
  }
  reject(saved,{[key+'Rows54']:0});reject(saved,{[key+'Rows54']:1+(1<<width)});
  reject(saved,{[key+'Live']:false});reject(saved,{[headers[0]+'Raw48']:1});
  reject(saved,{[privateKey+'_1Payload']:null});reject(saved,{[columns[0].key+'_1Raw48']:1});
  reject(saved,{[columns[0].key+'_0Raw48']:kind+2});
  reject(saved,{UW18Count:1,UW18_1_owner:worker,UW18_1_step:1});
  reject(saved,{UW18Count:capacity+1});reject(empty,{UW18_1_step:2});
  reject(empty,{UW18Count:2,UW18_2_owner:worker,UW18_2_step:1});
  validLayout=false;reject(saved,{});validLayout=true;
  bank={...saved};const id=ctx[columns[0].field][1];
  world.get(id).owner=-7;assert.equal(pass(3),false);assert.equal(pass(0),false);
  seed(null);failWindow=true;assert.equal(pass(2),false);failWindow=false;
  seed(null);failChild=true;assert.equal(pass(2),false);failChild=false;
  console.log(JSON.stringify({ok:true,owner,width,worker,headers:headers.length,columns:columns.map(c=>c.field),corruptions,born,retired,checks:['late','repeat','roster-change','no-active','parked','wrong-owner','factory-failure']}));
}