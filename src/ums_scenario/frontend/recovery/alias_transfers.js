// Trace local aliases into a private TriggerExecute worker. Each wait frame
// needs the control key, even though Galaxy declares its parameter as int.
function umsAliasTransfers(file,fn,aliases,{aliasEffects,tag,spell,call,sdkUI,defs,privateCallbacks,transferIndex}) {
    const bindings=[], closed=new Set();
    if (!aliases.size) return [bindings,[]];
    for (const [id,write] of aliases) {
        const effects=new Set();
        if (!umsEveryNode(fn.body,n=>{
            if (tag(n)!=="Identifier" || spell(n)!==id) return true;
            const ref=n.parent, use=ref.parent;
            if (tag(ref)==="VariableDeclaration") return !ref.initializer;
            if (tag(ref)!=="ElementAccessExpression" || ref.expression!==n) return false;
            if (use===write) return true;
            if (tag(use)==="BinaryExpression" && ref===use.left && use.end<write.pos &&
                spell(use.operatorToken)==="=" && ["0","c_invalidDialogControlId"].includes(spell(use.right))) return true;
            return tag(use)==="CallExpression" && umsPrivateTransfer(file,use,ref,bindings,closed,n=>n===use,
                {effects,tag,spell,call,sdkUI,defs,privateCallbacks,transferIndex});
        })) return null;
        aliasEffects.set(write,effects);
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

function umsPrivateTransfer(file,site,source,bindings,closed,accept,{effects,tag,spell,call,sdkUI,defs,privateCallbacks,transferIndex}) {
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
        effects?.add(call(a));
        uses++;
        return true;
    }) || !uses) return false;
    bindings.push([spell(callback.name),id]);
    return true;
}

// Shared dispatchers can borrow controls from different global arrays.
// Accept the entire argument position only when every call is traceable.
function umsBorrowedControls(file,slots,context,path,accepted,workerWrites) {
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
            const fields=new Set(), closed=new Set(), bindings=[], reads=[];
            function accept(n,slot) {
                const key=field(n.arguments[slot]);
                if (!key || n.arguments.length!==site.arguments.length) return false;
                reads.push(n.arguments[slot]);
                fields.add(key);
                return true;
            }
            const effects=new Set();
            if (umsPrivateTransfer(file,site,arg,bindings,closed,accept,{...context,effects})) {
                for(const node of reads) {
                    accepted.add(node);
                    workerWrites.set(node,effects);
                }
                out.push([bindings[0],[...fields],[...closed]]);
            }
        });
    }
    return out;
}

// A plain local can borrow one control during synchronous UI rendering.
// It must never cross a suspension, leave the function or receive another
// handle. Keep the general escape barrier for every other analysis.
// A dead local copy has no reader that could observe a stale handle. Work
// per declaration, never by spelling across unrelated callback bodies.
function umsUnusedLocalCopy(ref,tag,spell) {
    const assign=ref.parent;
    if(tag(assign)!=="BinaryExpression" || assign.right!==ref || tag(assign.operatorToken)!=="EqualsToken" ||
       tag(assign.left)!=="Identifier" || tag(assign.parent)!=="ExpressionStatement") return false;
    let fn=assign;
    while(fn && tag(fn)!=="FunctionDeclaration") fn=fn.parent;
    if(!fn?.body) return false;
    const name=spell(assign.left);
    const decl=fn.body.statements.find(s=>tag(s)==="VariableDeclaration" && spell(s.type)==="int" &&
        spell(s.name)===name && s.end<assign.pos);
    return !!decl && !fn.parameters.some(p=>spell(p.name)===name) &&
        umsEveryNode(fn.body,n=>tag(n)!=="Identifier" || spell(n)!==name || n===decl.name || n===assign.left);
}

function umsLocalArtworkBorrow({tag,spell,call,sdkUI,defs,hiddenCalls}) {
    const cache=new Map();
    const setters=new Set(["libNtve_gf_SetDialogItemImage","libNtve_gf_SetDialogItemDesaturated",
        "libNtve_gf_SetDialogItemColor","libNtve_gf_SetDialogItemText","libNtve_gf_SetDialogItemStyle",
        "DialogControlSetVisible","DialogControlSetEnabled"]);
    const pure=new Set(["EventPlayer","EventDialogControl","EventDialogControlEventType",
        "Color","ColorWithAlpha","PlayerGroupSingle","PlayerGroupAll","StringToText","StringExternal"]);
    function inspect(fn) {
        const locals=new Map(), rejected=new Set(), sources=new Map(), reads=new Map();
        for (const stmt of fn.body.statements) {
            if (tag(stmt)!=="VariableDeclaration" || spell(stmt.type)!=="int") continue;
            const key=spell(stmt.name);
            if (locals.has(key) || (stmt.initializer && !["0","c_invalidDialogControlId"].includes(spell(stmt.initializer))))
                rejected.add(key);
            locals.set(key,stmt);
        }
        for (const param of fn.parameters) rejected.add(spell(param.name));
        if (!locals.size) return new Map();
        const safe=umsEveryNode(fn.body,node=>{
            const p=node.parent;
            if (tag(node)==="CallExpression") {
                const name=call(node);
                return setters.has(name) ? sdkUI(node) :
                    pure.has(name) && !defs.has(name) && !hiddenCalls.has(name);
            }
            if (tag(node)!=="Identifier") return true;
            const key=spell(node);
            if (!locals.has(key) || node===locals.get(key).name) return true;
            if (tag(p)==="BinaryExpression" && tag(p.operatorToken)==="EqualsToken" &&
                    p.left===node && tag(p.parent)==="ExpressionStatement" && p.parent.expression===p) {
                if (["0","c_invalidDialogControlId"].includes(spell(p.right))) return true;
                if (sources.has(key)) rejected.add(key);
                sources.set(key,p.right);
            } else if (setters.has(call(p)) && p.arguments[0]===node) {
                // Attribute every setter to its source, even if the same
                // alias is consumed through several conditional branches.
                if(!reads.has(key)) reads.set(key,new Set());
                reads.get(key).add(call(p));
            } else rejected.add(key);
            return true;
        });
        if (!safe) return new Map();
        return new Map([...sources].filter(([key])=>reads.has(key) && !rejected.has(key)).map(([key,rhs])=>[rhs,reads.get(key)]));
    }
    return node=>{
        const expr=node.parent;
        if (tag(expr)!=="BinaryExpression" || expr.right!==node ||
                tag(expr.operatorToken)!=="EqualsToken" || tag(expr.left)!=="Identifier") return false;
        let fn=expr;
        while (fn && tag(fn)!=="FunctionDeclaration") fn=fn.parent;
        if (!fn?.body) return false;
        if (!cache.has(fn)) cache.set(fn,inspect(fn));
        return cache.get(fn).get(node);
    };
}


