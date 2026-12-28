// An editor helper may create once and publish into one of several arrays.
// Resolve the destination and owner from every call, never from array names.
function umsBranchFactories(file,{tag,spell,call,sdkUI,defs,shadows},runs=[]) {
    const families=[], refs=new Map(), slots=new Set(), globals=new Set();
    function parameter(fn,node,type) {
        return fn.parameters.findIndex(p=>spell(p.name)===spell(node) && spell(p.type)===type);
    }
    function arm(branch,index,selector,arms) {
        const test=branch.expression, block=branch.thenStatement;
        if(tag(test)!=="BinaryExpression" || spell(test.operatorToken)!=="==" ||
           spell(test.left)!==selector || tag(test.right)!=="StringLiteral" ||
           tag(block)!=="Block" || block.statements.length!==1) return false;
        const write=block.statements[0].expression;
        if(tag(write)!=="BinaryExpression" || spell(write.operatorToken)!=="=" ||
           call(write.right)!=="DialogControlLastCreated" || !sdkUI(write.right) ||
           tag(write.left)!=="ElementAccessExpression" || tag(write.left.expression)!=="Identifier") return false;
        const key=spell(test.right), name=spell(write.left.expression), axis=spell(write.left.argumentExpression);
        if(arms.has(key) || !slots.has(name) || shadows.has(name) || axis!==index) return false;
        arms.set(key,[name,write]);
        return true;
    }
    for(const n of file.statements) {
        if(tag(n)!=="VariableDeclaration" || n.initializer) continue;
        if(spell(n.type)==="int") globals.add(spell(n.name));
        if(tag(n.type)==="ArrayType" && /^int\s*\[\s*\d+\s*\]$/.test(spell(n.type))) slots.add(spell(n.name));
    }
    if(!slots.size) return [];
    for(const [name,fn] of defs) {
        if(!fn?.body || spell(fn.type)!=="void") continue;
        const body=fn.body.statements;
        // A helper argument may be reassigned before the constructor.
        // Only accept direct, read-only uses of its formal parameters.
        const params=new Set(fn.parameters.map(p=>spell(p.name)));
        if(!umsEveryNode(fn.body,n=>{
            if(tag(n)!=="Identifier" || !params.has(spell(n))) return true;
            const p=n.parent;
            return (tag(p)==="CallExpression" && p.expression!==n) ||
                (tag(p)==="BinaryExpression" && p.right===n && spell(p.operatorToken)==="=") ||
                (tag(p)==="ElementAccessExpression" && p.argumentExpression===n);
        })) continue;
        for(let i=3;i<body.length;i++) {
            let branch=body[i];
            if(tag(branch)!=="IfStatement") continue;
            const make=body[i-3].expression,hide=body[i-2].expression,copy=body[i-1].expression;
            if(!["libNtve_gf_CreateDialogItemButton","libNtve_gf_CreateDialogItemImage"].includes(call(make)) ||
               !sdkUI(make) || call(hide)!=="DialogControlSetVisible" || !sdkUI(hide) ||
               call(hide.arguments[0])!=="DialogControlLastCreated" || !sdkUI(hide.arguments[0]) ||
               call(hide.arguments[1])!=="PlayerGroupAll" || hide.arguments[1].arguments.length ||
               defs.has("PlayerGroupAll") || tag(hide.arguments[2])!=="FalseKeyword" ||
               tag(copy)!=="BinaryExpression" || spell(copy.operatorToken)!=="=" ||
               tag(copy.left)!=="Identifier") continue;
            const selector=spell(copy.left);
            if(!body.some(s=>tag(s)==="VariableDeclaration" && spell(s.name)===selector && spell(s.type)==="string")) continue;
            const axis=branch.thenStatement?.statements?.[0]?.expression?.left?.argumentExpression;
            if(tag(axis)!=="Identifier" || parameter(fn,axis,"int")<0) continue;
            const parent=parameter(fn,make.arguments[0],"int"), choice=parameter(fn,copy.right,"string");
            if(parent<0 || choice<0) continue;
            const arms=new Map();
            while(tag(branch)==="IfStatement" && arm(branch,spell(axis),selector,arms))
                branch=branch.elseStatement;
            if(arms.size<2 || tag(branch)!=="Block" || branch.statements.length) continue;
            families.push({name,fn,arms,parent,choice,index:parameter(fn,axis,"int"),maker:call(make)});
            refs.set(name,[]);
            for(const [n] of arms.values()) refs.set(n,[]);
        }
    }
    if(!families.length) return [];
    umsEveryNode(file,n=>{
        if(tag(n)==="Identifier") refs.get(spell(n))?.push(n);
        return true;
    });
    const result=[];
    // Reject helpers with unaccounted cursor writes or a trailing alias.
    const complete=new Set();
    for(const {fn} of families) {
        const statements=fn.body.statements.filter(s=>tag(s)!=="VariableDeclaration" || s.initializer);
        if(statements.length!==4*families.filter(f=>f.fn===fn).length) continue;
        if(!umsEveryNode(fn.body,n=>tag(n)!=="CallExpression" ||
            (["StringToText","Color","PlayerGroupAll"].includes(call(n)) && !defs.has(call(n))) ||
            (["DialogControlLastCreated","DialogControlSetVisible","libNtve_gf_CreateDialogItemButton",
              "libNtve_gf_CreateDialogItemImage"].includes(call(n)) && sdkUI(n)))) continue;
        complete.add(fn);
    }
    for(const {name,fn,arms,parent,choice,maker} of families) {
        if(!complete.has(fn)) continue;
        let host, count=0;
        const labels=new Set();
        if(!refs.get(name).every(n=>{
            const site=n.parent;
            if(tag(site)==="FunctionDeclaration") return site.name===n;
            if(call(site)!==name || site.expression!==n || site.arguments.length!==fn.parameters.length) return false;
            const owner=spell(site.arguments[parent]), key=spell(site.arguments[choice]);
            if(!globals.has(owner) || shadows.has(owner) || host && host!==owner || !arms.has(key)) return false;
            host=owner; labels.add(key); count++;
            return true;
        }) || labels.size!==arms.size) continue;
        for(const [field,write] of arms.values()) {
            if(!refs.get(field).every(n=>{
                const ref=n.parent, use=ref.parent;
                if(tag(ref)==="VariableDeclaration") return ref.parent===file && ref.name===n;
                if(tag(ref)!=="ElementAccessExpression" || ref.expression!==n) return false;
                if(use===write) return true;
                if(tag(use)==="BinaryExpression" && use.left===ref && spell(use.operatorToken)==="=" &&
                   spell(use.right)==="c_invalidDialogControlId") return true;
                return ["DialogControlSetEnabled","DialogControlSetVisible"].includes(call(use)) &&
                    sdkUI(use) && use.arguments[0]===ref;
            })) continue;
            const effects=new Set(["DialogControlSetVisible"]);
            for(const ref of refs.get(field)) {
                const operation=call(ref.parent.parent);
                if(operation) effects.add(operation);
            }
            result.push([field+"[]",host,maker,name,count,[...effects].sort()]);
        }
    }
    // A group of selector arrays can only be replayed as a unit. Retain
    // order from the helper body, never from the global declaration list.
    for(const fn of complete) {
        const batch=families.filter(f=>f.fn===fn);
        const first=batch[0];
        if(batch.length<2 || !batch.every(f=>f.choice===first.choice && f.index===first.index &&
            f.parent===first.parent && f.arms.size===first.arms.size)) continue;
        const seen=new Set(), pending=[];
        for(const key of first.arms.keys()) {
            const members=batch.map(f=>f.arms.get(key)?.[0]);
            if(members.some(m=>!m || seen.has(m) || !result.some(r=>r[0]===m+"[]" && r[3]===first.name))) break;
            for(const m of members) seen.add(m);
            if(seen.size!==batch.length*(pending.length+1)) break;
            const sites=refs.get(first.name).map(n=>n.parent)
                .filter(s=>call(s)===first.name && spell(s.arguments[first.choice])===key)
                .sort((a,b)=>a.pos-b.pos);
            const run=umsLinearPublication(sites,first.index,{tag,spell,call});
            if(!run) break;
            pending.push([first.name,members.map(m=>m+"[]"),...run]);
        }
        if(pending.length===first.arms.size) {
            const ordered=umsPublicationDispatch(file,pending,{tag,spell,call,defs});
            if(ordered) runs.push(...ordered);
        }
    }
    return result;
}

