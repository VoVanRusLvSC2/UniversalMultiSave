// A caller may cache the owning dialog in a function-local integer.
// Keep this proof separate from constructors: it permits checking a live
// control's parent, never re-running the helper or restoring a local ID.
function umsDialogAliases(tag,spell,call,sdkUI,ownerOf) {
    const cache=new WeakMap();
    function analyze(fn) {
        const locals=new Map(), writes=new Map(), invalid=new Set();
        const stack=[fn.body,...fn.parameters];
        while (stack.length) {
            const node=stack.pop(), type=tag(node);
            sdk_utils.forEachChild(node,c=>{stack.push(c);});
            if (["VariableDeclaration","Parameter","ParameterDeclaration"].includes(type)) {
                const id=spell(node.name);
                if (locals.has(id) || node.parent!==fn.body || spell(node.type)!=="int")
                    invalid.add(id);
                locals.set(id,node);
                if (node.initializer) record(id,node,node.initializer);
            } else if (type==="BinaryExpression" && tag(node.left)==="Identifier") {
                const op=spell(node.operatorToken), id=spell(node.left);
                if (op==="=" && tag(node.parent)==="ExpressionStatement")
                    record(id,node.parent,node.right);
                else if (op.endsWith("=") && !["==","!=","<=",">="].includes(op))
                    invalid.add(id);
            } else if (["PrefixUnaryExpression","PostfixUnaryExpression"].includes(type)
                       && ["++","--"].includes(spell(node.operator))) {
                invalid.add(spell(node.operand));
            }
        }
        function record(id,stmt,rhs) {
            if (!writes.has(id)) writes.set(id,[]);
            writes.get(id).push([stmt,rhs]);
        }
        const origins=new Map();
        for (const [id,values] of writes) {
            const decl=locals.get(id);
            if (!decl || invalid.has(id)) continue;
            const list=fn.body.statements;
            values.sort((a,b)=>a[0].pos-b[0].pos);
            if (values.length===2 && values[0][0].parent===fn.body &&
                ["0","c_invalidDialogId"].includes(spell(values[0][1]))) values.shift();
            if (values.length!==1) continue;
            const [stmt,rhs]=values[0];
            if (stmt.parent!==fn.body || stmt.pos<decl.pos) continue;
            let target;
            if (call(rhs)==="DialogLastCreated" && sdkUI(rhs)) {
                target=ownerOf(list,list.indexOf(stmt));
            } else {
                let base=rhs;
                if (tag(base)==="ElementAccessExpression") {
                    if (tag(base.argumentExpression)!=="NumericLiteral" ||
                        !/^(0|[1-9]\d{0,8})$/.test(spell(base.argumentExpression))) continue;
                    base=base.expression;
                }
                while (tag(base)==="PropertyAccessExpression") base=base.expression;
                if (tag(base)!=="Identifier" || locals.has(spell(base))) continue;
                target=spell(rhs);
            }
            if (target && target!=="?") origins.set(id,[stmt.end,target]);
        }
        return origins;
    }
    return arg=>{
        if (tag(arg)!=="Identifier") return null;
        let fn=arg.parent;
        while (fn && tag(fn)!=="FunctionDeclaration") fn=fn.parent;
        if (!fn?.body) return null;
        if (!cache.has(fn)) cache.set(fn,analyze(fn));
        const source=cache.get(fn).get(spell(arg));
        return source && source[0]<=arg.pos ? source[1] : null;
    };
}

