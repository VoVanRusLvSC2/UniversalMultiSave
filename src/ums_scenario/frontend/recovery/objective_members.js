// Prove exclusive ownership of an objective stored in an array of records.
// A wrapper must return the immediately preceding creation. Its caller must
// publish each slot once, through a unique map-init trigger chain.
function umsObjectiveMembers(source, external) {
    const file=umsAnalysisFile("objectives.galaxy",source);
    if(file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return "[]";
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const word=n=>n?source.slice(n.pos,n.end).trim():"";
    const call=n=>tag(n)==="CallExpression" && tag(n.expression)==="Identifier" && word(n.expression);
    const assign=n=>tag(n)==="BinaryExpression" && word(n.operatorToken)==="=";
    const refs=new Map(), literals=new Map(), bodies=new Map(), globals=new Map(), records=new Map();
    const hidden=new Set(JSON.parse(external)), last=[], stack=[file];
    const startup=umsStartupSymbols(file,tag,word);
    function add(table,key,n) {
        if(!table.has(key)) table.set(key,[]);
        table.get(key).push(n);
    }
    for(const n of file.statements) {
        if(tag(n)==="StructDeclaration") records.set(word(n.name),n);
        if(tag(n)==="VariableDeclaration") globals.set(word(n.name),n);
        if(tag(n)==="FunctionDeclaration" && n.body) {
            if(bodies.has(word(n.name))) return "[]";
            bodies.set(word(n.name),n);
        }
    }
    while(stack.length) {
        const node=stack.pop(), kind=tag(node);
        sdk_utils.forEachChild(node,c=>{stack.push(c);});
        if(kind==="Identifier") add(refs,word(node),node);
        if(kind==="StringLiteral") add(literals,word(node).slice(1,-1),node);
        if(kind==="CallExpression") {
            if(["ObjectiveDestroy","ObjectiveDestroyAll"].includes(call(node))) return "[]";
            if(call(node)==="ObjectiveLastCreated") last.push(node);
            if(call(node)==="TriggerCreate" && tag(node.arguments[0])!=="StringLiteral") return "[]";
        }
    }
    const native=name=>!hidden.has(name) && !bodies.has(name) && !globals.has(name);
    if(!last.length || !["ObjectiveLastCreated","TriggerCreate","TriggerAddEventMapInit",
       "TriggerExecute","c_invalidObjectiveId"].every(native)) return "[]";
    const wrappers=new Set();
    for(const op of last) {
        const ret=op.parent, block=ret.parent, fn=block?.parent;
        if(op.arguments.length || tag(ret)!=="ReturnStatement" || ret.expression!==op ||
           tag(fn)!=="FunctionDeclaration" || block!==fn.body || word(fn.type)!=="int" ||
           block.statements.length!==2 || block.statements[1]!==ret) return "[]";
        const make=block.statements[0].expression, name=call(make);
        if(!native(name) || !["ObjectiveCreate","ObjectiveCreateForPlayers"].includes(name) ||
           make.arguments.length!==(name==="ObjectiveCreate"?4:5)) return "[]";
        if(hidden.has(word(fn.name))) return "[]";
        wrappers.add(word(fn.name));
    }

    // Only top-level statements can participate. An extra call, alias,
    // loop, subscription or dynamically named callback invalidates the path.
    function owner(op) {
        const stmt=op?.parent, block=stmt?.parent, fn=block?.parent;
        return tag(stmt)==="ExpressionStatement" && stmt.expression===op &&
               tag(fn)==="FunctionDeclaration" && fn.body===block ? fn : null;
    }
    function uses(name) {
        return (refs.get(name)||[]).filter(n=>!(tag(n.parent)==="FunctionDeclaration" && n.parent.name===n));
    }
    function singleInit(fn) {
        const seen=new Set();
        while(fn) {
            const key=word(fn.name), sites=uses(key);
            if(seen.has(key) || hidden.has(key) || literals.has(key) || fn.parameters.length) return false;
            if(key===startup.entry) return !sites.length;
            seen.add(key);
            if(sites.length!==1 || call(sites[0].parent)!==key || sites[0].parent.arguments.length) return false;
            fn=owner(sites[0].parent);
        }
        return false;
    }
    function oneShot(fn) {
        const chain=[];
        while(fn) {
            const key=word(fn.name), sites=literals.get(key);
            if(hidden.has(key) || chain.includes(key) || uses(key).length || sites?.length!==1) return null;
            const make=sites[0].parent, store=make.parent;
            if(call(make)!=="TriggerCreate" || make.arguments.length!==1 || !assign(store) ||
               store.right!==make || tag(store.left)!=="Identifier" || !singleInit(owner(store))) return null;
            const id=word(store.left), decl=globals.get(id);
            if(hidden.has(id) || word(decl?.type)!=="trigger" || decl.initializer) return null;
            const extra=refs.get(id).filter(n=>n!==store.left && n!==decl.name);
            if(extra.length!==1) return null;
            const op=extra[0].parent;
            if(!call(op) || op.arguments[0]!==extra[0]) return null;
            chain.push(key);
            if(call(op)==="TriggerAddEventMapInit" && op.arguments.length===1 &&
               owner(op)===owner(store) && op.pos>store.pos) return chain;
            if(call(op)!=="TriggerExecute" || op.arguments.length!==3 ||
               !op.arguments.slice(1).every(n=>tag(n)==="TrueKeyword")) return null;
            fn=owner(op);
        }
        return null;
    }

    function constant(n) {
        if(tag(n)==="NumericLiteral" && /^\d+$/.test(word(n))) return Number(word(n));
        if(tag(n)==="Identifier") {
            const d=globals.get(word(n));
            if(d && tag(d.initializer)==="NumericLiteral" && /\bconst\b/.test(word(d)))
                return Number(word(d.initializer));
        }
        if(tag(n)==="BinaryExpression" && word(n.operatorToken)==="+")
            return constant(n.left)+constant(n.right);
        return NaN;
    }
    function slotIndex(axis,fn,store) {
        if(tag(axis)==="NumericLiteral") return constant(axis);
        if(tag(axis)!=="Identifier") return NaN;
        let declared=false, value=NaN;
        for(const row of fn.body.statements) {
            if(row===store.parent) break;
            if(tag(row)==="VariableDeclaration" && word(row.name)===word(axis)) {
                if(declared || word(row.type)!=="int") return NaN;
                declared=true;
                continue;
            }
            const n=row.expression;
            if(assign(n) && word(n.left)===word(axis)) value=constant(n.right);
            else if((refs.get(word(axis))||[]).some(ref=>ref.pos>=row.pos && ref.end<=row.end &&
                !(tag(ref.parent)==="ElementAccessExpression" && ref.parent.argumentExpression===ref))) value=NaN;
        }
        return declared?value:NaN;
    }
    const methods=new Set(["ObjectiveSetName","ObjectiveSetDescription","ObjectiveSetState",
        "ObjectiveSetPriority","ObjectiveSetPrimary","ObjectiveSetPlayerGroup","ObjectiveShow",
        "ObjectiveGetName","ObjectiveGetDescription","ObjectiveGetState","ObjectiveGetPriority",
        "ObjectiveGetPrimary","ObjectiveGetPlayerGroup","ObjectiveVisible"]);
    function proof(root,decl,field) {
        const slots=new Set(), makers=new Set(), size=constant(decl.type.size);
        let handler=null;
        if(!Number.isSafeInteger(size) || size<=0) return null;
        for(const n of refs.get(root)) {
            if(n===decl.name) continue;
            const item=n.parent, member=item.parent;
            if(tag(item)!=="ElementAccessExpression" || item.expression!==n ||
               tag(member)!=="PropertyAccessExpression" || member.expression!==item) return null;
            if(word(member.name)!==field) continue;
            const op=member.parent;
            if(methods.has(call(op)) && native(call(op)) && op.arguments[0]===member) continue;
            if(!assign(op) || op.left!==member || tag(op.parent)!=="ExpressionStatement") return null;
            if(word(op.right)==="c_invalidObjectiveId") {
                let fn=op.parent;
                while(fn && tag(fn)!=="FunctionDeclaration") fn=fn.parent;
                if(!fn || word(fn.name)!==startup.globals || !singleInit(fn)) return null;
                continue;
            }
            const maker=call(op.right), fn=owner(op);
            if(!fn || (handler && fn!==handler) || !wrappers.has(maker) ||
               bodies.get(maker).parameters.length!==op.right.arguments.length) return null;
            const i=slotIndex(item.argumentExpression,fn,op);
            if(!Number.isSafeInteger(i) || i<0 || i>=size || slots.has(i)) return null;
            handler=fn;
            slots.add(i);
            makers.add(maker);
        }
        const chain=oneShot(handler);
        return chain && [root+"[]."+field,[...slots].sort((a,b)=>a-b),[...makers].sort(),chain];
    }
    const result=[];
    for(const [key,d] of globals) {
        if(tag(d.type)!=="ArrayType" || d.initializer || hidden.has(key)) continue;
        const record=records.get(word(d.type.elementType));
        if(!record) continue;
        for(const m of record.members) {
            if(word(m.type)!=="int" || m.initializer) continue;
            const row=proof(key,d,word(m.name));
            if(row) result.push(row);
        }
    }
    return JSON.stringify(result);
}