// Prove a contiguous sequence of indexes in one top-level action block.
// Reject branches, mutable globals, unknown calls between creations and
// index arithmetic other than a literal seed followed by unit increments.
function umsLinearPublication(sites,index,{tag,spell,call}) {
    if(!sites.length) return null;
    const owner=sites[0].parent.parent?.parent;
    if(tag(owner)!=="FunctionDeclaration") return null;
    const list=owner.body.statements, slot=spell(sites[0].arguments[index]);
    if(!sites.every(s=>tag(s.parent)==="ExpressionStatement" && s.parent.parent===owner.body &&
            tag(s.arguments[index])==="Identifier" && spell(s.arguments[index])===slot)) return null;
    const begin=list.indexOf(sites[0].parent), end=list.indexOf(sites[sites.length-1].parent);
    if(begin<1) return null;
    const locals=new Set(list.slice(0,begin).filter(s=>tag(s)==="VariableDeclaration" &&
        spell(s.type)==="int").map(s=>spell(s.name)));
    const seed=list[begin-1].expression;
    if(!locals.has(slot) || tag(seed)!=="BinaryExpression" || spell(seed.operatorToken)!=="=" ||
        spell(seed.left)!==slot || !/^\d+$/.test(spell(seed.right))) return null;
    const start=Number(spell(seed.right));
    if(!Number.isSafeInteger(start) || start+sites.length>2147483647) return null;
    let cursor=start, next=0;
    for(let i=begin;i<=end;i++) {
        const expr=list[i].expression;
        if(expr===sites[next]) {
            if(cursor!==start+next || !umsEveryNode(expr,n=>n===expr ||
                (tag(n)!=="CallExpression" || ["StringExternal","StringToText"].includes(call(n))) &&
                !["BinaryExpression","PostfixUnaryExpression","PrefixUnaryExpression"].includes(tag(n)))) return null;
            next++;
            continue;
        }
        if(tag(expr)!=="BinaryExpression" || !locals.has(spell(expr.left)) ||
            !["=","+="].includes(spell(expr.operatorToken)) || !/^\d+$/.test(spell(expr.right))) return null;
        if(spell(expr.left)===slot) {
            if(spell(expr.operatorToken)!=="+=" || spell(expr.right)!=="1") return null;
            cursor++;
        }
    }
    return next===sites.length?[spell(owner.name),start,next]:null;
}

