// Gather typed declaration and allocation facts from the same parsed project.
// No map functions are evaluated. Never infer ownership from a field's label.
function umsState(file, text) {
    const tag = n => n && sdk_utils.getKindName(n.kind);
    const spell = n => text.slice(n.pos,n.end).trim();
    const globals = [], aliases = [], records = [], locals = Object.create(null);
    function declaration(n) {
        let t = n.type;
        const dims = [];
        while (tag(t)==="ArrayType") {
            dims.unshift(spell(t.size));
            t = t.elementType;
        }
        return [spell(n.name),spell(t),dims,n.line+1];
    }
    for (const n of file.statements) {
        switch (tag(n)) {
            case "TypedefDeclaration": aliases.push(declaration(n)); break;
            case "StructDeclaration": records.push([spell(n.name),n.members.map(declaration)]); break;
            case "VariableDeclaration":
                if (!n.modifiers?.some(m=>tag(m)==="ConstKeyword")) globals.push(declaration(n));
                break;
            case "FunctionDeclaration":
                for (const v of [...n.parameters,...(n.body?.statements || [])]) {
                    if (tag(v)!=="ParameterDeclaration" && tag(v)!=="VariableDeclaration") continue;
                    const [,type]=declaration(v);
                    locals[type]=(locals[type] || 0)+1;
                }
        }
    }
    const literalHandles = umsLiteralHandles(file,text,globals);
    return {globals,aliases,records,locals,literalHandles,dispatch:umsDispatch(file,text,globals),unitHandles:umsUnitHandles(file,text,globals)};
}

// A reset-only member can use the null codec even inside an array of
// records. No initialized leaf, whole-record copy or alias may escape.
function umsResetOnlyMembers(file,text) {
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>text.slice(n.pos,n.end).trim();
    const records=new Map(), candidates=new Map(), seen=new Set(), rejected=new Set();
    function typeOf(n) {
        let type=n.type, dims="";
        while(tag(type)==="ArrayType") { dims+="[]"; type=type.elementType; }
        return [spell(type),dims];
    }
    for(const stmt of file.statements) {
        if(tag(stmt)!=="StructDeclaration") continue;
        const id=spell(stmt.name);
        if(records.has(id) || stmt.members.some(m=>tag(m)!=="PropertyDeclaration" || m.initializer))
            records.set(id,null);
        else records.set(id,stmt.members);
    }
    const leaves=new Map();
    function fields(type,active=new Set()) {
        if(leaves.has(type)) return leaves.get(type);
        if(!records.get(type) || active.has(type) || active.size>=64) return [];
        const rows=[];
        active.add(type);
        for(const m of records.get(type)) {
            const [kind,dims]=typeOf(m), suffix="."+spell(m.name)+dims;
            if(kind==="region" || kind==="sound") rows.push([suffix,kind]);
            else for(const [sub,k] of fields(kind,active)) rows.push([suffix+sub,k]);
            // Skip the proof on pathological aggregate expansions. Existing
            // field codecs remain authoritative for unclassified leaves.
            if(rows.length>4096) {
                rows.length=0;
                break;
            }
        }
        active.delete(type);
        leaves.set(type,rows);
        return rows;
    }
    for(const stmt of file.statements) {
        if(tag(stmt)!=="VariableDeclaration" || stmt.initializer) continue;
        const [type,dims]=typeOf(stmt), root=spell(stmt.name);
        const members=fields(type);
        if(members.length) candidates.set(root,{decl:stmt.name,
            paths:new Map(members.map(([tail,t])=>[root+dims+tail,t]))});
    }
    if(!candidates.size) return [];
    function inspect(n,root,entry) {
        if(n===entry.decl) return;
        let key=root, ref=n;
        while(ref.parent?.expression===ref) {
            const p=ref.parent;
            if(tag(p)==="PropertyAccessExpression") key+="."+spell(p.name);
            else if(tag(p)==="ElementAccessExpression") key+="[]";
            else break;
            ref=p;
        }
        const use=ref.parent;
        if(entry.paths.has(key) && tag(use)==="BinaryExpression" && use.left===ref &&
           spell(use.operatorToken)==="=" && tag(use.right)==="NullKeyword" &&
           tag(use.parent)==="ExpressionStatement") {
            seen.add(key);
            return;
        }
        // References to a sibling leave this field untouched. An ancestor
        // used as a value invalidates every leaf under that exact path.
        for(const path of entry.paths.keys())
            if(path===key || path.startsWith(key+".") || path.startsWith(key+"["))
                rejected.add(path);
    }
    const stack=[file];
    while(stack.length) {
        const node=stack.pop();
        if(tag(node)==="Identifier") {
            const root=spell(node);
            if(candidates.has(root)) inspect(node,root,candidates.get(root));
        } else sdk_utils.forEachChild(node,c=>{stack.push(c);});
    }
    return [...candidates.values()].flatMap(entry=>[...entry.paths].filter(
        ([key])=>seen.has(key) && !rejected.has(key)));
}
