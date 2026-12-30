// External frame handles may be initialized even when the map never uses
// the template. Any additional read (including passing the record) invalidates
// the immutable-binding proof. A literal second hookup could alias the frame.
function umsPassiveLayouts(source, requested, mapSource) {
    const file=umsAnalysisFile("passive.galaxy",source);
    if(file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return "[]";
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const text=n=>n ? source.slice(n.pos,n.end).trim() : "";
    const candidates=new Map(JSON.parse(requested));
    const roots=new Set([...candidates.keys()].map(k=>k.split(".")[0]));
    const globals=new Set(), unsafe=new Set(), claims=new Map(), literals=new Map();
    const transitions = new Map(), fade="DialogControlFadeTransparency";
    const active=typeof mapSource==="string";
    if(active && !source.startsWith(mapSource+"\n")) return "[]";
    const hookup="DialogControlHookupStandard";
    const stack=[file];
    while(stack.length) {
        const node=stack.pop(), p=node.parent;
        sdk_utils.forEachChild(node,c=>{stack.push(c);});
        if(tag(node)==="StringLiteral") {
            const literal=text(node).toLowerCase();
            literals.set(literal,(literals.get(literal)||0)+1);
        }
        if(tag(node)!=="Identifier") continue;
        const root=text(node);
        if(active && root===fade && (tag(p)!=="CallExpression" || p.expression!==node)) return "[]";
        if(root===hookup && (tag(p)!=="CallExpression" || p.expression!==node ||
            tag(p.arguments[1])!=="StringLiteral")) return "[]";
        if(!roots.has(root)) continue;
        if(tag(p)==="VariableDeclaration" && p.name===node && p.parent===file &&
           !p.initializer && !globals.has(root)) { globals.add(root); continue; }
        if(tag(p)!=="PropertyAccessExpression" || p.expression!==node) {unsafe.add(root);continue;}
        const key=root+"."+text(p.name), use=p.parent;
        if(!candidates.has(key)) continue;
        const [kind,path]=candidates.get(key);
        // Only direct, non-escaping map calls pass through the generated
        // worker journal. Installed provider bodies are never rewritten.
        if(active && tag(use)==="CallExpression" && use.end<=mapSource.length &&
            text(use.expression)===fade && use.arguments.length===4 &&
            use.arguments[0]===p && tag(use.parent)==="ExpressionStatement" &&
            use.arguments.slice(2).every(arg=>/^\d+(?:\.\d+)?$/.test(text(arg))) &&
            Number(text(use.arguments[3]))<=100) {
            transitions.set(key,(transitions.get(key)||0)+1);
            continue;
        }
        if(claims.has(key) || tag(use)!=="BinaryExpression" || text(use.operatorToken)!=="=" ||
            use.left!==p || tag(use.parent)!=="ExpressionStatement" ||
            tag(use.parent.parent?.parent)!=="FunctionDeclaration" ||
            tag(use.right)!=="CallExpression" || text(use.right.expression)!==hookup ||
            use.right.arguments.length!==2 || text(use.right.arguments[0])!==kind ||
            text(use.right.arguments[1])!==path) {candidates.delete(key);continue;}
        claims.set(key,root);
    }
    const isolated=[...claims.keys()].filter(k=>candidates.has(k) &&
        globals.has(claims.get(k)) && !unsafe.has(claims.get(k)) &&
        literals.get(candidates.get(k)[1].toLowerCase())===1);
    return JSON.stringify(active ? isolated.filter(k=>transitions.has(k)).map(k=>[k,transitions.get(k)]) : isolated);
}
