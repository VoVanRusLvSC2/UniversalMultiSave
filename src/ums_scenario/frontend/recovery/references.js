// A single constructor with immutable literal operands can be replayed safely
// when no call can mutate the result, take ownership, or create another alias.
function umsLiteralHandles(file,text,globals) {
    const factories = {
        transmissionsource: new Map([["TransmissionSource",0],["TransmissionSourceFromModel",1],
            ["TransmissionSourceFromMovie",2],["TransmissionSourceFromUnitType",2]]),
        wavetarget: new Map([["AIWaveTargetPoint",1],["AIWaveTargetPatrol",1],["AIWaveTargetMelee",1],
            ["AIWaveTargetGatherD",2],["AIWaveTargetGatherO",2],["AIWaveTargetMeleeDrop",3]]),
        aifilter: new Map([["AIFilter",1]]),
        waveinfo: new Map([["AIWaveInfoCreate",0]])
    };
    const types=new Map(globals.filter(([n,k,d])=>!d.length && Object.hasOwn(factories,k))
        .map(([n,k])=>[n,k]));
    if (!types.size) return [];
    const spell=n=>text.slice(n.pos,n.end).trim();
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const defs=new Set(file.statements.filter(n=>tag(n)==="FunctionDeclaration" && n.body).map(n=>spell(n.name)));
    const writes=new Map(), unsafe=new Set();
    function literal(n) {
        const k=tag(n);
        if(["StringLiteral","NumericLiteral","TrueKeyword","FalseKeyword"].includes(k)) return spell(n);
        if(k==="CallExpression" && spell(n.expression)==="Point" && !defs.has("Point") &&
           n.arguments.length===2 && n.arguments.every(a=>tag(a)==="NumericLiteral"))
            return "Point("+n.arguments.map(spell).join(",")+")";
        return null;
    }
    function write(name,node) {
        if(!node || tag(node)==="NullKeyword") return;
        const fn=tag(node)==="CallExpression" ? spell(node.expression) : "";
        if(!fn || defs.has(fn) || factories[types.get(name)].get(fn)!==node.arguments.length) {
            unsafe.add(name); return;
        }
        const args=node.arguments.map(literal);
        const recipe=fn+"("+args.join(",")+")";
        if(args.includes(null) || (writes.has(name) && writes.get(name)!==recipe)) unsafe.add(name);
        else writes.set(name,recipe);
    }
    const stack=[file];
    while(stack.length) {
        const n=stack.pop();
        sdk_utils.forEachChild(n,c=>{stack.push(c);});
        if(tag(n)!=="Identifier" || !types.has(spell(n))) continue;
        const name=spell(n), p=n.parent;
        if(tag(p)==="VariableDeclaration" && p.name===n && p.parent===file) {
            write(name,p.initializer); continue;
        }
        if(tag(p)==="BinaryExpression") {
            if(p.left===n && spell(p.operatorToken)==="=" && tag(p.parent)==="ExpressionStatement") {
                write(name,p.right); continue;
            }
            if(["==","!="].includes(spell(p.operatorToken)) && tag(p.left===n?p.right:p.left)==="NullKeyword") continue;
        }
        if(tag(p)==="CallExpression" && p.arguments.includes(n) && !defs.has(spell(p.expression)) &&
            ["TransmissionSendForPlayer","TransmissionSendForPlayerSelect","AIGetFilterGroup",
             "AIWaveTargetGetUnit","AIWaveTargetGetUnitGroup","AIGetUnitsInWavesWithTarget"].includes(spell(p.expression))) continue;
        unsafe.add(name);
    }
    return [...writes].filter(([name])=>!unsafe.has(name));
}

