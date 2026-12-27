// A field holding an alias of a dynamic area cannot be restored by bounds
// alone. Discover closed reference components over array cells, function
// results and short-lived temporaries. Any escape poisons the whole component.
function umsShapeFamilies(file,source) {
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>source.slice(n.pos,n.end).trim();
    const records=new Map(), defs=new Map(), names=new Set(), roots=new Map();
    const groups=new Map(), refs=new Map(), locals=new Map(), helpers=new Map();
    const calls=new Map(), strings=new Set(), shadows=new Set();
    function item(id,kind,name) {
        const node={id,kind,name,links:new Set(),incoming:new Set(),uses:[],forms:new Set(),
                    needs:new Set(),calls:new Set(),bad:false};
        groups.set(id,node);
        return node;
    }
    function join(a,b) {
        a.links.add(b);
        b.links.add(a);
    }
    for(const stmt of file.statements) {
        if(tag(stmt)==="StructDeclaration") records.set(spell(stmt.name),stmt.members);
        if(tag(stmt)==="FunctionDeclaration" && stmt.body) {
            const id=spell(stmt.name);
            if(defs.has(id)) return [];
            defs.set(id,stmt);
            if(spell(stmt.type)==="region") helpers.set(id,item("result:"+id,"result",id));
        }
    }
    if(!helpers.size || ["RegionRect","RegionCircle"].some(n=>defs.has(n))) return [];
    function array(root,path,type) {
        if(!/^region\s*\[[^\]]+\]$/.test(spell(type))) return;
        const key=path+"[]";
        if(!roots.has(root)) roots.set(root,[]);
        roots.get(root).push(item(key,"field",key));
    }
    for(const stmt of file.statements) {
        if(tag(stmt)!=="VariableDeclaration" || stmt.initializer) continue;
        const name=spell(stmt.name);
        if(names.has(name)) return [];
        names.add(name);
        array(name,name,stmt.type);
        for(const m of records.get(spell(stmt.type))||[])
            if(!m.initializer) array(name,name+"."+spell(m.name),m.type);
    }
    if(!roots.size) return [];
    function owner(n) {
        while(n && tag(n)!=="FunctionDeclaration") n=n.parent;
        return n;
    }
    // A reference used after a yield would need its own identity in the
    // worker plan. Accept only a single dominating assignment per iteration.
    for(const [name,fn] of defs) {
        const scoped=new Map();
        for(const d of fn.body.statements) {
            if(tag(d)!=="VariableDeclaration" || d.initializer || spell(d.type)!=="region") continue;
            const key=spell(d.name);
            const tmp=item(name+":"+key,"local",key);
            tmp.decl=d;tmp.fn=fn;
            scoped.set(key,tmp);
        }
        if(scoped.size) locals.set(fn,scoped);
    }
    const localNames = new Set([...locals.values()].flatMap(scope=>[...scope.keys()]));
    const returns=[];
    umsEveryNode(file,n=>{
        const p=n.parent;
        if(tag(n)==="StringLiteral") strings.add(spell(n).slice(1,-1));
        if(tag(n)==="CallExpression" && locals.size) {
            const fn=owner(n);
            if(locals.has(fn)) {
                if(!calls.has(fn)) calls.set(fn,[]);
                calls.get(fn).push(n);
            }
        }
        if(tag(n)==="ReturnStatement") {
            const fn=owner(n);
            const entry=fn && helpers.get(spell(fn.name));
            if(entry) returns.push([entry,n.expression]);
        }
        if(tag(n)!=="Identifier") return true;
        const key=spell(n);
        if(helpers.has(key)) {
            const h=helpers.get(key);
            if(tag(p)==="CallExpression" && p.expression===n) refs.set(p,h);
            else if(tag(p)!=="FunctionDeclaration" || p.name!==n) h.bad=true;
        }
        if(roots.has(key)) {
            if(tag(p)==="VariableDeclaration" && p.parent===file && p.name===n) return true;
            if(tag(p)==="PropertyAccessExpression" && p.name===n) return true;
            const base=tag(p)==="PropertyAccessExpression" && p.expression===n?p:n;
            const path=n===base?key:key+"."+spell(base.name);
            const target=groups.get(path+"[]");
            if(target) {
                if(tag(base.parent)==="ElementAccessExpression" && base.parent.expression===base)
                    refs.set(base.parent,target);
                else target.bad=true;
            } else if(n===base) shadows.add(key);
        }
        if(localNames.has(key)) {
            const tmp=locals.get(owner(n))?.get(key);
            if(tmp && n!==tmp.decl.name) refs.set(n,tmp);
        }
        return true;
    });
    for(const id of shadows) for(const node of roots.get(id)) node.bad=true;
    for(const name of strings) if(helpers.has(name)) helpers.get(name).bad=true;
    function assign(target,rhs) {
        if(!rhs) {target.bad=true;return;}
        if(spell(rhs)==="null") return;
        const src=refs.get(rhs);
        if(src) {join(src,target);target.incoming.add(src);return;}
        if(target.kind==="field" && tag(rhs)==="CallExpression" && tag(rhs.expression)==="Identifier") {
            const ctor=spell(rhs.expression);
            if((ctor==="RegionRect" && rhs.arguments.length===4) ||
               (ctor==="RegionCircle" && rhs.arguments.length===2)) {
                target.forms.add(ctor);
                return;
            }
        }
        target.bad=true;
    }
    for(const [h,rhs] of returns) assign(h,rhs);
    for(const [ref,node] of refs) {
        const p=ref.parent;
        if(tag(p)==="BinaryExpression") {
            const op=spell(p.operatorToken), other=refs.get(p.left===ref?p.right:p.left);
            if(op==="=" && tag(p.parent)==="ExpressionStatement" && p.parent.expression===p) {
                if(p.left===ref) {
                    if(node.kind==="local") {
                        if(node.writer) node.bad=true;
                        node.writer=p.parent;
                    }
                    assign(node,p.right);
                    continue;
                }
                if(other) {
                    if(node.kind==="local") node.uses.push(ref);
                    continue;
                }
            }
            if(["==","!="].includes(op) && other) {
                join(node,other);
                if(node.kind==="local") node.uses.push(ref);
                continue;
            }
        }
        if(node.kind==="local") node.uses.push(ref);
        if(tag(p)==="ReturnStatement") {
            const fn=owner(p);
            if(!fn || !helpers.has(spell(fn.name))) node.bad=true;
            continue;
        }
        const read=umsShapeRead(ref,spell,tag);
        if(read===null || (!read && tag(p)==="CallExpression" && defs.has(spell(p.expression)))) node.bad=true;
        else if(read) node.needs.add(read);
    }
    function temporary(tmp) {
        const stmt=tmp.writer;
        if(!stmt || tag(stmt.parent)!=="Block") return false;
        let last=stmt.end;
        for(const use of tmp.uses) {
            if(use.pos<stmt.end || use.end>stmt.parent.end) return false;
            // A back edge can cross a later suspension before reading
            // this same local again without re-running the assignment.
            for(let block=use.parent;block && block!==stmt.parent;block=block.parent)
                if(["WhileStatement","ForStatement","DoStatement","DoWhileStatement"].includes(tag(block))) return false;
            last=Math.max(last,use.end);
        }
        for(const c of calls.get(tmp.fn)||[]) if(c.pos>=stmt.end && c.pos<last) {
            if(tag(c.expression)!=="Identifier") return false;
            tmp.calls.add(spell(c.expression));
        }
        return true;
    }
    const seen=new Set(), result=[];
    for(const seed of helpers.values()) {
        if(seen.has(seed)) continue;
        const component=[], pending=[seed];
        while(pending.length) {
            const n=pending.pop();
            if(seen.has(n)) continue;
            seen.add(n);component.push(n);
            for(const link of n.links) pending.push(link);
        }
        const fields=component.filter(n=>n.kind==="field").map(n=>n.name).sort();
        if(fields.length<2 || component.some(n=>n.bad || (n.kind==="local" && !temporary(n)))) continue;
        const collect=attr=>[...new Set(component.flatMap(n=>[...n[attr]]))].sort();
        const forms=collect("forms");
        if(forms.length!==1) continue;
        const reached=new Set(component.filter(n=>n.forms.size));
        for(let i=0;i<component.length;i++) {
            const prev=reached.size;
            for(const node of component) if([...node.incoming].some(src=>reached.has(src))) reached.add(node);
            if(prev===reached.size) break;
        }
        if(reached.size===component.length) result.push([forms[0],fields,collect("needs"),collect("calls")]);
    }
    return result;
}
