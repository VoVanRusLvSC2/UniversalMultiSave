// Resolve the exact constructor immediately preceding each publication.
// A numeric handle alone cannot distinguish a panel from a member of one.
function umsStartupGrids(source, requested) {
    const file=new sdk_parser.Parser().parseFile("grid.galaxy",source);
    if(file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return "{}";
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const text=n=>n ? source.slice(n.pos,n.end).trim() : "";
    const call=n=>tag(n)==="CallExpression" ? text(n.expression) : "";
    const assignment=n=>tag(n)==="BinaryExpression" && text(n.operatorToken)==="=";
    const refs=new Map(), types=new Map(), claims=new Map(), bad=new Set(), effects=new Map();
    const paths=new Set(JSON.parse(requested)), roots=new Set();
    for(const path of paths) roots.add(path.split(".")[0].split("[")[0]);
    const globals=new Set(file.statements.filter(n=>tag(n)==="VariableDeclaration" &&
        text(n.type)==="trigger" && !n.initializer).map(n=>text(n.name)));
    const shadow=new Set(file.statements.filter(n=>tag(n)==="FunctionDeclaration").map(n=>text(n.name)));
    const nodes=[file], fields=[];
    while(nodes.length) {
        const n=nodes.pop();
        if(tag(n)==="Identifier") {
            const id=text(n);
            if(globals.has(id) || shadow.has(id)) {
                if(!refs.has(id)) refs.set(id,[]);
                refs.get(id).push(n);
            }
            if(roots.has(id)) fields.push(n);
        }
        if(["VariableDeclaration","ParameterDeclaration"].includes(tag(n)) && n.parent!==file)
            shadow.add(text(n.name));
        if(["DialogDestroyAll","DialogControlDestroyAll"].includes(call(n))) return "{}";
        sdk_utils.forEachChild(n,c=>{nodes.push(c);});
    }
    const setters=new Set([
            "DialogControlSetVisible","DialogControlSetEnabled","DialogControlSetSize",
            "DialogControlSetPosition","libNtve_gf_SetDialogItemImage",
            "libNtve_gf_SetDialogItemImageType","libNtve_gf_SetDialogItemColor","libNtve_gf_SetDialogItemText"
        ]);
    function record(path,op) {
        if(!effects.has(path)) effects.set(path,new Set());
        effects.get(path).add(op);
    }
    // A direct setter may use the implicit handle instead of reading the
    // newly assigned array. Never carry it across a branch or an opaque call.
    function observeTail(path,list,stmt) {
        for(let i=list.indexOf(stmt)+1;i<list.length;i++) {
            const expr=list[i].expression, op=call(expr);
            if(!setters.has(op) || shadow.has(op)) break;
            const first=expr.arguments[0];
            if(call(first)==="DialogControlLastCreated" && !first.arguments.length) {
                if(shadow.has("DialogControlLastCreated")) bad.add(path);
                else record(path,op);
            }
            const pending=[...expr.arguments];
            while(pending.length) {
                const child=pending.pop();
                if(tag(child)==="CallExpression" && (!["PlayerGroupAll","DialogControlLastCreated",
                    "StringExternal","StringToText"].includes(call(child)) || shadow.has(call(child)))) return;
                sdk_utils.forEachChild(child,c=>{pending.push(c);});
            }
        }
    }
    const starts=new Map(), callbacks=new Set();
    for(const id of globals) {
        const uses=refs.get(id)||[];
        const decl=uses.find(n=>n.parent.parent===file && n.parent.name===n);
        const create=uses.find(n=>assignment(n.parent) && n.parent.left===n &&
            call(n.parent.right)==="TriggerCreate" && n.parent.right.arguments.length===1);
        const event=uses.find(n=>call(n.parent)==="TriggerAddEventMapInit" && n.parent.arguments.length===1);
        if(uses.length!==3 || !decl || !create || !event || create.pos>=event.pos ||
           create.parent.parent.parent!==event.parent.parent.parent ||
           tag(create.parent.parent.parent.parent)!=="FunctionDeclaration") continue;
        const literal=create.parent.right.arguments[0];
        if(tag(literal)!=="StringLiteral") continue;
        const name=text(literal).slice(1,-1);
        if((refs.get(name)||[]).some(n=>tag(n.parent)!=="FunctionDeclaration")) continue;
        if(!callbacks.has(name)) starts.set(name,id);
        else starts.delete(name);
        callbacks.add(name);
    }
    for(const id of ["TriggerCreate","TriggerAddEventMapInit","DialogControlLastCreated",
                     "c_invalidDialogControlId"]) if(shadow.has(id)) return "{}";
    for(const n of fields) {
        if(n.parent.name===n && n.parent.parent===file) continue;
        let x=n, path=text(n);
        while(x.parent.expression===x) {
            if(tag(x.parent)==="PropertyAccessExpression") path+="."+text(x.parent.name);
            else if(tag(x.parent)==="ElementAccessExpression") path+="[]";
            else break;
            x=x.parent;
        }
        if(!paths.has(path)) {
            for(const p of paths) if(p.startsWith(path+".") || p.startsWith(path+"[")) bad.add(p);
            continue;
        }
        const use=x.parent;
        if(assignment(use) && use.left===x) {
            const stmt=use.parent, list=stmt.parent.statements;
            let block=stmt.parent;
            while(block && tag(block)!=="FunctionDeclaration") block=block.parent;
            const fn=text(block?.name);
            if(text(use.right)==="c_invalidDialogControlId" && /(^|_)Init(Globals|Variables)$/.test(fn)) continue;
            const prior=list?.[list.indexOf(stmt)-1]?.expression;
            const maker=call(prior);
            let kind="";
            if(["DialogControlCreate","DialogControlCreateInPanel"].includes(maker) && prior.arguments.length===2)
                kind=text(prior.arguments[1]);
            if(maker==="libNtve_gf_CreateDialogItemButton") kind="c_triggerControlTypeButton";
            if(!starts.has(fn) || call(use.right)!=="DialogControlLastCreated" || use.right.arguments.length ||
               !["Button","Panel","Image","Label","ListBox"].some(k=>kind==="c_triggerControlType"+k) ||
               shadow.has(maker) || shadow.has(kind) || (types.has(path)&&types.get(path)!==kind)) {
                bad.add(path);
                continue;
            }
            observeTail(path,list,stmt);
            types.set(path,kind);
            if(!claims.has(path)) claims.set(path,[]);
            claims.get(path).push([fn,starts.get(fn),maker]);
            continue;
        }
        const op=call(use);
        if(tag(use)==="BinaryExpression" && ["==","!="].includes(text(use.operatorToken))) continue;
        if(!op || shadow.has(op) || use.arguments[0]!==x || (!setters.has(op) && op!=="DialogControlCreateInPanel")) bad.add(path);
        else record(path,op);
    }
    const result={};
    for(const [path,kind] of types) if(!bad.has(path))
        result[path]=[kind,claims.get(path),[...(effects.get(path)||[])].sort()];
    return JSON.stringify(result);
}

// Re-query the lowered script. Only pure integer axes can be repeated in
// a receipt. Do not copy calls, arithmetic or mutations out of the lvalue.
function umsGridSites(source, requested) {
    const file=new sdk_parser.Parser().parseFile("grid-sites.galaxy",source);
    if(file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return "[]";
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const text=n=>source.slice(n.pos,n.end).trim();
    const call=n=>tag(n)==="CallExpression" ? text(n.expression) : "";
    const paths=new Set(JSON.parse(requested)), results=[];
    function access(n) {
        if(tag(n)==="Identifier") return text(n);
        if(tag(n)==="PropertyAccessExpression") {
            const base=access(n.expression);
            if(base) return base+"."+text(n.name);
        }
        if(tag(n)==="ElementAccessExpression") {
            const base=access(n.expression), axis=n.argumentExpression;
            if(base && (tag(axis)==="Identifier" ||
               tag(axis)==="NumericLiteral" && /^(0|[1-9][0-9]*)$/.test(text(axis))))
                return base+"["+text(axis)+"]";
        }
    }
    for(const fn of file.statements) {
        if(tag(fn)!=="FunctionDeclaration" || !fn.body) continue;
        const stack=[fn.body];
        while(stack.length) {
            const n=stack.pop();
            sdk_utils.forEachChild(n,c=>{stack.push(c);});
            if(tag(n)!=="BinaryExpression" || text(n.operatorToken)!=="=" ||
               call(n.right)!=="DialogControlLastCreated" || n.right.arguments.length) continue;
            const target=access(n.left);
            if(!target || !paths.has(target.replace(/\[\w+\]/g,"[]"))) continue;
            const stmt=n.parent, list=stmt.parent.statements;
            if(tag(stmt)!=="ExpressionStatement" || !list) continue;
            const ctor=list[list.indexOf(stmt)-1]?.expression;
            if(!call(ctor) || !ctor.arguments.length) continue;
            const owner=access(ctor.arguments[0]);
            if(!owner) continue;
            results.push([text(fn.name),target,owner,call(ctor),n.right.expression.pos,n.right.end]);
        }
    }
    return JSON.stringify(results);
}