// Prove that a trigger array contains only references to named handlers.
// A dynamic subscript is fine. A computed RHS, shadow or array escape is not.
function umsDispatch(file,text,globals) {
    const arrays=new Map(globals.filter(([,t,d])=>t==="trigger" && d.length).map(([v,,d])=>[v,d.length]));
    if (!arrays.size) return [];
    const named=new Set(globals.filter(([,t,d])=>t==="trigger" && !d.length).map(([v])=>v));
    const targets=new Map(), unsafe=new Set(), stack=[file];
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>text.slice(n.pos,n.end).trim();
    while(stack.length) {
        const node=stack.pop();
        sdk_utils.forEachChild(node,c=>{stack.push(c);});
        if(tag(node)!=="Identifier") continue;
        const id=spell(node);
        if(!arrays.has(id) && !named.has(id)) continue;
        let cur=node, p=node.parent;
        if(tag(p)==="VariableDeclaration" && p.name===node && p.parent===file) {
            if(arrays.has(id) && p.initializer) unsafe.add(id);
            continue;
        }
        if(["VariableDeclaration","ParameterDeclaration"].includes(tag(p)) && p.name===node) unsafe.add(id);
        if(!arrays.has(id)) continue;
        let depth=0;
        while(tag(p)==="ElementAccessExpression" && p.expression===cur) {
            depth++; cur=p; p=p.parent;
        }
        if(depth!==arrays.get(id)) { unsafe.add(id); continue; }
        while(tag(p)==="ParenthesizedExpression") { cur=p; p=p.parent; }
        if(tag(p)==="BinaryExpression" && p.left===cur && spell(p.operatorToken)==="=") {
            if(tag(p.right)==="NullKeyword") continue;
            const rhs=spell(p.right);
            if(tag(p.right)!=="Identifier" || !named.has(rhs)) unsafe.add(id);
            else {
                if(!targets.has(id)) targets.set(id,new Set());
                targets.get(id).add(rhs);
            }
        }
    }
    return [...targets].filter(([id,set])=>!unsafe.has(id) && ![...set].some(t=>unsafe.has(t)))
        .map(([id,set])=>[id,[...set].sort()]);
}

// A derived handle can be rebound only when every assignment uses the
// same unit variable. A scope lookup may allocate another wrapper for the
// very same unit. Every owner write must therefore also update that scope.
function umsUnitHandles(file,text,globals) {
    const rule=new Map([
        ["actorscope", ["ActorScopeFromUnit","ActorScopeGetText","ActorFromScope"]],
        ["wave", ["AIUnitGetWave","AIWaveGetUnits","AIWaveState","AIWaveGoal","AIWaveUnitCount"]]
    ]);
    const kinds=new Map(globals.filter(([,k,d])=>!d.length && rule.has(k)).map(([n,k])=>[n,k]));
    if(!kinds.size) return [];
    const units=new Set(globals.filter(([,k,d])=>!d.length && k==="unit").map(([n])=>n));
    const spell=n=>text.slice(n.pos,n.end).trim();
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const defs=new Set(file.statements.filter(n=>tag(n)==="FunctionDeclaration" && n.body).map(n=>spell(n.name)));
    const owners=new Map(), unsafe=new Set(), stack=[file], writes=new Map();
    function paired(node,scope,owner) {
        const stmt=node.parent, list=stmt.parent?.statements;
        const i=list?.indexOf(stmt) ?? -1;
        if(i<0 || tag(stmt)!=="ExpressionStatement") return false;
        const expr=list[i+1]?.expression;
        return tag(expr)==="BinaryExpression" && spell(expr.left)===scope && spell(expr.operatorToken)==="=" &&
            tag(expr.right)==="CallExpression" && spell(expr.right.expression)==="ActorScopeFromUnit" &&
            expr.right.arguments.length===1 && spell(expr.right.arguments[0])===owner;
    }
    function assign(id,expr) {
        if(!expr || tag(expr)==="NullKeyword") return;
        const factory=rule.get(kinds.get(id))[0];
        if(tag(expr)!=="CallExpression" || spell(expr.expression)!==factory || defs.has(factory) ||
           expr.arguments.length!==1 || tag(expr.arguments[0])!=="Identifier") {unsafe.add(id);return;}
        const unit=spell(expr.arguments[0]);
        if(!units.has(unit) || (owners.has(id) && owners.get(id)!==unit)) unsafe.add(id);
        else owners.set(id,unit);
    }
    while(stack.length) {
        const node=stack.pop();
        sdk_utils.forEachChild(node,c=>{stack.push(c);});
        if(tag(node)!=="Identifier") continue;
        const id=spell(node), p=node.parent;
        if(!kinds.has(id) && !units.has(id)) continue;
        if(["VariableDeclaration","ParameterDeclaration"].includes(tag(p)) && p.name===node) {
            if(p.parent!==file) unsafe.add(id);
            else if(kinds.has(id)) assign(id,p.initializer);
            continue;
        }
        if(units.has(id)) {
            if(tag(p)==="BinaryExpression" && p.left===node && spell(p.operatorToken)==="=") {
                if(!writes.has(id)) writes.set(id,[]);
                writes.get(id).push(p);
            }
            continue;
        }
        if(tag(p)==="BinaryExpression") {
            if(spell(p.operatorToken)==="=" && p.left===node && tag(p.parent)==="ExpressionStatement") {
                assign(id,p.right);continue;
            }
            if(["==","!="].includes(spell(p.operatorToken)) && tag(p.left===node?p.right:p.left)==="NullKeyword") continue;
        }
        if(tag(p)==="CallExpression" && p.arguments[0]===node && !defs.has(spell(p.expression)) &&
            rule.get(kinds.get(id)).slice(1).includes(spell(p.expression))) continue;
        unsafe.add(id);
    }
    return [...owners].filter(([id,u])=>!unsafe.has(id) && !unsafe.has(u) &&
        (kinds.get(id)!=="actorscope" || (writes.get(u)||[]).every(n=>paired(n,id,u))));
}