// Require unique eventless callback owners, dispatched synchronously in
// consecutive statements. A second call site could reverse sibling order.
function umsPublicationDispatch(file,runs,{tag,spell,call,defs}) {
    if(defs.has("TriggerCreate") || defs.has("TriggerExecute")) return null;
    const owners=new Map(runs.map(r=>[r[2],r]));
    if(owners.size!==runs.length) return null;
    const handles=new Map(), literals=new Set(), calls=[];
    let valid=true;
    umsEveryNode(file,n=>{
        if(tag(n)==="Identifier" && owners.has(spell(n)) && tag(n.parent)!=="FunctionDeclaration") valid=false;
        if(tag(n)==="StringLiteral" && owners.has(spell(n).slice(1,-1))) {
            const name=spell(n).slice(1,-1), create=n.parent, write=create.parent;
            if(literals.has(name) || call(create)!=="TriggerCreate" || create.arguments.length!==1 ||
               tag(write)!=="BinaryExpression" || spell(write.operatorToken)!=="=" || write.right!==create ||
               tag(write.left)!=="Identifier" || tag(write.parent)!=="ExpressionStatement" ||
               tag(write.parent.parent?.parent)!=="FunctionDeclaration" || handles.has(spell(write.left))) valid=false;
            else handles.set(spell(write.left),[write.left,owners.get(name)]);
            literals.add(name);
        }
        return true;
    });
    if(!valid || handles.size!==runs.length) return null;
    const used=new Set(), declared=new Set();
    umsEveryNode(file,n=>{
        if(tag(n)!=="Identifier" || !handles.has(spell(n))) return true;
        const [assignment,run]=handles.get(spell(n)), p=n.parent;
        if(n===assignment) return true;
        if(tag(p)==="VariableDeclaration" && p.name===n && p.parent===file &&
           spell(p.type)==="trigger" && !p.initializer && !declared.has(run)) declared.add(run);
        else if(call(p)==="TriggerExecute" && p.arguments[0]===n && p.arguments.length===3 &&
                tag(p.arguments[1])==="TrueKeyword" && tag(p.arguments[2])==="TrueKeyword" &&
                tag(p.parent)==="ExpressionStatement" && p.parent.parent?.statements && !used.has(run)) {
            used.add(run);
            calls.push([p.parent,run]);
        } else valid=false;
        return true;
    });
    if(!valid || declared.size!==runs.length || calls.length!==runs.length) return null;
    calls.sort(([a],[b])=>a.pos-b.pos);
    const list=calls[0][0].parent.statements, start=list.indexOf(calls[0][0]);
    if(start<0 || !calls.every(([s],i)=>list[start+i]===s)) return null;
    return calls.map(([,run])=>run);
}