// Project an indexed window argument onto the child's saved dimensions.
// A formal integer is not an identity: every call must supply the same
// global family and pass its selector by value to a distinct parameter.
function umsParameterOwners(file,{tag,spell,path,localIndices,defs,hiddenCalls,localNames}) {
    let calls;
    const cache=new WeakMap();
    function collect() {
        calls=new Map();
        const stack=[file];
        while(stack.length) {
            const n=stack.pop();
            sdk_utils.forEachChild(n,c=>{stack.push(c);});
            if(!["Identifier","StringLiteral"].includes(tag(n))) continue;
            const key=tag(n)==="Identifier"?spell(n):spell(n).slice(1,-1);
            if(!defs.has(key)) continue;
            if(tag(n.parent)==="FunctionDeclaration" && n.parent.name===n) continue;
            if(!calls.has(key)) calls.set(key,[]);
            calls.get(key).push(n);
        }
    }
    // For scalar parents, only the window argument carries identity.
    // Other operands may compute display values, but cannot call author
    // code, modify globals or yield between reading and using the parent.
    function scalarArguments(args) {
        const constructors=new Map([["StringExternal",1],["StringToText",1],
            ["IntToText",1],["Color",3],["ColorWithAlpha",4]]);
        return args.every(arg=>umsEveryNode(arg,node=>{
            const kind=tag(node);
            if(kind==="CallExpression") {
                const name=spell(node.expression);
                return tag(node.expression)==="Identifier" && constructors.get(name)===node.arguments.length &&
                    !defs.has(name) && !hiddenCalls.has(name);
            }
            if(kind==="BinaryExpression") return ["+","-","*","/","%"].includes(spell(node.operatorToken));
            return kind!=="PostfixUnaryExpression" && !(kind==="PrefixUnaryExpression" &&
                ["++","--"].includes(spell(node.operator)));
        }));
    }
    function inspect(fn,slot) {
        const name=spell(fn.name);
        if(defs.get(name)!==fn || hiddenCalls.has(name)) return null;
        if(!calls) collect();
        let result=null;
        for(const ref of calls.get(name)||[]) {
            const invoke=ref.parent;
            if(tag(invoke)!=="CallExpression" || invoke.expression!==ref ||
               invoke.arguments.length!==fn.parameters.length) return null;
            const actual=invoke.arguments[slot], selectors=localIndices(actual);
            if(!selectors || new Set(selectors).size!==selectors.length) return null;
            const target=path(actual), root=target.split(/[.\[]/)[0];
            if(!/^(?:lib\w+_)?gv_/.test(root) || localNames.has(root)) return null;
            const axes=[];
            for(const selector of selectors) {
                const matches=invoke.arguments.map((n,i)=>spell(n)===selector?i:-1).filter(i=>i>=0);
                if(matches.length!==1 || spell(fn.parameters[matches[0]].type)!=="int") return null;
                axes.push(spell(fn.parameters[matches[0]].name));
            }
            // No sibling argument may replace the family or mutate a selector.
            if(selectors.length ? !invoke.arguments.every(n=>localIndices(n)!==null || tag(n)==="NumericLiteral")
                                : !scalarArguments(invoke.arguments)) return null;
            if(result && (target!==result.target || axes.join()!==result.axes.join())) return null;
            result={target,axes,name};
        }
        if(!result) return null;
        const tracked=new Set([spell(fn.parameters[slot].name),...result.axes]);
        const stack=[fn.body];
        while(stack.length) {
            const n=stack.pop();
            sdk_utils.forEachChild(n,c=>{stack.push(c);});
            if(tag(n)==="VariableDeclaration" && tracked.has(spell(n.name))) return null;
            if(tag(n)==="BinaryExpression" && !["==","!=","<",">","<=",">="].includes(spell(n.operatorToken))
               && spell(n.operatorToken).endsWith("=") && tracked.has(spell(n.left))) return null;
            if(["PostfixUnaryExpression","PrefixUnaryExpression"].includes(tag(n)) &&
               ["++","--"].includes(spell(n.operator)) && tracked.has(spell(n.operand))) return null;
        }
        return result;
    }
    return (arg,lhs)=>{
        if(tag(arg)!=="Identifier") return null;
        let fn=arg.parent;
        while(fn && tag(fn)!=="FunctionDeclaration") fn=fn.parent;
        if(!fn?.body) return null;
        const slot=fn.parameters.findIndex(v=>spell(v.type)==="int" && spell(v.name)===spell(arg));
        if(slot<0) return null;
        if(!cache.has(fn)) cache.set(fn,new Map());
        const memo=cache.get(fn);
        if(!memo.has(slot)) memo.set(slot,inspect(fn,slot));
        const source=memo.get(slot), indices=localIndices(lhs);
        if(!source || !indices || new Set(indices).size!==indices.length) return null;
        const axes=source.axes.map(id=>indices.indexOf(id));
        if(axes.includes(-1)) return null;
        return [source.target,axes,source.name];
    };
}

// Some editor actions publish the same control twice: once in the helper,
// then immediately in its caller. Prove the slot substitution and the final
// cursor before treating the caller's assignment as an idempotent write.
function umsRepeatedHandoff(assign,{tag,spell,call,path,claimIndices,defs,hiddenCalls,sdkUI,stockType}) {
    const stmt=assign.parent, list=stmt.parent?.statements;
    if(stmt.expression!==assign || !list || call(assign.right)!=="DialogControlLastCreated" ||
       !sdkUI(assign.right)) return false;
    const invoke=list[list.indexOf(stmt)-1]?.expression;
    if(tag(invoke)!=="CallExpression" || tag(invoke.parent)!=="ExpressionStatement") return false;
    const fn=defs.get(call(invoke));
    if(!fn || hiddenCalls.has(call(invoke)) || fn.parameters.length!==invoke.arguments.length) return false;
    const outer=claimIndices(assign.left);
    if(!outer || !outer.every(n=>/^(0|[1-9][0-9]{0,8})$/.test(n))) return false;
    const body=fn.body.statements;
    if(!body.every(s=>tag(s)==="ExpressionStatement")) return false;
    let last=body.length-1;
    const fade=body[last]?.expression;
    if(call(fade)==="DialogControlFadeTransparency" && sdkUI(fade)) {
        const [item,group,time,amount]=fade.arguments;
        if(!item || call(group)!=="PlayerGroupAll" || group.arguments.length ||
           defs.has("PlayerGroupAll") || hiddenCalls.has("PlayerGroupAll") ||
           tag(time)!=="NumericLiteral" || tag(amount)!=="NumericLiteral" ||
           !body[last-1]?.expression?.left || spell(item)!==spell(body[last-1].expression.left)) return false;
        last--;
    }
    const inner=body[last]?.expression;
    if(last<1 || tag(inner)!=="BinaryExpression" || spell(inner.operatorToken)!=="=" ||
       call(inner.right)!=="DialogControlLastCreated" || !sdkUI(inner.right) ||
       !stockType(body[last-1].expression) || path(inner.left)!==path(assign.left)) return false;
    const selectors=claimIndices(inner.left);
    if(!selectors || selectors.length!==outer.length) return false;
    for(const [axis,key] of selectors.entries()) {
        const slot=fn.parameters.findIndex(v=>spell(v.type)==="int" && spell(v.name)===key);
        if(slot<0 || spell(invoke.arguments[slot])!==outer[axis]) return false;
    }
    const root=path(inner.left).split(/[.\[]/)[0];
    if(fn.parameters.some(v=>spell(v.name)===root)) return false;
    return umsEveryNode(fn.body,n=>{
        const type=tag(n);
        if(type==="CallExpression" && !sdkUI(n) &&
           (!["Color","ColorWithAlpha","StringToText","PlayerGroupAll"].includes(call(n)) ||
             hiddenCalls.has(call(n)) || defs.has(call(n)))) return false;
        if(type==="ReturnStatement" || type==="PostfixUnaryExpression" ||
            (type==="PrefixUnaryExpression" && ["++","--"].includes(spell(n.operator)))) return false;
        if(type==="VariableDeclaration" && (spell(n.name)===root || selectors.includes(spell(n.name)))) return false;
        if(type==="BinaryExpression" && selectors.includes(spell(n.left)) &&
           !["==","!=","<",">","<=",">="].includes(spell(n.operatorToken))) return false;
        return true;
    });
}

// A generated UI builder can name a fixed cell with a temporary integer.
// Keep the original expression in Galaxy. The resolved slot is evidence
// for identity only, and only while every other use is an array subscript.
function umsFixedControlSlot(tag,spell) {
    const cache=new WeakMap();
    function scan(fn) {
        const slots=new Map(), blocked=new Set();
        for(const param of fn.parameters) blocked.add(spell(param.name));
        const stack=[...fn.body.statements];
        while(stack.length) {
            const n=stack.pop();
            sdk_utils.forEachChild(n,c=>{stack.push(c);});
            if(tag(n)!=="Identifier") continue;
            const key=spell(n), p=n.parent;
            if(blocked.has(key) || (tag(p)==="ElementAccessExpression" && p.argumentExpression===n)) continue;
            if(!slots.has(key)) slots.set(key,{});
            const entry=slots.get(key);
            if(tag(p)==="VariableDeclaration" && p.name===n && p.parent===fn.body &&
               spell(p.type)==="int" && !p.initializer && !entry.decl) {
                entry.decl=p;
            } else if(tag(p)==="BinaryExpression" && p.left===n && spell(p.operatorToken)==="=" &&
                      tag(p.parent)==="ExpressionStatement" && p.parent.parent===fn.body &&
                      tag(p.right)==="NumericLiteral" && /^(0|[1-9][0-9]{0,8})$/.test(spell(p.right)) &&
                      !entry.seed) {
                entry.seed=p;
            } else blocked.add(key);
        }
        for(const key of blocked) slots.delete(key);
        return slots;
    }
    return (block,index)=>{
        const fn=block.parent;
        if(tag(index)!=="Identifier" || tag(fn)!=="FunctionDeclaration") return;
        if(!cache.has(fn)) cache.set(fn,scan(fn));
        const entry=cache.get(fn).get(spell(index));
        if(entry?.decl && entry.seed && entry.decl.end<=entry.seed.pos && entry.seed.end<=index.pos)
            return spell(entry.seed.right);
    };
}

// Frame restoration must reject an in-range index from a different cell.
// Require the single seed to dominate every indexed use in this worker.
function umsFrameIndices(source) {
    const file=umsAnalysisFile("frame.galaxy",source);
    if(file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length ||
       file.statements.length!==1 || !file.statements[0].body) return "[]";
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>source.slice(n.pos,n.end).trim();
    const resolve=umsFixedControlSlot(tag,spell);
    const block=file.statements[0].body, stack=[block], indices=new Map();
    while(stack.length) {
        const node=stack.pop();
        sdk_utils.forEachChild(node,c=>{stack.push(c);});
        if(tag(node)!=="ElementAccessExpression" || tag(node.argumentExpression)!=="Identifier") continue;
        const key=spell(node.argumentExpression);
        const value=resolve(block,node.argumentExpression);
        if(!indices.has(key) || !value) indices.set(key,value);
    }
    return JSON.stringify([...indices].filter(([,value])=>value!==undefined));
}

// A pending destination identifies a cell, not a reconstruction route.
// Reject the entire family if any other assignment or alias can replace it.
function umsImageCellUses(source, wanted) {
    const file=umsAnalysisFile("MapScript.galaxy",source);
    if(file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return "[]";
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const text=n=>source.slice(n.pos,n.end).trim();
    const uses=new Map(JSON.parse(wanted).map(name=>[name,[]]));
    const actions=new Map([["DialogControlFadeTransparency",4],["DialogControlSetSize",4],
                           ["libNtve_gf_SetDialogItemImage",3]]);
    const initCalls=[], initialized=new Set();
    const bodies=name=>file.statements.filter(n=>tag(n)==="FunctionDeclaration" && n.body && text(n.name)===name);
    const entryNames=umsStartupSymbols(file,tag,text);
    const init=bodies(entryNames.globals), startup=bodies(entryNames.entry);
    const stack=[file];
    while(stack.length) {
        const node=stack.pop();
        sdk_utils.forEachChild(node,c=>{stack.push(c);});
        if(tag(node)==="FunctionDeclaration" && node.body && actions.has(text(node.name))) return "[]";
        if(tag(node)!=="Identifier") continue;
        const name=text(node);
        if(name===entryNames.globals && tag(node.parent)!=="FunctionDeclaration") initCalls.push(node);
        if(!uses.has(name)) continue;
        const slot=node.parent;
        if(tag(slot)==="VariableDeclaration" && slot.parent===file && slot.name===node && !slot.initializer)
            continue;
        if(tag(slot)==="ElementAccessExpression" && slot.expression===node) {
            const op=slot.parent;
            if(tag(op)==="CallExpression" && op.arguments[0]===slot &&
               actions.get(text(op.expression))===op.arguments.length) continue;
            if(tag(op)==="BinaryExpression" && op.left===slot && text(op.operatorToken)==="=" &&
               tag(op.parent)==="ExpressionStatement") {
                let fn=op;
                while(fn && tag(fn)!=="FunctionDeclaration") fn=fn.parent;
                if(fn && fn===init[0] && text(op.right)==="c_invalidDialogControlId") {
                    initialized.add(name);
                    continue;
                }
                if(fn && tag(slot.argumentExpression)==="Identifier" && tag(op.right)==="CallExpression" &&
                   text(op.right.expression)==="DialogControlLastCreated" && !op.right.arguments.length) {
                    uses.get(name).push([text(fn.name),text(slot.argumentExpression)]);
                    continue;
                }
            }
        }
        uses.delete(name);
    }
    // A later initializer would detach live controls without retiring them.
    const call=initCalls[0]?.parent;
    if(init.length!==1 || startup.length!==1 || initCalls.length!==1 ||
       tag(call)!=="CallExpression" || call.expression!==initCalls[0] || call.arguments.length ||
       tag(call.parent)!=="ExpressionStatement" || call.parent.parent!==startup[0].body)
        for(const name of initialized) uses.delete(name);
    return JSON.stringify([...uses]);
}


// A frozen slot is safe to omit from the bank only if its initializer covers
// the entire array and no other writer can reach it (umsImageCellUses).
function umsImageCellDefaults(source, requested) {
    const file=umsAnalysisFile("MapScript.galaxy",source);
    if(file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return "[]";
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const text=n=>source.slice(n.pos,n.end).trim();
    const plans=new Map(JSON.parse(requested));
    const defaults=new Map(), owners=new Map(), assignments=new Set(), rejected=new Set();
    for(const [name,[,hosts]] of plans) {
        defaults.set(name,"0");
        for(const [parent,fn] of hosts) owners.set(parent,[name,fn]);
    }
    function fullLoop(op,slot,size) {
        const block=op.parent?.parent, loop=block?.parent;
        if(tag(block)!=="Block" || block.statements.length!==1 || tag(loop)!=="ForStatement" ||
           loop.statement!==block || loop.parent!==loop.parent?.parent?.body ||
           tag(slot.argumentExpression)!=="Identifier") return false;
        const axis=text(slot.argumentExpression);
        const matches=(e,operator,value)=>tag(e)==="BinaryExpression" && text(e.left)===axis &&
            text(e.operatorToken)===operator && text(e.right)===String(value);
        return matches(loop.initializer,"=",0) && matches(loop.incrementor,"+=",1) &&
            (matches(loop.condition,"<",size) || matches(loop.condition,"<=",size-1));
    }
    const stack=[file];
    while(stack.length) {
        const n=stack.pop();
        sdk_utils.forEachChild(n,c=>{stack.push(c);});
        if(tag(n)!=="Identifier") continue;
        const name=text(n), slot=n.parent;
        if(name==="DialogDestroyAll" || (name==="DialogControlDestroyAll" && tag(slot)==="CallExpression" &&
           text(slot.arguments[0]||slot)==="c_invalidDialogId")) return "[]";
        if(!plans.has(name) && !owners.has(name)) continue;
        if(tag(slot)==="VariableDeclaration" && slot.parent===file && slot.name===n && !slot.initializer) continue;
        let fn=slot;
        while(fn && tag(fn)!=="FunctionDeclaration") fn=fn.parent;
        const caller=fn && text(fn.name);
        if(plans.has(name)) {
            if(caller===umsStartupSymbols(file,tag,text).globals) {
                if(defaults.get(name)!=="0" || !fullLoop(slot.parent,slot,plans.get(name)[0])) rejected.add(name);
                else defaults.set(name,"c_invalidDialogControlId");
            }
            continue;
        }
        const [family,worker]=owners.get(name);
        if(tag(slot)==="CallExpression" && slot.arguments[0]===n) {
            const action=text(slot.expression);
            if(action==="DialogSetVisible" || action==="DialogSetImageVisible") continue;
            if(caller===worker && ["DialogControlCreate","libNtve_gf_CreateDialogItemButton",
                "libNtve_gf_CreateDialogItemLabel"].includes(action)) continue;
        }
        if(tag(slot)==="BinaryExpression" && slot.left===n && text(slot.operatorToken)==="=" &&
           tag(slot.parent)==="ExpressionStatement" && slot.parent.parent===fn?.body) {
            if(caller===umsStartupSymbols(file,tag,text).globals && text(slot.right)==="c_invalidDialogId") continue;
            if(caller===worker && tag(slot.right)==="CallExpression" &&
               text(slot.right.expression)==="DialogLastCreated" && !slot.right.arguments.length &&
               !assignments.has(name)) {
                assignments.add(name);
                continue;
            }
        }
        rejected.add(family);
    }
    return JSON.stringify([...defaults].filter(([name])=>!rejected.has(name) &&
        plans.get(name)[1].every(([host])=>assignments.has(host) && owners.get(host)[0]===name)));
}

// A shared image cell may be released with its window only when every
// allocation in that worker belongs to the validated staged sequence.
function umsImageWindowOwners(source, requested) {
    const file=umsAnalysisFile("image-windows.galaxy",source);
    if(file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return "[]";
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const text=n=>source.slice(n.pos,n.end).trim();
    const call=n=>tag(n)==="CallExpression"?text(n.expression):"";
    const plans=new Map(JSON.parse(requested)), result=[];
    for(const [parent,[worker,members]] of plans) {
        const fn=file.statements.find(n=>tag(n)==="FunctionDeclaration" && n.body && text(n.name)===worker);
        const init=file.statements.find(n=>tag(n)==="FunctionDeclaration" && n.body && text(n.name)===umsStartupSymbols(file,tag,text).globals);
        if(!fn || !init) continue;
        const pending=new Set([parent,...members.filter(m=>!m.includes("["))]);
        for(const s of init.body.statements) {
            const n=s.expression;
            if(tag(n)!=="BinaryExpression" || text(n.operatorToken)!=="=") continue;
            const key=text(n.left);
            if(text(n.right)===(key===parent?"c_invalidDialogId":"c_invalidDialogControlId")) pending.delete(key);
        }
        if(pending.size) continue;
        let windows=0, children=0, valid=true;
        const stack=[fn.body];
        while(stack.length && valid) {
            const n=stack.pop();
            sdk_utils.forEachChild(n,c=>{stack.push(c);});
            const name=call(n);
            if(name==="DialogCreate") windows++;
            if(name==="DialogControlCreate" || name.startsWith("libNtve_gf_CreateDialogItem")) {
                if(!n.arguments.length || text(n.arguments[0])!==parent || n.parent.parent!==fn.body) valid=false;
                children++;
            }
            if(name==="DialogLastCreated" && (tag(n.parent)!=="BinaryExpression" ||
               n.parent.right!==n || text(n.parent.left)!==parent)) valid=false;
        }
        if(valid && windows===1 && children===members.length) result.push(parent);
    }
    return JSON.stringify(result);
}
