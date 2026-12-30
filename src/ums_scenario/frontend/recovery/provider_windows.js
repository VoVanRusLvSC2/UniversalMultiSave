// An installed provider is immutable. Prove an isolated publication and the
// exact map call after which it is safe to observe the new window's identity.
function umsProviderWindows(source, requested, map) {
    if(!source.startsWith(map+"\n")) return "[]";
    const file=umsAnalysisFile("providers.galaxy",source);
    if(file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return "[]";
    const kind=n=>n && sdk_utils.getKindName(n.kind);
    const text=n=>n ? source.slice(n.pos,n.end).trim() : "";
    const call=n=>kind(n)==="CallExpression" ? text(n.expression) : "";
    const owner=n=>{while(n && kind(n)!=="FunctionDeclaration") n=n.parent; return n;};
    const direct=n=>kind(n?.parent)==="ExpressionStatement" && n.parent.expression===n;
    const ids=new Map(), defs=new Map(), duplicates=new Set(), calls=[], literals=new Set();
    function visit(node) {
        if(kind(node)==="Identifier") {
            const id=text(node);
            if(!ids.has(id)) ids.set(id,[]);
            ids.get(id).push(node);
        }
        if(kind(node)==="StringLiteral") literals.add(text(node).slice(1,-1));
        if(kind(node)==="FunctionDeclaration" && node.body) {
            const name=text(node.name);
            if(defs.has(name)) duplicates.add(name);
            defs.set(name,node);
        }
        if(kind(node)==="CallExpression") calls.push(node);
        sdk_utils.forEachChild(node,visit);
    }
    visit(file);
    const reset=calls.filter(n=>call(n)==="DialogDestroyAll");
    if(reset.length!==1 || reset[0].end>map.length || !direct(reset[0])) return "[]";
    const frame=owner(reset[0]);
    if(!frame || reset[0].parent.parent!==frame.body) return "[]";
    // Recreating a dialog changes the engine's "last created" slot. A
    // consumer must establish its own value before observing that slot.
    for (const use of calls) {
        if(call(use)!=="DialogLastCreated") continue;
        const fn=owner(use);
        if(!fn || !fn.body.statements.some(s=>s.end<=use.pos && call(s.expression)==="DialogCreate")) return "[]";
    }
    for(const n of ["DialogCreate","DialogLastCreated","DialogSetImage","DialogSetVisible","DialogDestroyAll"])
        if(defs.has(n)) return "[]";
    function oneCaller(fn) {
        const name=text(fn.name);
        if(duplicates.has(name) || literals.has(name)) return null;
        let found=null;
        for(const ref of ids.get(name)||[]) {
            const p=ref.parent;
            if(kind(p)==="FunctionDeclaration" && p.name===ref) continue;
            if(call(p)!==name || p.expression!==ref || !direct(p) || p.arguments.length!==0 || found) return null;
            found=p;
        }
        return found;
    }
    function chain(fn) {
        const seen=new Set();
        while(fn && !seen.has(fn)) {
            seen.add(fn);
            const c=oneCaller(fn);
            if(!c) return null;
            if(c.end<=map.length) {
                if(owner(c)!==frame || c.parent.parent!==frame.body || c.pos<=reset[0].pos) return null;
                return call(c);
            }
            fn=owner(c);
            // Reject conditional dispatch and premature returns.
            if(!fn || c.parent.parent!==fn.body || fn.body.statements.slice(0,fn.body.statements.indexOf(c.parent))
                .some(s=>kind(s)!=="VariableDeclaration")) return null;
        }
        return null;
    }
    function inspect(field) {
        const path=field.split(".");
        if(path.length!==2 || !path.every(s=>/^[A-Za-z_]\w*$/.test(s))) return null;
        let declared=false, init=false, published=null, writes=0;
        for(const ref of ids.get(path[0])||[]) {
            const access=ref.parent;
            if(kind(access)==="VariableDeclaration" && access.name===ref && !access.initializer &&
                access.parent===file && !declared) {declared=true;continue;}
            if(kind(access)!=="PropertyAccessExpression" || access.expression!==ref) return null;
            if(text(access.name)!==path[1]) continue;
            const use=access.parent;
            if(call(use)==="DialogSetVisible" && use.arguments[0]===access && use.arguments.length===3 &&
                direct(use) && ["true","false"].includes(text(use.arguments[2]))) {writes++;continue;}
            if(kind(use)!=="BinaryExpression" || use.left!==access || text(use.operatorToken)!=="=" ||
                !direct(use) || use.pos<map.length) return null;
            if(text(use.right)==="c_invalidDialogId" && !init &&
                text(owner(use)?.name).endsWith("_InitVariables")) {init=true;continue;}
            if(call(use.right)!=="DialogLastCreated" || published || use.right.arguments.length!==0) return null;
            published=use.parent;
        }
        if(!declared || !init || !published || !writes) return null;
        const fn=owner(published);
        if(!fn || published.parent!==fn.body) return null;
        const steps=fn.body.statements, i=steps.indexOf(published);
        if(i<2 || steps.slice(0,i).some(s=>!["ExpressionStatement","VariableDeclaration"].includes(kind(s)))) return null;
        if(calls.some(c=>owner(c)===fn && c.pos<published.pos &&
            (defs.has(call(c)) || ["Wait","TriggerExecute","TriggerExecuteWait"].includes(call(c))))) return null;
        const create=steps[i-2].expression, image=steps[i-1].expression, next=steps[i+1]?.expression;
        if(call(create)!=="DialogCreate" || create.arguments.length!==6 ||
            call(image)!=="DialogSetImage" || image.arguments.length!==2 ||
            call(image.arguments[0])!=="DialogLastCreated" || kind(image.arguments[1])!=="StringLiteral" ||
            call(next)!=="DialogCreate" || next.arguments.some(a=>call(a) || text(a).includes("DialogLastCreated"))) return null;
        const args=create.arguments.map(text);
        if(!args.slice(0,2).every(v=>/^[1-9]\d*$/.test(v)) || !/^c_anchor[A-Za-z]+$/.test(args[2]) ||
            !args.slice(3,5).every(v=>/^-?\d+$/.test(v)) || !["false","true"].includes(args[5])) return null;
        const entry=chain(fn), texture=text(image.arguments[1]);
        if(!entry || !/^"[A-Za-z0-9_./\\ -]+"$/.test(texture)) return null;
        return [field,entry,args,texture];
    }
    return JSON.stringify(JSON.parse(requested).map(inspect).filter(Boolean));
}