// A property-only branch between creation and publication is transparent
// to the control cursor. Its decisions and edits are never replay recipes.
function umsDecoratesControl(branch,{tag,spell,call,defs,hiddenCalls,keepsControlAxis,predicate}) {
    const statements=[branch], conditions=[], writes=[];
    while(statements.length) {
        const node=statements.pop();
        switch(tag(node)) {
        case "Block":
            for(const stmt of node.statements) statements.push(stmt);
            break;
        case "IfStatement":
            conditions.push(node.expression);
            statements.push(node.thenStatement);
            if(node.elseStatement) statements.push(node.elseStatement);
            break;
        case "ExpressionStatement":
            if(!keepsControlAxis(node)) return false;
            writes.push(call(node.expression));
            break;
        default: return false;
        }
    }
    while(conditions.length) {
        const node=conditions.pop();
        switch(tag(node)) {
        case "ParenthesizedExpression": case "PropertyAccessExpression":
            conditions.push(node.expression);
            break;
        case "ElementAccessExpression":
            conditions.push(node.expression,node.argumentExpression);
            break;
        case "BinaryExpression":
            if(!["==","!=",">","<",">=","<=","&&","||","+","-","*"].includes(spell(node.operatorToken))) return false;
            conditions.push(node.left,node.right);
            break;
        case "CallExpression": {
            const name=call(node);
            if(predicate) {
                if(!predicate(node)) return false;
            } else if(defs.has(name) || hiddenCalls.has(name) ||
                      umsControlArguments.get(name)!==node.arguments.length) return false;
            conditions.push(...node.arguments);
            break;
        }
        case "NumericLiteral": case "StringLiteral": case "Identifier": case "TrueKeyword": case "FalseKeyword":
            break;
        default: return false;
        }
    }
    return writes;
}

// A published control can still be decorated via LastCreated inside a
// per-player loop. No yield, allocation, alias, or opaque operation may
// intervene. A loop may run zero times, so none of these writes is a seed.
function umsSeatDecorations(branch,{tag,spell,call,defs,hiddenCalls,sdkUI,predicate,ctx,reviewed}) {
    let fn=branch;
    while(fn && tag(fn)!=="FunctionDeclaration") fn=fn.parent;
    if(!fn?.body) return null;
    const locals=new Set(fn.body.statements.filter(s=>tag(s)==="VariableDeclaration" &&
        ["int","playergroup"].includes(spell(s.type))).map(s=>spell(s.name)));
    const reads=new Set(["PlayerGroupActive","PlayerGroupCount","PlayerGroupPlayer","BoolToInt",
                         "PlayerGroupSingle","PlayerGroupAll","StringExternal","StringToText"]);
    const setters=new Set(["libNtve_gf_SetDialogItemTooltip","DialogControlSetEnabled","DialogControlSetVisible"]);
    const writes=new Set(), pending=[branch];
    let loop=false;
    while(pending.length) {
        const node=pending.pop();
        switch(tag(node)) {
        case "Block": pending.push(...node.statements); break;
        case "ForStatement":
            loop=true;
            pending.push(node.statement);
            for(const e of [node.initializer,node.condition||node.expression,node.incrementor])
                if(e) pending.push(e);
            break;
        case "IfStatement":
            pending.push(node.expression,node.thenStatement);
            if(node.elseStatement) pending.push(node.elseStatement);
            break;
        case "ExpressionStatement": pending.push(node.expression); break;
        case "ParenthesizedExpression": case "PropertyAccessExpression":
            pending.push(node.expression); break;
        case "ElementAccessExpression":
            pending.push(node.expression,node.argumentExpression); break;
        case "BinaryExpression": {
            const op=spell(node.operatorToken);
            if(["=","+="].includes(op)) {
                if(tag(node.left)!=="Identifier" || !locals.has(spell(node.left))) return null;
            } else if(!["==","!=",">","<",">=","<=","&&","||","+","-","*"].includes(op)) return null;
            pending.push(node.left,node.right);
            break;
        }
        case "CallExpression": {
            const name=call(node);
            if(!name || hiddenCalls.has(name)) return null;
            if(setters.has(name)) {
                const [handle,...args]=node.arguments;
                if(tag(node.parent)!=="ExpressionStatement" || !sdkUI(node) ||
                   call(handle)!=="DialogControlLastCreated" || !sdkUI(handle)) return null;
                writes.add(name);
                ctx.add(name);
                ctx.add("DialogControlLastCreated");
                pending.push(...args);
            } else {
                if(reads.has(name)) {
                    if(defs.has(name) || reviewed.get(name)!==node.arguments.length) return null;
                    ctx.add(name);
                } else if(!predicate(node)) return null;
                pending.push(...node.arguments);
            }
            break;
        }
        case "NumericLiteral": case "StringLiteral": case "Identifier": case "TrueKeyword": case "FalseKeyword":
            break;
        default: return null;
        }
    }
    return loop && writes.size ? [...writes] : null;
}
