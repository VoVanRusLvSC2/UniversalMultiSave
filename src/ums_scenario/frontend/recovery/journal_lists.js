// A UI-only builder invoked once from a map-init callback may publish a
// growing list. Capture its rows, never replay the gameplay writers.
function umsJournalLists(source, request) {
    const file=umsAnalysisFile("journal-lists.galaxy",source);
    if(file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return "[]";
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const word=n=>n ? source.slice(n.pos,n.end).trim() : "";
    const call=n=>tag(n)==="CallExpression" && word(n.expression);
    const assignment=n=>tag(n)==="BinaryExpression" && word(n.operatorToken)==="=";
    const init=umsStartupSymbols(file,tag,word).globals;
    const allowed=new Map([["DialogControlAddItem",3],["DialogControlRemoveItem",3],
        ["DialogControlRemoveAllItems",2],["DialogControlSelectItem",3],
        ["DialogControlClearSelectedItem",2],["DialogControlGetItemCount",2],
        ["DialogControlGetSelectedItem",2]]);
    const forbidden=new Set(["DialogDestroy","DialogControlDestroy","DialogDestroyAll",
        "DialogControlDestroyAll","DialogControlGetDialog","DialogControlHookup"]);
    const reserved=new Set([...allowed.keys(),"PlayerGroupAll","DialogCreate","DialogLastCreated",
        "DialogSetImageVisible","DialogControlCreate","DialogControlLastCreated",
        "DialogControlSetSize","DialogControlSetPosition","DialogControlSetVisible",
        "DialogControlSetEnabled","libNtve_gf_SetDialogItemImage","DialogSetVisible"]);
    const defs=new Map(),refs=new Map(),stack=[file];
    const candidates=JSON.parse(request);
    for(const [owner,child,builder] of candidates)
        for(const key of [owner.split(".")[0],child.split(".")[0],builder]) refs.set(key,[]);
    const shadowed=new Set(), calls=new Set(), callbacks=new Map(), triggerUses=new Map();
    const triggers=new Set(file.statements.filter(n=>tag(n)==="VariableDeclaration" &&
        word(n.type)==="trigger").map(n=>word(n.name)));
    for(const name of triggers) triggerUses.set(name,[]);
    while(stack.length) {
        const node=stack.pop();
        sdk_utils.forEachChild(node,c=>{stack.push(c);});
        if(tag(node)==="FunctionDeclaration") {
            const name=word(node.name);
            if(reserved.has(name)) return "[]";
            if(node.body) {
                if(defs.has(name)) return "[]";
                defs.set(name,node);
            }
        }
        if(tag(node)==="Identifier") refs.get(word(node))?.push(node);
        if(["VariableDeclaration","ParameterDeclaration"].includes(tag(node)) && node.parent!==file)
            shadowed.add(word(node.name));
        if(tag(node)==="Identifier") {
            if(tag(node.parent)!=="FunctionDeclaration") calls.add(word(node));
            triggerUses.get(word(node))?.push(node);
        }
        const op=call(node);
        if(op==="TriggerCreate" && tag(node.arguments[0])!=="StringLiteral") return "[]";
        if(op==="TriggerCreate") {
            const cb=word(node.arguments[0]).slice(1,-1);
            const left=node.parent.left;
            callbacks.set(cb,callbacks.has(cb) || !assignment(node.parent) ? null : left);
        }
        if(forbidden.has(op)) return "[]";
        if(op==="EventDialogControl" && !(tag(node.parent)==="BinaryExpression" &&
            ["==","!="].includes(word(node.parent.operatorToken)))) return "[]";
    }
    function prove([parent,child,builder]) {
        const fn=defs.get(builder);
        if(!fn || parent===child) return;
        const uses=refs.get(builder).filter(n=>tag(n.parent)!=="FunctionDeclaration");
        if(uses.length!==1 || call(uses[0].parent)!==builder) return;
        const stmt=uses[0].parent.parent, callback=stmt.parent?.parent;
        if(tag(stmt)!=="ExpressionStatement" || tag(callback)!=="FunctionDeclaration") return;
        const name=word(callback.name);
        const left=callbacks.get(name);
        if(!left || calls.has(name) || !triggerUses.has(word(left))) return;
        for(const ref of triggerUses.get(word(left))) {
            if(ref===left || (tag(ref.parent)==="VariableDeclaration" && ref.parent.parent===file &&
                ref.parent.name===ref && !ref.parent.initializer)) continue;
            if(call(ref.parent)!=="TriggerAddEventMapInit" || ref.parent.arguments[0]!==ref) return;
        }
        // No tail can consume the implicit control cursor after the builder.
        const tail=callback.body.statements.slice(callback.body.statements.indexOf(stmt)+1);
        const exit=tail.pop();
        if(tag(exit)!=="ReturnStatement" || tag(exit.expression)!=="TrueKeyword") return;
        const takes=(e,op,key,n)=>call(e)===op && e.arguments.length===n && word(e.arguments[0])===key;
        const all=n=>call(n)==="PlayerGroupAll" && n.arguments.length===0;
        const flag=n=>["TrueKeyword","FalseKeyword"].includes(tag(n));
        for(const step of tail) {
            const e=step.expression;
            if(tag(step)!=="ExpressionStatement" || !takes(e,"DialogSetVisible",parent,3) ||
                !all(e.arguments[1]) || !flag(e.arguments[2])) return;
        }

        // Match ownership transitions, not a particular layout or fixed
        // statement count. Each optional setter has a typed journal route.
        const body=fn.body.statements;
        if(body.some(n=>tag(n)!=="ExpressionStatement")) return;
        const ops=body.map(n=>n.expression);
        const named=(e,key,func)=>assignment(e) && word(e.left)===key && call(e.right)===func &&
            e.right.arguments.length===0;
        const [make,own]=ops;
        if(call(make)!=="DialogCreate" || make.arguments.length!==6 ||
            !named(own,parent,"DialogLastCreated")) return;
        const known=new Set([own.left]);
        let cursor=2;
        while(takes(ops[cursor],"DialogSetImageVisible",parent,2)) {
            const e=ops[cursor++];
            if(!flag(e.arguments[1])) return;
            known.add(e.arguments[0]);
        }
        const create=ops[cursor++], bind=ops[cursor++];
        if(!takes(create,"DialogControlCreate",parent,2) ||
           !named(bind,child,"DialogControlLastCreated")) return;
        const kind=word(create.arguments[1]);
        if(!["c_triggerControlTypeListBox","c_triggerControlTypePulldown"].includes(kind) ||
           shadowed.has(kind)) return;
        known.add(create.arguments[0]);
        known.add(bind.left);
        for(const e of ops.slice(cursor)) {
            if(takes(e,"libNtve_gf_SetDialogItemImage",child,3)) {
                if(!all(e.arguments[2]) || tag(e.arguments[1])!=="StringLiteral") return;
            } else if(takes(e,"DialogControlSetSize",child,4) ||
                      takes(e,"DialogControlSetPosition",child,5) ||
                      takes(e,"DialogControlSetVisible",child,3) ||
                      takes(e,"DialogControlSetEnabled",child,3)) {
                if(!all(e.arguments[1])) return;
            } else return;
            known.add(e.arguments[0]);
        }
        let additions=0, writes=[];
        for(const key of [parent,child]) {
            const root=key.split(".")[0];
            if(shadowed.has(root)) return;
            let initCount=0;
            for(const ref of refs.get(root)) {
                if(tag(ref.parent)==="VariableDeclaration" && ref.parent.name===ref &&
                   ref.parent.parent===file && !ref.parent.initializer) continue;
                let n=ref;
                while(tag(n.parent)==="PropertyAccessExpression" && n.parent.expression===n) n=n.parent;
                if(word(n)!==key) {
                    if(word(n).startsWith(root+".") && !word(n).startsWith(key+".") && !key.startsWith(word(n)+".")) continue;
                    return;
                }
                if(known.has(n)) continue;
                const p=n.parent;
                if(assignment(p) && p.left===n && word(p.right)===(key===child?"c_invalidDialogControlId":"c_invalidDialogId")
                    && tag(p.parent)==="ExpressionStatement" && word(p.parent.parent.parent?.name)===init) {
                    initCount++;
                    continue;
                }
                if(key===parent && takes(p,"DialogSetVisible",key,3)) continue;
                const op=call(p);
                if(key!==child || !allowed.has(op) || p.arguments[0]!==n || p.arguments.length!==allowed.get(op)) return;
                if(op==="DialogControlAddItem") additions++;
                if(!op.startsWith("DialogControlGet")) writes.push(op);
            }
            if(initCount!==1) return;
        }
        if(additions) return [parent,child,builder,name,kind,[...new Set(writes)].sort()];
    }
    return JSON.stringify(candidates.map(prove).filter(Boolean));
}
