// Trace local aliases into a private TriggerExecute worker. Each wait frame
// needs the control key, even though Galaxy declares its parameter as int.
function umsAliasTransfers(file,fn,aliases,{tag,spell,call,sdkUI,defs,privateCallbacks,transferIndex}) {
    const bindings=[], closed=new Set();
    if (!aliases.size) return [bindings,[]];
    for (const [id,write] of aliases) {
        if (!umsEveryNode(fn.body,n=>{
            if (tag(n)!=="Identifier" || spell(n)!==id) return true;
            const ref=n.parent, use=ref.parent;
            if (tag(ref)==="VariableDeclaration") return !ref.initializer;
            if (tag(ref)!=="ElementAccessExpression" || ref.expression!==n) return false;
            if (use===write) return true;
            if (tag(use)==="BinaryExpression" && ref===use.left && use.end<write.pos &&
                spell(use.operatorToken)==="=" && ["0","c_invalidDialogControlId"].includes(spell(use.right))) return true;
            return tag(use)==="CallExpression" && umsPrivateTransfer(file,use,ref,bindings,closed,n=>n===use,
                {tag,spell,call,sdkUI,defs,privateCallbacks,transferIndex});
        })) return null;
        bindings.push([spell(fn.name),id]);
    }
    return [bindings,[...closed]];
}

function umsEveryNode(root,check) {
    const stack=[root];
    while (stack.length) {
        const node=stack.pop();
        if (!check(node)) return false;
        sdk_utils.forEachChild(node,child=>{stack.push(child);});
    }
    return true;
}

// Group references once per syntax tree. A worker proof examines only
// the declarations, calls and mailbox reads of that particular wrapper.
function umsTransferIndex(file,tag,spell,call,defs,privateCallbacks) {
    const references=new Map(), candidates=new Set();
    if (!privateCallbacks.size) return {references,candidates};
    for (const [name,fn] of defs) {
        const run=fn?.body.statements.at(-1)?.expression;
        if (call(run)!=="TriggerExecute" || !run.arguments[0] || !privateCallbacks.has(spell(run.arguments[0]))) continue;
        candidates.add(name);
        references.set(name,[]);
        for (const stmt of fn.body.statements.slice(0,-2)) {
            const expr=stmt.expression;
            if (tag(expr)==="BinaryExpression" && tag(expr.left)==="Identifier") references.set(spell(expr.left),[]);
        }
    }
    if (candidates.size) umsEveryNode(file,n=>{
        if (tag(n)==="Identifier") references.get(spell(n))?.push(n);
        return true;
    });
    return {references,candidates};
}

function umsPrivateTransfer(file,site,source,bindings,closed,accept,{tag,spell,call,sdkUI,defs,privateCallbacks,transferIndex}) {
    const helper=defs.get(call(site));
    if (!helper || helper.parameters.length!==site.arguments.length) return false;
    const slot=site.arguments.indexOf(source);
    const param=helper.parameters[slot];
    if (!param || spell(param.type)!=="int") return false;
    const body=helper.body.statements, run=body.at(-1)?.expression;
    if (call(run)!=="TriggerExecute") return false;
    const callback=defs.get(privateCallbacks.get(spell(run.arguments[0])));
    if (!callback) return false;
    const writes=body.slice(0,-2).map(s=>s.expression).filter(e=>tag(e)==="BinaryExpression" &&
        spell(e.operatorToken)==="=" && tag(e.left)==="Identifier" && spell(e.right)===spell(param.name));
    if (writes.length!==1) return false;
    const global=spell(writes[0].left);
    const init=callback.body.statements.find(s=>tag(s)==="VariableDeclaration" && s.initializer &&
        spell(s.type)==="int" && spell(s.initializer)===global);
    if (!init) return false;
    const id=spell(init.name);
    // No other caller may feed a different kind of handle to this worker.
    const declaration=file.statements.find(v=>tag(v)==="VariableDeclaration" && spell(v.name)===global);
    if (!declaration || spell(declaration.type)!=="int") return false;
    const refs=transferIndex.references;
    if (!refs.has(global) || !refs.has(call(site))) return false;
    if (![...refs.get(global),...refs.get(call(site))].every(n=>{
        if (n.parent.expression===n && call(n.parent)===call(site)) return accept(n.parent,slot);
        if (tag(n)!=="Identifier") return true;
        if (spell(n)===global)
            return n===declaration.name || n===writes[0].left || n===init.initializer;
        if (spell(n)===call(site))
            return tag(n.parent)==="FunctionDeclaration" || call(n.parent)===call(site);
        return true;
    })) return false;
    if (!umsEveryNode(helper.body,n=>tag(n)!=="Identifier" || spell(n)!==spell(param.name) || n===writes[0].right)) return false;
    closed.add(call(site));
    closed.add(global);
    closed.add(spell(callback.name));
    let uses=0;
    if (!umsEveryNode(callback.body,n=>{
        if (tag(n)!=="Identifier" || spell(n)!==id || n===init.name) return true;
        const a=n.parent;
        if (!sdkUI(a) || a.arguments[0]!==n || !/^(libNtve_gf_SetDialogItem|DialogControlSet|DialogControlFadeTransparency)/.test(call(a))) return false;
        uses++;
        return true;
    }) || !uses) return false;
    bindings.push([spell(callback.name),id]);
    return true;
}

// Shared dispatchers can borrow controls from different global arrays.
// Accept the entire argument position only when every call is traceable.
function umsBorrowedControls(file,slots,context,path) {
    const {tag,spell,call,defs,privateCallbacks}=context;
    const available=new Set(slots.filter(([,indices])=>indices).map(([field])=>field));
    const positions=new Set(), out=[];
    const {candidates,references}=context.transferIndex;
    const locals=new Map();
    function field(arg) {
        if (!arg) return null;
        const key=path(arg);
        if (!available.has(key)) return null;
        let fn=arg;
        while (fn && tag(fn)!=="FunctionDeclaration") fn=fn.parent;
        if (!fn?.body) return null;
        if (!locals.has(fn)) locals.set(fn,new Set([...fn.parameters,...fn.body.statements.filter(s=>tag(s)==="VariableDeclaration")].map(s=>spell(s.name))));
        return locals.get(fn).has(key.split(/[.\[]/)[0]) ? null : key;
    }
    for (const name of candidates) for (const node of references.get(name)) {
        const site=node.parent;
        if (call(site)!==name || site.expression!==node) continue;
        site.arguments.forEach((arg,i)=>{
            const pos=name+":"+i;
            if (positions.has(pos) || !field(arg)) return;
            positions.add(pos);
            const fields=new Set(), closed=new Set(), bindings=[];
            function accept(n,slot) {
                const key=field(n.arguments[slot]);
                if (!key || n.arguments.length!==site.arguments.length) return false;
                fields.add(key);
                return true;
            }
            if (umsPrivateTransfer(file,site,arg,bindings,closed,accept,context))
                out.push([bindings[0],[...fields],[...closed]]);
        });
    }
    return out;
}