// Record actual use nodes, not just paths. A single unaccounted-for read
// can publish the old handle somewhere that a reload cannot update.
function umsControlConsumers(uses,anchors,{tag,path}) {
    const result=new Map();
    for (const [name,nodes] of uses) {
        const children=new Set(), aliases=new Set();
        for (const node of nodes) {
            if (anchors.has(node)) {
                children.add(anchors.get(node));
                continue;
            }
            const p=node.parent;
            if (tag(p)==="BinaryExpression" && tag(p.operatorToken)==="EqualsToken" &&
                p.right===node && tag(p.parent)==="ExpressionStatement" && p.parent.expression===p &&
                ["Identifier","ElementAccessExpression"].includes(tag(p.left))) {
                const dest=path(p.left);
                // The selected cell must itself be a terminal reference.
                // Its writes are checked by umsControlOrigins.
                if ((uses.get(dest)||[]).some(ref=>ref.parent.left!==ref ||
                        tag(ref.parent.operatorToken)!=="EqualsToken")) {
                    children.clear();
                    aliases.clear();
                    break;
                }
                aliases.add(dest);
                continue;
            }
            children.clear();
            aliases.clear();
            break;
        }
        if (children.size || aliases.size) result.set(name,[[...children],[...aliases]]);
    }
    return result;
}

// A helper can borrow a scalar control across a wait if every use of its
// parameter stays in an SDK control position. This is only a requirement.
// The backend must still supply a matching typed slot for every caller.
function umsBorrowedWaitSites(uses, {tag,spell,call,defs,hiddenCalls,sdkUI,containingFunction,borrowedReads}) {
    // A checked-state query in the entry guard consumes the parameter
    // before either branch. No continuation is needed for that use.
    function plain(node) {
        if (tag(node)==="PropertyAccessExpression") return plain(node.expression);
        if (tag(node)==="ElementAccessExpression") return plain(node.expression) && plain(node.argumentExpression);
        // Only SDK event getters with a catalogued zero-argument signature.
        const getter=call(node);
        if (getter && getter.startsWith("Event") && !defs.has(getter) && !hiddenCalls.has(getter))
            return umsControlArguments.get(getter)===0 && node.arguments.length===0;
        return ["Identifier","NumericLiteral","StringLiteral","TrueKeyword","FalseKeyword"].includes(tag(node));
    }
    function entryRead(fn,query) {
        const first=fn.body.statements[0];
        if (!first || tag(first)!=="IfStatement" || query.arguments.length!==2 ||
            !borrowedReads.has(call(query)) || !plain(query.arguments[1])) return false;
        let expr=first.expression;
        while (tag(expr)==="ParenthesizedExpression") expr=expr.expression;
        if (tag(expr)==="BinaryExpression" && ["==","!="].includes(spell(expr.operatorToken)) &&
            plain(expr.right)) expr=expr.left;
        while (tag(expr)==="ParenthesizedExpression") expr=expr.expression;
        return expr===query;
    }
    const cache=new Map();
    function borrowed(fn,index) {
        const param=fn.parameters[index];
        if (!param || spell(param.type)!=="int" || spell(fn.type)!=="void") return false;
        if (cache.has(param)) return cache.get(param);
        cache.set(param,false);
        const stack=[fn.body], name=spell(param.name);
        let mode=null;
        while (stack.length) {
            const node=stack.pop();
            sdk_utils.forEachChild(node,child=>{stack.push(child);});
            if (tag(node)!=="Identifier" || spell(node)!==name) continue;
            const parent=node.parent;
            if (tag(parent)!=="CallExpression" || parent.arguments[0]!==node) return false;
            if (entryRead(fn,parent)) {
                if (mode) return false;
                mode="read";
            } else {
                if (mode==="read" || !sdkUI(parent) ||
                    umsControlArities.get(call(parent))!==parent.arguments.length) return false;
                mode="frame";
            }
        }
        cache.set(param,mode);
        return mode;
    }
    const callers=[];
    for (const use of uses) {
        const parent=use.parent, name=call(parent), fn=defs.get(name);
        if (!fn || hiddenCalls.has(name) || tag(use)!=="Identifier" ||
            tag(parent)!=="CallExpression" || parent.parent.expression!==parent ||
            tag(parent.parent)!=="ExpressionStatement" || fn.parameters.length!==parent.arguments.length ||
            !parent.arguments.every(plain)) return null;
        const mode=borrowed(fn,parent.arguments.indexOf(use));
        if (!mode) return null;
        if (mode==="read") continue;
        const caller=containingFunction(parent);
        if (!caller || !defs.get(caller)) return null;
        callers.push(caller);
    }
    return callers.length ? callers : null;
}
