// External frame handles may be initialized even when the map never uses
// the template. Any additional read (including passing the record) invalidates
// the immutable-binding proof. A literal second hookup could alias the frame.
function umsPassiveLayouts(source, requested, mapSource, initial) {
    const captions=new Map(), writes=new Map(), defs=new Map();
    const file=umsAnalysisFile("passive.galaxy",source);
    if(file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return "[]";
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const text=n=>n ? source.slice(n.pos,n.end).trim() : "";
    const candidates=new Map(JSON.parse(requested));
    const roots=new Set([...candidates.keys()].map(k=>k.split(".")[0]));
    const globals=new Set(), unsafe=new Set(), claims=new Map(), literals=new Map();
    const transitions = new Map(), fade="DialogControlFadeTransparency";
    const active=!initial && typeof mapSource==="string";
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
        if(initial && tag(p)==="FunctionDeclaration" && p.name===node && p.body) {
            if([hookup,"libNtve_gf_SetDialogItemText","PlayerGroupAll","StringExternal"].includes(root)) return "[]";
            defs.set(root,(defs.get(root)||0)+1);
        }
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
        if(initial && kind==="c_triggerControlTypeLabel" && !captions.has(key) &&
            tag(use)==="CallExpression" && text(use.expression)==="libNtve_gf_SetDialogItemText" &&
            use.arguments.length===3 && use.arguments[0]===p &&
            tag(use.parent)==="ExpressionStatement" && tag(use.parent.parent?.parent)==="FunctionDeclaration") {
            captions.set(key,use);
            continue;
        }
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
        if(initial) writes.set(key,use);
    }
    const isolated=[...claims.keys()].filter(k=>candidates.has(k) &&
        globals.has(claims.get(k)) && !unsafe.has(claims.get(k)) &&
        literals.get(candidates.get(k)[1].toLowerCase())===1);
    if(initial) {
        const out=[];
        // A literal caption must be set on every path from the hookup,
        // before any suspension. Only other stock hookups may intervene.
        const direct=(call,name,n)=>tag(call)==="CallExpression" &&
            text(call.expression)===name && call.arguments.length===n;
        function follows(write,set) {
            const body=write.parent.parent.statements;
            for (const stmt of body.slice(body.indexOf(write.parent)+1)) {
                if(tag(stmt)!=="ExpressionStatement") return false;
                const e=stmt.expression;
                if(e===set) return true;
                if(tag(e)!=="BinaryExpression" || text(e.operatorToken)!=="=" ||
                    tag(e.left)!=="PropertyAccessExpression" ||
                    tag(e.left.expression)!=="Identifier") return false;
                if(direct(e.right,hookup,2) && tag(e.right.arguments[0])==="Identifier" &&
                    tag(e.right.arguments[1])==="StringLiteral") continue;
                // The initialization helper's first action owns the text.
                const fn=set.parent.parent?.parent;
                return tag(fn)==="FunctionDeclaration" && fn.body.statements[0]===set.parent &&
                    direct(e.right,text(fn.name),0) && !fn.parameters.length &&
                    defs.get(text(fn.name))===1;
            }
            return false;
        }
        for(const k of isolated) {
            const [kind,path]=candidates.get(k);
            if(kind==="c_triggerControlTypePanel") {
                out.push([k,null]);
                continue;
            }
            const set=captions.get(k);
            if(!set || !follows(writes.get(k),set)) continue;
            const key=set.arguments[1], all=set.arguments[2];
            if(direct(key,"StringExternal",1) && tag(key.arguments[0])==="StringLiteral" &&
                direct(all,"PlayerGroupAll",0)) out.push([k,text(key.arguments[0])]);
        }
        return JSON.stringify(out);
    }
    return JSON.stringify(active ? isolated.filter(k=>transitions.has(k)).map(k=>[k,transitions.get(k)]) : isolated);
}