// Return callee spans only. An argument can itself contain watched calls.
// A map-defined function is not a native factory, even with the same spelling.
function umsTriggerSites(text) {
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const names=new Set(["TriggerCreate","TriggerDestroy"]);
    let file=umsAnalysisFile("trigger-sites.galaxy",text);
    // The late-declaration diagnostic retains complete CallExpression nodes.
    // Leave it visible to the syntax audit. It doesn't invalidate callee offsets.
    const incomplete=f=>[...f.parseDiagnostics,...f.additionalSyntacticDiagnostics]
        .some(d=>String(d.messageText ?? d.message)!=="Local variables must be declared at the begining of function block");
    let prefix="";
    if (incomplete(file)) {
        prefix="void UMS_Snippet() {\n";
        file=umsAnalysisFile("trigger-snippet.galaxy",prefix+text+"\n}");
        if (incomplete(file)) return null;
    }
    const source=prefix+text;
    const spell=n=>source.slice(n.pos,n.end).trim();
    const sites=[], local=new Set(), stack=[file];
    while(stack.length) {
        const n=stack.pop();
        sdk_utils.forEachChild(n,c=>{stack.push(c);});
        if(tag(n)==="FunctionDeclaration" && n.body && names.has(spell(n.name))) local.add(spell(n.name));
        if(tag(n)!=="CallExpression" || tag(n.expression)!=="Identifier") continue;
        const name=spell(n.expression);
        if(!names.has(name)) continue;
        const a=n.arguments[0];
        const literal=n.arguments.length===1 && tag(a)==="StringLiteral" ? spell(a).slice(1,-1) : null;
        sites.push([n.expression.pos-prefix.length,name,literal]);
    }
    return JSON.stringify([sites.sort((a,b)=>a[0]-b[0]),Array.from(local)]);
}

