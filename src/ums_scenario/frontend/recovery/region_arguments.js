// A library-style async action can hand a startup region to a worker via
// a global. Preserve the region identity, including an unused null slot.
function umsRegionArguments(file,text,startup,shapes,forwarded) {
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>text.slice(n.pos,n.end).trim();
    const owners=new Set(startup.filter(r=>r[2]).map(r=>r[0]));
    const geometry=new Map(shapes.filter(([,form])=>form==="RegionRect" || form==="RegionCircle")
        .map(([key,form])=>[key,form]));
    const globals=new Map(), funcs=new Map(), escaped=new Set(), calls=new Map();
    for(const n of file.statements) {
        if(tag(n)==="VariableDeclaration" && spell(n.type)==="region" && !n.initializer)
            globals.set(spell(n.name),n.name);
        if(tag(n)==="FunctionDeclaration" && n.body) {
            if(funcs.has(spell(n.name))) return [];
            funcs.set(spell(n.name),n);
        }
    }
    if((!owners.size && !geometry.size) || !globals.size) return [];
    function nodes(root,visit) {
        const stack=[root];
        while(stack.length) {
            const n=stack.pop();
            sdk_utils.forEachChild(n,c=>{stack.push(c);});
            if(visit(n)===false) return false;
        }
        return true;
    }
    const requirements=new Map();
    const reader=(id,ref)=>{
        // For a copy by geometry a consumer may use only proved read-only
        // arguments. Keep helper obligations separate from the owner calls.
        if(geometry.size) {
            const need=umsShapeRead(ref,spell,tag);
            if(need===null) return false;
            if(need==="") return tag(ref.parent)!=="CallExpression" || !funcs.has(spell(ref.parent.expression));
            if(!requirements.has(id)) requirements.set(id,new Set());
            requirements.get(id).add(need);
            return true;
        }
        const p=ref.parent;
        if(tag(p)!=="CallExpression" || p.arguments[0]!==ref) return false;
        const fn=spell(p.expression);
        return ["RegionGetCenter","RegionRandomPoint","RegionGetBoundsMin","RegionGetBoundsMax"].includes(fn)
            && p.arguments.length===1 && !funcs.has(fn);
    };
    function enclosing(n) {
        while(n && tag(n)!=="FunctionDeclaration") n=n.parent;
        return n;
    }
    const writers=new Map(), rejected=new Set();
    nodes(file,n=>{
        if(tag(n)==="StringLiteral") escaped.add(spell(n).slice(1,-1));
        if(tag(n)!=="Identifier") return;
        const id=spell(n),p=n.parent;
        if(funcs.has(id)) {
            if(tag(p)==="CallExpression" && p.expression===n) {
                if(!calls.has(id)) calls.set(id,[]);
                calls.get(id).push(p);
            } else if(tag(p)!=="FunctionDeclaration" || p.name!==n) escaped.add(id);
        }
        if(!globals.has(id) || n===globals.get(id) || reader(id,n)) return;
        if(tag(p)==="BinaryExpression" && p.left===n && spell(p.operatorToken)==="=" &&
           tag(p.parent)==="ExpressionStatement" && tag(p.right)==="Identifier" && !writers.has(id)) {
            writers.set(id,p.right);
            return;
        }
        if(tag(p)==="VariableDeclaration" && p.initializer===n && spell(p.type)==="region") {
            const owner=enclosing(p);
            if(owner && p.parent===owner.body && nodes(owner.body,r=>
                tag(r)!=="Identifier" || r===p.name || spell(r)!==spell(p.name) || reader(id,r))) return;
        }
        rejected.add(id);
    });
    const output=[];
    for(const [id,rhs] of writers) {
        const fn=enclosing(rhs);
        if(!fn || rejected.has(id)) continue;
        const name=spell(fn.name), sites=calls.get(name), param=spell(rhs);
        if(!sites?.length || escaped.has(name)) continue;
        const slot=fn.parameters.findIndex(v=>spell(v.type)==="region" && spell(v.name)===param);
        if(slot<0 || !nodes(fn.body,r=>tag(r)!=="Identifier" || spell(r)!==param || r===rhs)) continue;
        const targets=new Set();
        if(!sites.every(site=>{
            if(site.arguments.length!==fn.parameters.length) return false;
            let root=site.arguments[slot], suffix="";
            while(["PropertyAccessExpression","ElementAccessExpression"].includes(tag(root))) {
                suffix=(tag(root)==="ElementAccessExpression"?"[]":"."+spell(root.name))+suffix;
                root=root.expression;
            }
            const key=spell(root)+suffix;
            if(!owners.has(key) && !geometry.has(key)) return false;
            if(tag(root)!=="Identifier") return false;
            const caller=enclosing(site);
            if(!caller || !nodes(caller,r=>!["Parameter","ParameterDeclaration","VariableDeclaration"].includes(tag(r)) ||
                !r.name || spell(r.name)!==spell(root))) return false;
            targets.add(key);
            return true;
        })) continue;
        const refs=[...targets].sort(), needs=[...(requirements.get(id)||[])].sort();
        if(!needs.length && refs.every(x=>owners.has(x))) {
            output.push([id,name,refs]);
        } else if(refs.every(x=>geometry.has(x) && geometry.get(x)===geometry.get(refs[0]))) {
            forwarded.push([id,name+"/"+fn.parameters.length+"/"+slot,refs,needs]);
        }
    }
    return output;
}
