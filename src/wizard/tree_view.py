"""Self-contained local browser. Source files are data, never executable code."""
import json

TEMPLATE = """<!DOCTYPE html><html lang="en"><meta charset="utf-8">
<title>UMS · Galaxy tree</title>
<style>
*{box-sizing:border-box}body{margin:0;background:#111318;color:#f1f3f6;font:15px system-ui}
main{display:grid;grid-template-columns:26% 38% 36%;height:100vh}section{overflow:auto;padding:16px;border-right:1px solid #383d48}
h1{font-size:19px;color:#58d6b2}input,button,select{display:block;width:100%;text-align:left;background:#1b1e25;color:inherit;border:0;padding:9px;margin:2px 0;overflow-wrap:anywhere}
button:hover,button.active{background:#285047}summary,button{cursor:pointer}details{margin-left:12px}summary{padding:5px;color:#58d6b2}
pre{font:13px/1.6 Consolas,monospace;white-space:pre-wrap;overflow-wrap:anywhere}mark{color:white;background:#29544b}
small{color:#a7adbb}#notice{color:#f17474}
</style><main><section><h1>Galaxy · Trigger tree</h1><select id="file" aria-label="Source file"></select><div id="notice"></div><small id="stats"></small>
<input id="q" placeholder="Find handler, event or call"><div id="list"></div></section>
<section><h1 id="title"></h1><div id="events"></div><div id="tree"></div></section>
<section><h1 id="where">Source</h1><div id="type"></div><div id="flow"></div><div id="warnings"></div><pre id="code"></pre></section></main>
<script type="application/json" id="payload">PAYLOAD</script>
<script>
const files=JSON.parse(document.getElementById('payload').textContent);
const select=document.getElementById('file');
files.forEach((f,i)=>select.add(new Option(f.file,i)));
select.onchange=()=>render(files[select.selectedIndex]);
render(files[0]);
function render(data){
const {nodes,functions,calls,triggers,errors}=data.tree, $=id=>document.getElementById(id);
const sem=data.tree.semantic||{},types=new Map(sem.types||[]),refs=new Map(),edges=new Map(),warnings=new Map();
for(const [id,file,line,name] of sem.references||[])refs.set(id,[file,line,name]);
for(const [id,to,kind] of data.tree.flow?.edges||[]){
if(!edges.has(id))edges.set(id,[]);edges.get(id).push([kind,to])}
for(const [name,ids] of sem.unresolved||[])for(const id of ids)warnings.set(id,['Unresolved name · '+name]);
for(const [id,line,msg] of [...(sem.diagnostics||[]),...(sem.uncertain||[])]){

if(!warnings.has(id))warnings.set(id,[]);warnings.get(id).push(msg)}
$('q').value='';for(const id of ['events','tree','code','title','type','flow','warnings'])$(id).replaceChildren();
const source=Array.from(data.text), lines=data.text.split(String.fromCharCode(10)), children=new Map(), roots=[];
const labels=functions.map(f=>[f[2]]), registered=new Map();
nodes.forEach((n,i)=>{if(n[3]==='FunctionDeclaration' && n[4]>=0)roots[n[4]]=i;
if(!children.has(n[2]))children.set(n[2],[]);children.get(n[2]).push(i)});
for(const c of calls)labels[c[2]].push(c[3]);
for(const t of triggers)if(t.callback)registered.set(t.callback,t.handle);
const events=functions.map(f=>triggers.filter(t=>t.callback===f[2] || (t.handle && t.handle===registered.get(f[2]))));
events.forEach((a,i)=>a.forEach(t=>labels[i].push(t.name,...t.args)));
$('notice').textContent=errors.join(' · ');
$('stats').textContent=functions.length+' functions · '+calls.length+' calls · '+types.size+' typed nodes · '+(sem.diagnostics||[]).length+' review notes · '+(sem.unresolved||[]).length+' unresolved names · '+(sem.uncertain||[]).length+' uncertain';
function item(parent,tag,text){const el=document.createElement(tag);el.textContent=text;parent.append(el);return el}
function show(i){const n=nodes[i],line=n[5];$('where').textContent=data.file+' · '+line;$('code').replaceChildren();
const ref=refs.get(i);
$('type').textContent=[types.get(i),ref && (ref[2]+' → '+ref[0]+(ref[0]==='<catalog>'?'':' · '+ref[1]))].filter(Boolean).join('   /   ');
$('flow').replaceChildren();
for(const [kind,to] of edges.get(i)||[]) {
if(to===-1)item($('flow'),'small',kind+' → exit');
else item($('flow'),'button',kind+' → line '+nodes[to][5]).onclick=()=>show(to)}
$('warnings').textContent=(warnings.get(i)||[]).join(' · ');
for(let j=Math.max(1,line-6);j<=Math.min(lines.length,line+28);j++)
item($('code'),j===line?'mark':'span',j+'  '+lines[j-1]+String.fromCharCode(10))}
function branch(parent,i,depth){const n=nodes[i],kids=children.get(i)||[],desc=n[5]+'   '+n[3]+(types.has(i)?' · '+types.get(i):'')+(warnings.has(i)?' ⚠':'')+'  '+source.slice(n[0],Math.min(n[1],n[0]+54)).join('');
if(!kids.length){item(parent,'button',desc).onclick=()=>show(i);return}
const d=item(parent,'details','');item(d,'summary',desc).onclick=()=>show(i);
d.ontoggle=()=>{if(d.open && d.childElementCount===1)kids.forEach(k=>branch(d,k,depth+1))};d.open=depth<2}
function openFn(i){$('title').textContent=functions[i][2];$('tree').replaceChildren();$('events').replaceChildren();
events[i].forEach(t=>item($('events'),'button',t.line+'  '+t.name+'('+t.args.join(', ')+')').onclick=()=>show(roots[t.owner]??0));
branch($('tree'),roots[i],0);show(roots[i])}
function filter(){const term=$('q').value.toLowerCase();$('list').replaceChildren();
functions.forEach((f,i)=>{if(labels[i].some(s=>s.toLowerCase().includes(term)))item($('list'),'button',(registered.has(f[2])?'◆  ':'')+f[2]).onclick=()=>openFn(i)})}
$('q').oninput=filter;filter();if(functions.length)openFn(Math.max(0,functions.findIndex(f=>registered.has(f[2]))))
}
</script></html>"""


def write_tree(output, documents):
    data = json.dumps(documents,ensure_ascii=False,separators=(",",":"))
    with output.open("x", encoding="utf-8") as out:
        out.write(TEMPLATE.replace("PAYLOAD",data.replace("<",r"\u003c")))