// Extract complete event statements. The caller rewrites the identical site
// in both exported Galaxy and the editable ScriptCode element.
function umsBindingSites(text,snippet) {
    const prefix=snippet?"void UMS_BindingSnippet(){\n":"";
    const source=prefix+text+(snippet?"\n}":"");
    const file=umsAnalysisFile("binding-sites.galaxy",source);
    if (file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return "[]";
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>source.slice(n.pos,n.end).trim();
    const sites=[], local=new Set();
    function visit(n) {
        if (tag(n)==="FunctionDeclaration" && n.body) local.add(spell(n.name));
        if (tag(n)==="CallExpression" && tag(n.expression)==="Identifier") {
            const name=spell(n.expression), stmt=n.parent;
            if ((name==="TriggerAddEventTimer" || name==="TriggerAddEventDialogControl") &&
                tag(stmt)==="ExpressionStatement" && stmt.expression===n && n.arguments.length>=2)
                sites.push([n.expression.pos-prefix.length,stmt.end-prefix.length,name,n.arguments.map(spell)]);
        }
        sdk_utils.forEachChild(n,c=>{ visit(c); });
    }
    visit(file);
    return JSON.stringify(sites.filter(site=>!local.has(site[2])));
}

// Stable trigger handles and placed-object event recipes. Only replay direct
// native statements with literal arguments. Never evaluate an author's getters.
function umsRewindFacts(text) {
    const file=umsAnalysisFile("rewind.galaxy",text);
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>text.slice(n.pos,n.end).trim();
    const local=new Set(file.statements.filter(n=>tag(n)==="FunctionDeclaration" && n.body && n.name)
        .map(n=>spell(n.name)));
    const ids=new Set(), destroyed=new Set(), registered=new Set(), events=[];
    const shadowed=new Set();
    function unwrap(n) {
        while (tag(n)==="ParenthesizedExpression") n=n.expression;
        return n;
    }
    function call(n) {
        n=unwrap(n);
        if (tag(n)!=="CallExpression" || tag(n.expression)!=="Identifier") return "";
        return spell(n.expression);
    }
    function placed(n) {
        n=unwrap(n);
        const name=call(n);
        if (!(name==="UnitFromId" || name==="UMS_Placed") || local.has("UnitFromId") && name==="UnitFromId" ||
            n.arguments.length!==1) return null;
        const id=unwrap(n.arguments[0]);
        return tag(id)==="NumericLiteral" && /^[0-9]+$/.test(spell(id)) ? spell(id) : null;
    }
    function target(n) {
        n=unwrap(n);
        return tag(n)==="Identifier" && spell(n).startsWith("gt_") ? spell(n) : null;
    }
    const stack=[file];
    while (stack.length) {
        const node=stack.pop();
        sdk_utils.forEachChild(node,c=>{stack.push(c);});
        if (node.name && node.parent!==file && ["VariableDeclaration","Parameter","ParameterDeclaration"].includes(tag(node)))
            shadowed.add(spell(node.name));
        if (tag(node)!=="CallExpression") continue;
        const name=call(node), args=node.arguments;
        if (name==="UMS_RegisterTrigger" && args.length===2 && target(args[1]))
            registered.add(target(args[1]));
        if ((name==="TriggerDestroy" || name==="UMSW_WatchDestroy") && target(args[0]))
            destroyed.add(target(args[0]));
        const id=placed(node);
        if (id!==null) ids.add(id);
        const attack=name==="TriggerAddEventUnitAttacked2";
        if ((!attack && name!=="TriggerAddEventUnitDied") || local.has(name) ||
            tag(node.parent)!=="ExpressionStatement" || args.length!==(attack?3:2)) continue;
        const block=node.parent.parent;
        if (block!==file && (tag(block?.parent)!=="FunctionDeclaration" || block.parent.body!==block)) continue;
        const handle=target(args[0]), ref=unwrap(args[1]), filter=unwrap(args[2]);
        if (!handle || call(ref)!=="UnitRefFromUnit" || local.has("UnitRefFromUnit") ||
            ref.arguments.length!==1 || (attack && !["NullKeyword","StringLiteral"].includes(tag(filter)))) continue;
        const uid=placed(ref.arguments[0]);
        if (uid!==null) events.push([attack?"UnitAttacked2":"UnitDied",handle,uid,attack?", "+spell(filter):""]);
    }
    return JSON.stringify([[...registered],[...destroyed],[...ids],events.filter(row=>!shadowed.has(row[1]))]);
}

// Prove one startup factory and a closed set of uses. A direct reference
// passed to a helper, a second assignment or any listener invalidates it.
function umsTriggerFactories(source,clocks) {
    const managed=new Set(JSON.parse(clocks)), bound=new Set();
    const startup=new Set(JSON.parse(umsStartupChain(source,"InitMap")));
    if (!startup.size) return "{}";
    const file=umsAnalysisFile("source.galaxy",source);
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>source.slice(n.pos,n.end).trim();
    const names=new Set(), functions=new Set(), destroyed=new Set(), unsafe=new Set(), writes=new Map();
    for (const n of file.statements) {
        if (tag(n)==="FunctionDeclaration" && n.body) functions.add(spell(n.name));
        if (tag(n)==="VariableDeclaration" && !n.initializer && spell(n.type)==="trigger") names.add(spell(n.name));
    }
    const allowed=new Set(["TriggerDestroy","TriggerEnable","TriggerExecute","TriggerGetExecCount",
        "TriggerGetEvalCount","TriggerIsEnabled","TriggerActiveCount","TriggerStop","TriggerGetFunction"]);
    if (functions.has("TriggerCreate")) return "{}";
    const stack=[file];
    while (stack.length) {
        const node=stack.pop();
        sdk_utils.forEachChild(node,c=>{stack.push(c);});
        if (tag(node)!=="Identifier" || !names.has(spell(node))) continue;
        const key=spell(node), p=node.parent;
        if (tag(p)==="VariableDeclaration" && p.name===node && p.parent===file) continue;
        if (tag(p)==="CallExpression" && p.arguments[0]===node) {
            const fn=spell(p.expression);
            if (fn==="TriggerAddEventTimePeriodic" && !functions.has(fn) && managed.has(key) && !bound.has(key)) {
                bound.add(key);
                continue;
            }
            if (allowed.has(fn) && !functions.has(fn)) {
                if (fn==="TriggerDestroy") destroyed.add(key);
                continue;
            }
        }
        if (tag(p)==="BinaryExpression" && p.left===node && spell(p.operatorToken)==="=") {
            const expr=p.right, stmt=p.parent, block=stmt.parent, fn=block?.parent;
            if (tag(expr)==="CallExpression" && spell(expr.expression)==="TriggerCreate" &&
                expr.arguments.length===1 && tag(expr.arguments[0])==="StringLiteral" &&
                tag(stmt)==="ExpressionStatement" && tag(fn)==="FunctionDeclaration" &&
                fn.body===block && startup.has(spell(fn.name)) && !writes.has(key)) {
                const name=spell(expr.arguments[0]).slice(1,-1);
                if (functions.has(name)) { writes.set(key,name); continue; }
            }
        }
        unsafe.add(key);
    }
    return JSON.stringify(Object.fromEntries([...writes].filter(([key])=>destroyed.has(key) && !unsafe.has(key))));
}

// Bind only statically owned global names and decimal suffix constructors.
// Nested calls in IntToString are never invoked by the checkpoint adapter.
function umsTableDeclarations(source) {
    const file=umsAnalysisFile("table.galaxy",source);
    if (file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return "[[],[]]";
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>source.slice(n.pos,n.end).trim();
    const local=new Set(file.statements.filter(n=>tag(n)==="FunctionDeclaration" && n.body && n.name)
        .map(n=>spell(n.name)));
    const writes=new Map(), unsafe=new Set(), stack=[file];
    function unwrap(n) {
        while (tag(n)==="ParenthesizedExpression") n=n.expression;
        return n;
    }
    function keyOf(n) {
        n=unwrap(n);
        let width=0;
        while (tag(n)==="BinaryExpression" && spell(n.operatorToken)==="+") {
            const r=unwrap(n.right);
            if (tag(r)!=="CallExpression" || spell(r.expression)!=="IntToString" ||
                r.arguments.length!==1 || local.has("IntToString") || ++width>8) return null;
            n=unwrap(n.left);
        }
        if (tag(n)!=="StringLiteral") return null;
        const raw=spell(n).slice(1,-1);
        if (!raw || raw.startsWith("UMS") || raw.length>128 || /[\\\r\n"]/.test(raw)) return null;
        return [raw,width];
    }
    while (stack.length) {
        const node=stack.pop();
        sdk_utils.forEachChild(node,c=>{stack.push(c);});
        if (tag(node)!=="CallExpression" || tag(node.expression)!=="Identifier") continue;
        const name=spell(node.expression);
        if (!name.startsWith("DataTableSet") || node.arguments.length!==3) continue;
        const [global,key]=node.arguments;
        const parts=keyOf(key);
        if (!parts || tag(global)==="FalseKeyword") continue;
        const [raw,width]=parts, id=JSON.stringify([raw,!!width]);
        const type=name.slice("DataTableSet".length);
        const old=writes.get(id);
        if (tag(global)!=="TrueKeyword" || local.has(name) ||
            !["Int","Fixed","String","Bool","Unit"].includes(type) ||
            (old && (old[1]!==type || old[2]!==width))) unsafe.add(id);
        writes.set(id,[raw,type,Math.max(old?.[2]||0,width)]);
    }
    // A numeric suffix may overlap a longer prefix or a literal. Do not let
    // either spelling claim a key that may belong to a different codec.
    for (const [id,[key,type,width]] of writes) {
        for (let i=key.length-1;i>0 && i>=key.length-88;i--) {
            if (!"0123456789-".includes(key[i])) break;
            const parent=JSON.stringify([key.slice(0,i),true]);
            const other=writes.get(parent);
            if (!other || key.length-i>11*other[2]) continue;
            if (type!==other[1] || unsafe.has(parent) || unsafe.has(id)) {
                unsafe.add(parent);
                unsafe.add(id);
            }
        }
    }
    const fixed=[], families=[];
    for (const [id,[key,type,width]] of writes) {
        if (unsafe.has(id)) continue;
        if (!width) fixed.push([key,type]);
        else families.push([key,type,width]);
    }
    return JSON.stringify([fixed,families]);
}
