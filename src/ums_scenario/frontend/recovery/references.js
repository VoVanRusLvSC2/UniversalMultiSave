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
function umsDispatch(file,text,globals,proof=null) {
    const arrays=new Map(globals.filter(([,t,d])=>t==="trigger" && d.length).map(([v,,d])=>[v,d.length]));
    const named=new Set(globals.filter(([,t,d])=>t==="trigger" && !d.length).map(([v])=>v));
    if (!named.size) return [];
    // A record copy can overwrite every field in a single statement.
    // Accept only direct indexing followed by a declared member selection.
    const records=new Map(), members=new Map();
    for(const node of file.statements) {
        if(sdk_utils.getKindName(node.kind)!=="StructDeclaration") continue;
        const fields=node.members.filter(m=>text.slice(m.type.pos,m.type.end).trim()==="trigger")
            .map(m=>text.slice(m.name.pos,m.name.end).trim());
        if(fields.length) records.set(text.slice(node.name.pos,node.name.end).trim(),fields);
    }
    for(const [name,type,dims] of globals) {
        if(!dims.length || !records.has(type)) continue;
        arrays.set(name,dims.length);
        members.set(name,new Set(records.get(type)));
    }
    const targets=new Map(), unsafe=new Set(), stack=[file];
    const direct=[], candidates=[file];
    // Scalar aliases have zero subscripts. Distinguish their assignments
    // from owner factories before following helper arguments or table reads.
    while(candidates.length) {
        const node=candidates.pop();
        sdk_utils.forEachChild(node,c=>{candidates.push(c);});
        if(sdk_utils.getKindName(node.kind)!=="BinaryExpression" ||
           !node.left || !node.right || sdk_utils.getKindName(node.left.kind)!=="Identifier" ||
           sdk_utils.getKindName(node.right.kind)!=="Identifier" ||
           text.slice(node.operatorToken.pos,node.operatorToken.end).trim()!=="=") continue;
        const id=text.slice(node.left.pos,node.left.end).trim();
        if(named.has(id)) arrays.set(id,0);
    }
    if (!arrays.size) return [];
    const helpers=new Map(), inputs=new Map(), escapes=new Set(), indirect=[];
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>text.slice(n.pos,n.end).trim();
    while(stack.length) {
        const node=stack.pop();
        sdk_utils.forEachChild(node,c=>{stack.push(c);});
        if(tag(node)!=="Identifier") continue;
        let id=spell(node);
        // An array writer may take the reference through one typed parameter.
        // Keep all direct arguments and reject function-reference escape.
        const use=node.parent;
        if(tag(use)==="CallExpression" && use.expression===node) {
            if(!inputs.has(id)) inputs.set(id,[]);
            inputs.get(id).push(use.arguments);
        } else if(tag(use)!=="FunctionDeclaration" || use.name!==node) escapes.add(id);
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
        if(members.has(id)) {
            if(tag(p)!=="PropertyAccessExpression" || p.expression!==cur) {unsafe.add(id);continue;}
            const member=spell(p.name);
            if(!members.get(id).has(member)) continue;
            id+="."+member;
            cur=p;
            p=p.parent;
        }
        while(tag(p)==="ParenthesizedExpression") { cur=p; p=p.parent; }
        if(tag(p)==="BinaryExpression" && p.left===cur && spell(p.operatorToken)==="=") {
            if(tag(p.parent)!=="ExpressionStatement") {unsafe.add(id);continue;}
            if(tag(p.right)==="NullKeyword") continue;
            const rhs=spell(p.right);
            if(tag(p.right)!=="Identifier") unsafe.add(id);
            else if(!named.has(rhs)) {
                // Conditions and loops can skip writes. The presence bitmap
                // records actual membership, so only the possible RHSs matter.
                let fn=p.parent;
                while(fn && tag(fn)!=="FunctionDeclaration") fn=fn.parent;
                if(!fn || !fn.body) { unsafe.add(id); continue; }
                // Follow the declared trigger parameter at its actual position.
                // Other metadata arguments are never evaluated by the codec.
                const slot=fn.parameters.findIndex(v=>spell(v.name)===rhs && spell(v.type)==="trigger");
                if(slot<0 || fn.parameters.filter(v=>spell(v.name)===rhs).length!==1) {
                    unsafe.add(id); continue;
                }
                indirect.push([id,fn,p.right,slot]);
            }
            else {
                if(!targets.has(id)) targets.set(id,new Set());
                targets.get(id).add(rhs);
                direct.push([id,p.right]);
            }
        } else if (proof) {
            // Alias storage and lifetime safety are separate proofs. A table
            // may be serializable even if a consumer can retire its entries.
            if (tag(p)==="BinaryExpression" && ["!=","=="].includes(spell(p.operatorToken)) &&
                tag(p.left===cur ? p.right : p.left)==="NullKeyword") continue;
            if (tag(p)==="CallExpression" && p.arguments[0]===cur &&
                proof.safe.has(spell(p.expression)) && !proof.local.has(spell(p.expression))) continue;
            unsafe.add(id);
        }
    }
    for(const [id,fn,arg,slot] of indirect) {
        const name=spell(fn.name), calls=inputs.get(name)||[];
        const signature=name+"#"+slot;
        if(escapes.has(name) || !calls.length || helpers.has(signature)) {unsafe.add(id);continue;}
        helpers.set(signature,[id,slot,name]);
        const body=[fn.body];
        while(body.length) {
            const n=body.pop();
            sdk_utils.forEachChild(n,c=>{body.push(c);});
            if(n!==arg && tag(n)==="Identifier" && spell(n)===spell(arg)) unsafe.add(id);
        }
        for(const args of calls) {
            if(args.length!==fn.parameters.length) {unsafe.add(id);continue;}
            if(tag(args[slot])==="NullKeyword") continue;
            const rhs=spell(args[slot]);
            if(tag(args[slot])!=="Identifier" || !named.has(rhs)) {unsafe.add(id);continue;}
            if(!targets.has(id)) targets.set(id,new Set());
            targets.get(id).add(rhs);
        }
    }
    // A chain of aliases cannot be encoded as an owner identity.
    for(const [id,set] of targets) {
        if(unsafe.has(id.split(".")[0]) || [...set].some(t=>arrays.has(t))) unsafe.add(id);
    }
    if (proof) {
        for(const [id,node] of direct) {
            if(!unsafe.has(id) && !unsafe.has(spell(node))) proof.borrowed.add(node);
        }
        for (const [id,slot,name] of helpers.values()) {
            if (unsafe.has(id) || !targets.has(id) || [...targets.get(id)].some(t=>unsafe.has(t))) continue;
            for (const args of inputs.get(name)||[]) proof.borrowed.add(args[slot]);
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
function umsRewindFacts(text, catalogJSON, existing, qualified, pointJSON="[]") {
    const pointIds=new Set(JSON.parse(pointJSON));
    const file=existing || umsAnalysisFile("rewind.galaxy",text);
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>text.slice(n.pos,n.end).trim();
    const local=new Set(file.statements.filter(n=>tag(n)==="FunctionDeclaration" && n.body && n.name)
        .map(n=>spell(n.name)));
    const ids=new Set(), destroyed=new Set(), registered=new Set(), events=[];
    const catalog=JSON.parse(catalogJSON || "{}");
    const startup=catalog.events ? new Set(JSON.parse(umsStartupChain(text,"InitMap",file))) : new Set();
    const constants=new Map(Object.entries(catalog.constants||{}));
    const order=new Map();
    if (startup.size) {
        // Preserve the actual InitMap call order, not declaration order or
        // alphabetical callback names, when two triggers watch one unit.
        const bodies=new Map(file.statements.filter(n=>tag(n)==="FunctionDeclaration" &&
            n.body && startup.has(spell(n.name))).map(n=>[spell(n.name),n.body.statements]));
        const work=[...(bodies.get("InitMap")||[])].reverse();
        while (work.length) {
            const stmt=work.pop();
            if (order.has(stmt)) continue;
            order.set(stmt,order.size);
            const child=bodies.get(call(stmt.expression));
            if (child) for (let i=child.length-1;i>=0;i--) work.push(child[i]);
        }
        const scan=[file];
        while (scan.length) {
            const n=scan.pop();
            sdk_utils.forEachChild(n,c=>{scan.push(c);});
            if (n.name && ["VariableDeclaration","Parameter","ParameterDeclaration"].includes(tag(n)))
                constants.delete(spell(n.name));
        }
    }
    function literal(n,type) {
        n=unwrap(n);
        if (tag(n)==="Identifier") return constants.get(spell(n))===type;
        if (type==="bool") return ["true","false"].includes(spell(n));
        if (type==="string") return ["NullKeyword","StringLiteral"].includes(tag(n));
        if (type==="int" || type==="fixed") return tag(n)==="NumericLiteral" &&
            (type==="fixed" || /^[0-9]+$/.test(spell(n)));
        if (type==="point" && call(n)==="PointFromId" && !local.has("PointFromId") &&
            catalog.constructors?.PointFromId?.join(",")==="point,int" && n.arguments.length===1) {
            const id=spell(n.arguments[0]);
            return tag(n.arguments[0])==="NumericLiteral" && /^[1-9][0-9]*$/.test(id) && pointIds.has(Number(id));
        }
        if (type==="abilcmd" && call(n)==="AbilityCommand" && !local.has("AbilityCommand") &&
                catalog.constructors?.AbilityCommand && n.arguments.length===2)
            return tag(n.arguments[0])==="StringLiteral" && literal(n.arguments[1],"int");
        return false;
    }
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
        if (!name.startsWith("TriggerAddEventUnit") || local.has(name) ||
            tag(node.parent)!=="ExpressionStatement") continue;
        const block=node.parent.parent;
        if (block!==file && (tag(block?.parent)!=="FunctionDeclaration" || block.parent.body!==block)) continue;
        const handle=target(args[0]), ref=unwrap(args[1]);
        if (!handle) continue;
        const legacy=name==="TriggerAddEventUnitAttacked2" || name==="TriggerAddEventUnitDied";
        if (!legacy && (block===file || !startup.has(spell(block.parent.name)))) continue;
        const types=catalog.events?.[name];
        if (!types || types[0]!=="unitref" || types.length+1!==args.length) continue;
        // For range triggers the watched unit may be the center, while the
        // entering unit is a wildcard. Never replay a second dynamic handle.
        const center=name==="TriggerAddEventUnitRange" && tag(ref)==="NullKeyword" && types[1]==="unit";
        let uid=null;
        if (center) uid=placed(args[2]);
        else if (call(ref)==="UnitRefFromUnit" && !local.has("UnitRefFromUnit") && ref.arguments.length===1)
            uid=placed(ref.arguments[0]);
        if (uid===null) continue;
        const offset=center?3:2;
        if (!args.slice(offset).every((arg,i)=>literal(arg,types[offset+i-1]))) continue;
        const tail=args.slice(offset).map(arg=>", "+spell(unwrap(arg))).join("");
        if (qualified) qualified.set(node,[name.slice("TriggerAddEvent".length),handle,uid,tail,center]);
        events.push([name.slice("TriggerAddEvent".length),handle,uid,tail,center,
            order.get(node.parent) ?? (order.size+node.pos)]);

    }
    return JSON.stringify([[...registered],[...destroyed],[...ids],events.filter(row=>!shadowed.has(row[1])).sort((a,b)=>a[5]-b[5]).map(row=>row.slice(0,5))]);
}

// Prove one startup factory and a closed set of uses. A direct reference
// passed to a helper, a second assignment or any listener invalidates it.
// TriggerGetCurrent refers to the invoking callback even inside a helper.
// Follow reverse call edges to reject every callback whose handle escapes.
function umsEscapingCallbacks(file,tag,spell,bodies,permanent=false) {
    const callers=new Map(), unsafe=new Set();
    const safe=new Set(["TriggerEnable","TriggerIsEnabled","TriggerActiveCount",
        "TriggerGetExecCount","TriggerGetEvalCount","TriggerGetFunction","TriggerStop"]);
    for (const fn of file.statements) {
        if (tag(fn)!=="FunctionDeclaration" || !fn.body) continue;
        const owner=spell(fn.name), stack=[fn.body];
        while (stack.length) {
            const node=stack.pop();
            sdk_utils.forEachChild(node,c=>{stack.push(c);});
            if (tag(node)!=="CallExpression") continue;
            const name=spell(node.expression);
            if (bodies.has(name)) {
                if (!callers.has(name)) callers.set(name,new Set());
                callers.get(name).add(owner);
            }
            if (name!=="TriggerGetCurrent") continue;
            const parent=node.parent;
            // Direct non-waiting dispatch borrows the current permanent
            // trigger. It cannot transfer ownership. Execution frames and
            // any destructive uses in the callback are checked independently.
            if (permanent && node.arguments.length===0 && !bodies.has(name) &&
                tag(parent)==="CallExpression" && parent.arguments[0]===node &&
                spell(parent.expression)==="TriggerExecute" && !bodies.has("TriggerExecute") &&
                parent.arguments.length===3 && tag(parent.arguments[2])==="FalseKeyword") continue;
            if (tag(parent)==="CallExpression" && parent.arguments[0]===node &&
                safe.has(spell(parent.expression)) && !bodies.has(spell(parent.expression))) continue;
            unsafe.add(owner);
        }
    }
    for (const name of unsafe) for (const owner of callers.get(name)||[]) unsafe.add(owner);
    return unsafe;
}

// Prove that a typed argument cannot escape or destroy its trigger. The
// fixed point propagates an unsafe use backwards through nested helpers.
function umsBorrowedArguments(file,tag,spell,natives,local,type="trigger") {
    const defs=new Map(), slots=new Map(), duplicate=new Set();
    for (const fn of file.statements) {
        if (tag(fn)!=="FunctionDeclaration" || !fn.body || !fn.name) continue;
        const name=spell(fn.name);
        if (defs.has(name)) duplicate.add(name);
        defs.set(name,fn);
    }
    const key=(name,index)=>name+"#"+index;
    for (const [name,fn] of defs) {
        if (duplicate.has(name) || name.startsWith("Trigger")) continue;
        const params=new Map();
        fn.parameters.forEach((p,i)=>{
            if (spell(p.type)!==type || !p.name) return;
            params.set(spell(p.name),key(name,i));
        });
        if (!params.size) continue;
        for (const slot of params.values()) slots.set(slot,new Set());
        const stack=[fn.body];
        while (stack.length) {
            const node=stack.pop();
            sdk_utils.forEachChild(node,c=>{stack.push(c);});
            if (tag(node)!=="Identifier") continue;
            const slot=params.get(spell(node));
            if (!slots.has(slot)) continue;
            const p=node.parent;
            if (tag(p)==="CallExpression" && tag(p.expression)==="Identifier") {
                const dest=spell(p.expression), i=p.arguments.indexOf(node);
                if (i===0 && natives.has(dest) && !local.has(dest)) continue;
                if (i>=0 && defs.get(dest)?.parameters.length===p.arguments.length) {
                    slots.get(slot).add(key(dest,i));
                    continue;
                }
            }
            slots.delete(slot);
        }
    }
    // Accept a helper only after its consumers have been proved. A cycle
    // remains unknown unless it has an independent lifetime proof.
    const safe=new Set();
    let changed=true;
    while (changed) {
        changed=false;
        for (const [slot,deps] of slots) {
            if (safe.has(slot) || [...deps].some(dep=>!safe.has(dep))) continue;
            safe.add(slot);
            changed=true;
        }
    }
    return (call,arg)=>{
        const name=spell(call.expression);
        return tag(call.expression)==="Identifier" && defs.get(name)?.parameters.length===call.arguments.length
            && safe.has(key(name,call.arguments.indexOf(arg)));
    };
}

// Only a complete, straight-line startup loop creates one timer per slot.
// Every later use must borrow a timer without replacing or escaping it.
function umsStartupTimerArrays(file,tag,spell,fields,order,functions,safe) {
    const arrays=new Map(), rejected=new Set();
    if (!order) return arrays;
    const decimal=n=>tag(n)==="NumericLiteral" && /^(0|[1-9][0-9]*)$/.test(spell(n)) ? Number(spell(n)) : NaN;
    for (const n of file.statements) {
        if (tag(n)!=="VariableDeclaration" || tag(n.type)!=="ArrayType" ||
            spell(n.type.elementType)!=="timer" || n.initializer) continue;
        const key=spell(n.name), size=decimal(n.type.size);
        if (!fields.has(key+"["+size+"]") || !(size>0 && size<=2147483647)) continue;
        if (arrays.has(key)) rejected.add(key);
        arrays.set(key,{size,decl:n,created:null});
    }
    const operator=n=>tag(n)==="BinaryExpression" ? spell(n.operatorToken) : "";
    const ident=(n,key)=>tag(n)==="Identifier" && spell(n)===key;
    // The editor can store TimerLastStarted immediately back into the slot
    // passed to TimerStart. Prove identity without removing either operation.
    function sameStartedSlot(slot,assign,item) {
        if (operator(assign)!=="=" || assign.left!==slot || tag(assign.right)!=="CallExpression" ||
            !ident(assign.right.expression,"TimerLastStarted") || assign.right.arguments.length ||
            functions.has("TimerLastStarted") || functions.has("TimerStart")) return false;
        const stmt=assign.parent, block=stmt?.parent;
        if (tag(stmt)!=="ExpressionStatement" || tag(block)!=="Block") return false;
        const previous=block.statements[block.statements.indexOf(stmt)-1];
        if (tag(previous)!=="ExpressionStatement") return false;
        const start=previous.expression;
        if (tag(start)!=="CallExpression" || !ident(start.expression,"TimerStart") || start.arguments.length!==4) return false;
        const source=start.arguments[0], index=slot.argumentExpression;
        if (tag(source)!=="ElementAccessExpression" || !ident(source.expression,spell(slot.expression)) ||
            tag(source.argumentExpression)!==tag(index) || spell(source.argumentExpression)!==spell(index)) return false;
        if (decimal(index)<item.size) return true;
        if (tag(index)!=="Identifier") return false;
        let fn=block;
        while (fn && tag(fn)!=="FunctionDeclaration") fn=fn.parent;
        if (!fn || !fn.parameters.some(p=>ident(p.name,spell(index)) && spell(p.type)==="int")) return false;
        // A value parameter cannot be changed by callees if it is never
        // referenced in the duration, repeat or clock expressions.
        const pending=start.arguments.slice(1);
        while (pending.length) {
            const n=pending.pop();
            if (ident(n,spell(index))) return false;
            sdk_utils.forEachChild(n,c=>{pending.push(c);});
        }
        return true;
    }
    const scan=[file];
    while (scan.length && arrays.size) {
        const node=scan.pop();
        sdk_utils.forEachChild(node,c=>{scan.push(c);});
        if (tag(node)!=="Identifier") continue;
        const key=spell(node), item=arrays.get(key);
        if (!item || node===item.decl.name || rejected.has(key)) continue;
        const slot=node.parent, p=slot.parent;
        if (tag(slot)!=="ElementAccessExpression" || slot.expression!==node) {
            rejected.add(key); continue;
        }
        if (tag(p)==="CallExpression" && tag(p.expression)==="Identifier" && !functions.has(spell(p.expression))) {
            const name=spell(p.expression);
            if ((p.arguments[0]===slot && safe.has(name)) ||
                (name==="TriggerAddEventTimer" && p.arguments[1]===slot)) continue;
        }
        if (["==","!="].includes(operator(p))) continue;
        const stmt=p.parent, body=stmt?.parent, loop=body?.parent;
        if (sameStartedSlot(slot,p,item)) continue;
        if (item.created!==null || operator(p)!=="=" || p.left!==slot ||
            tag(p.right)!=="CallExpression" || !ident(p.right.expression,"TimerCreate") || p.right.arguments.length ||
            tag(stmt)!=="ExpressionStatement" || tag(body)!=="Block" || body.statements.length!==1 ||
            tag(loop)!=="ForStatement" || !order.has(loop) || tag(slot.argumentExpression)!=="Identifier") {
            rejected.add(key); continue;
        }
        const idx=spell(slot.argumentExpression), init=loop.initializer, step=loop.incrementor, test=loop.condition;
        const local=loop.parent.statements.some(d=>tag(d)==="VariableDeclaration" && d.pos<loop.pos &&
            spell(d.type)==="int" && spell(d.name)===idx);
        if (!local || operator(init)!=="=" || !ident(init.left,idx) || decimal(init.right)!==0 ||
            operator(step)!=="+=" || !ident(step.left,idx) || decimal(step.right)!==1 ||
            !["<","<="].includes(operator(test)) || !ident(test.left,idx) ||
            decimal(test.right)+(operator(test)==="<="?1:0)!==item.size) {
            rejected.add(key); continue;
        }
        item.created=order.get(loop);
    }
    for (const [k,v] of arrays) if (rejected.has(k) || v.created===null) arrays.delete(k);
    return arrays;
}

// Prove full initialization even when the editor emits assignments to sibling
// fields in the same for loop. Unknown calls, exits and index mutations fail.
function umsRecordLoop(statement,index,size,root,order,tag,spell,number) {
    const loop=statement.parent?.parent;
    if (tag(loop)!=="ForStatement" || !order.has(loop) || tag(index)!=="Identifier") return null;
    const op=n=>tag(n)==="BinaryExpression" ? spell(n.operatorToken) : "";
    const id=(n,key)=>tag(n)==="Identifier" && spell(n)===key;
    function valid(n,idx,outer) {
        const a=n.initializer,b=n.condition,c=n.incrementor;
        if (tag(n.statement)!=="Block" || op(a)!=="=" || !id(a.left,idx) || number(a.right)!==0 ||
            op(c)!=="+=" || !id(c.left,idx) || number(c.right)!==1 ||
            !["<","<="].includes(op(b)) || !id(b.left,idx)) return false;
        const limit=number(b.right)+(op(b)==="<="?1:0);
        if (!Number.isInteger(limit) || limit<=0 || limit>2147483647 || (outer && limit!==size)) return false;
        if (!loop.parent.statements.some(d=>tag(d)==="VariableDeclaration" && d.pos<loop.pos &&
                spell(d.type)==="int" && spell(d.name)===idx)) return false;
        for (const stmt of n.statement.statements) {
            if (stmt===statement) continue;
            if (outer && tag(stmt)==="ForStatement" && op(stmt.initializer)==="=") {
                const child=spell(stmt.initializer.left);
                if (child===idx || !valid(stmt,child,false)) return false;
                continue;
            }
            const assign=stmt.expression;
            if (tag(stmt)!=="ExpressionStatement" || op(assign)!=="=") return false;
            let target=assign.left;
            while (tag(target)==="ElementAccessExpression" || tag(target)==="PropertyAccessExpression") {
                if (tag(target)==="ElementAccessExpression" && !["Identifier","NumericLiteral"].includes(tag(target.argumentExpression))) return false;
                target=target.expression;
            }
            if (!id(target,root) || target===assign.left ||
                !["Identifier","NumericLiteral","TrueKeyword","FalseKeyword","NullKeyword"].includes(tag(assign.right))) return false;
        }
        return true;
    }
    return valid(loop,spell(index),true) ? order.get(loop) : null;
}

// Only record leaves whose full prefix chain never escapes. Reading
// another sibling is fine, copying the containing record is not.
function umsRecordTimers(file,tag,spell,fields,order,functions,safe,borrow,origins,slots) {
    const wanted=[...fields].filter(k=>k.includes("."));
    if (!wanted.length) return;
    const types=new Map(), globals=new Map();
    for (const n of file.statements) {
        const table=tag(n)==="StructDeclaration" ? types : tag(n)==="VariableDeclaration" ? globals : null;
        if (!table) continue;
        const id=spell(n.name);
        table.set(id,table.has(id)?null:n);
    }
    const byRoot=new Map();
    const literal=n=>tag(n)==="NumericLiteral" && /^(0|[1-9][0-9]*)$/.test(spell(n)) ? Number(spell(n)) : NaN;
    const constants=new Map();
    for (const [name,n] of globals) {
        if (n && spell(n.type)==="int" && n.modifiers?.some(t=>tag(t)==="ConstKeyword") && n.initializer)
            constants.set(name,literal(n.initializer));
    }
    if (constants.size) {
        const work=[file];
        while (work.length) {
            const n=work.pop();
            sdk_utils.forEachChild(n,c=>{work.push(c);});
            if (n.name && ["VariableDeclaration","Parameter","ParameterDeclaration"].includes(tag(n)) &&
                globals.get(spell(n.name))!==n) constants.delete(spell(n.name));
        }
    }
    function number(n) {
        if (tag(n)==="Identifier") return constants.get(spell(n));
        if (tag(n)==="BinaryExpression" && spell(n.operatorToken)==="+")
            return number(n.left)+number(n.right);
        return literal(n);
    }
    for (const raw of wanted) {
        const key=raw.replace(/\[\d+\]/,"[i0]");
        const parts=raw.split(".");
        const at=parts.findIndex(p=>p.includes("["));
        const size=at<0 ? 0 : Number(parts[at].split("[")[1].slice(0,-1));
        if (at>=0 && (!Number.isInteger(size) || size<=0 || size>2147483647)) continue;
        const [root,...names]=parts.map(p=>p.split("[")[0]);
        const decl=globals.get(root);
        if (!decl || decl.initializer) continue;
        function readType(type,pos) {
            if (pos!==at) return spell(type);
            return tag(type)==="ArrayType" && number(type.size)===size ? spell(type.elementType) : null;
        }
        let type=readType(decl.type,0),pos=0;
        for (const name of names) {
            const members=types.get(type)?.members.filter(m=>spell(m.name)===name);
            if (members?.length!==1 || members[0].initializer) { type=null; break; }
            type=readType(members[0].type,++pos);
        }
        if (type!=="timer") continue;
        if (!byRoot.has(root)) byRoot.set(root,[]);
        byRoot.get(root).push({key,names,decl,at,size,created:null,invalid:false});
    }
    const scan=[file];
    while (scan.length && byRoot.size) {
        const node=scan.pop();
        sdk_utils.forEachChild(node,c=>{scan.push(c);});
        if (tag(node)!=="Identifier") continue;
        next: for (const item of byRoot.get(spell(node))||[]) {
            if (node===item.decl.name || item.invalid) continue;
            let leaf=node,index=null;
            for (let depth=0;depth<=item.names.length;depth++) {
                if (depth===item.at) {
                    const slot=leaf.parent;
                    if (tag(slot)!=="ElementAccessExpression" || slot.expression!==leaf) {
                        item.invalid=true; continue next;
                    }
                    index=slot.argumentExpression;
                    leaf=slot;
                }
                if (depth===item.names.length) break;
                const name=item.names[depth];
                const access=leaf.parent;
                if (tag(access)!=="PropertyAccessExpression" || access.expression!==leaf) {
                    item.invalid=true; continue next;
                }
                if (spell(access.name)!==name) continue next;
                leaf=access;
            }
            const p=leaf.parent;
            if (tag(p)==="CallExpression" && tag(p.expression)==="Identifier") {
                const f=spell(p.expression);
                if (f==="TriggerAddEventTimer" && p.arguments[1]===leaf) continue;
                if (safe.has(f) && !functions.has(f) && p.arguments[0]===leaf) continue;
                if (borrow(p,leaf)) continue;
            }
            if (tag(p)==="BinaryExpression") {
                const op=spell(p.operatorToken);
                if (op==="==" || op==="!=") continue;
                if (op==="=" && p.left===leaf && tag(p.right)==="CallExpression" &&
                    tag(p.right.expression)==="Identifier" && spell(p.right.expression)==="TimerCreate" &&
                    !p.right.arguments.length && tag(p.parent)==="ExpressionStatement" &&
                    item.created===null) {
                    if (index) item.created=umsRecordLoop(p.parent,index,item.size,spell(node),order,tag,spell,number);
                    else if (order.has(p.parent)) item.created=order.get(p.parent);
                    if (item.created===null) item.invalid=true;
                    continue;
                }
            }
            item.invalid=true;
        }
    }
    for (const list of byRoot.values()) for (const item of list) {
        if (item.invalid || item.created===null) continue;
        origins.set(item.key,item.created);
        if (item.at>=0) slots.set(item.key,item.size);
    }
}

// An editor-only event may be retired in the initializer. The only supported
// predicate is a session constant with a matched native signature. Never run
// the author's helper again. Reject later uses, aliases and additions.
function umsStartupModes(file, tag, spell, functions, constructors, events) {
    const modes=new Map(), helpers=new Map(), duplicates=new Set();
    if (functions.has("GameIsTestMap") || functions.has("TriggerDestroy") ||
        constructors.get("GameIsTestMap")?.join()!=="bool,bool" ||
        constructors.get("TriggerDestroy")?.join()!=="void,trigger") return modes;
    const call=(n,name)=>tag(n)==="CallExpression" && tag(n.expression)==="Identifier" &&
        spell(n.expression)===name && n.arguments.length===1;
    const defs=new Set();
    for (const fn of file.statements) {
        if (tag(fn)!=="FunctionDeclaration" || !fn.body) continue;
        const name=spell(fn.name), params=fn.parameters, body=fn.body.statements;
        if (defs.has(name)) duplicates.add(name);
        defs.add(name);
        if (params.length!==1 || spell(params[0].type)!=="trigger" || body.length!==1) continue;
        const branch=body[0];
        if (tag(branch)!=="IfStatement" || !call(branch.expression,"GameIsTestMap") ||
            !["TrueKeyword","FalseKeyword"].includes(tag(branch.expression.arguments[0]))) continue;
        const yes=branch.thenStatement?.statements, no=branch.elseStatement?.statements;
        if (!yes || !no || yes.length+no.length!==1) continue;
        const stmt=(yes.length ? yes : no)[0], expr=stmt.expression;
        if (tag(stmt)!=="ExpressionStatement" || !call(expr,"TriggerDestroy") ||
            tag(expr.arguments[0])!=="Identifier" || spell(expr.arguments[0])!==spell(params[0].name)) continue;
        const test="GameIsTestMap("+spell(branch.expression.arguments[0])+")";
        helpers.set(name,yes.length ? "!"+test : test);
    }
    for (const name of duplicates) helpers.delete(name);
    if (!helpers.size) return modes;
    for (const fn of file.statements) {
        if (tag(fn)!=="FunctionDeclaration" || !fn.body) continue;
        const rows=fn.body.statements, last=rows[rows.length-1], expr=last?.expression;
        if (tag(last)!=="ExpressionStatement" || tag(expr)!=="CallExpression" ||
            !helpers.has(spell(expr.expression)) || expr.arguments.length!==1 ||
            tag(expr.arguments[0])!=="Identifier") continue;
        const name=spell(expr.arguments[0]);
        if (modes.has(name)) { modes.set(name,null); continue; }
        modes.set(name,{fn,expr,predicate:helpers.get(spell(expr.expression))});
    }
    const scan=[file];
    while (scan.length && modes.size) {
        const n=scan.pop(), p=n.parent;
        sdk_utils.forEachChild(n,c=>{scan.push(c);});
        if (tag(n)!=="Identifier") continue;
        const key=spell(n), gate=modes.get(key);
        if (p?.name===n && ["VariableDeclaration","Parameter","ParameterDeclaration"].includes(tag(p)) &&
            (helpers.has(key) || key==="GameIsTestMap" || key==="TriggerDestroy")) return new Map();
        if (!gate || p===gate.expr) continue;
        if (tag(p)==="VariableDeclaration" && p.name===n && p.parent===file) continue;
        if (p.parent?.parent===gate.fn.body) {
            if (tag(p)==="BinaryExpression" && p.left===n && call(p.right,"TriggerCreate")) continue;
            if (tag(p)==="CallExpression" && p.arguments[0]===n && events.has(spell(p.expression))) continue;
        }
        modes.delete(key);
    }
    for (const [k,v] of modes) if (!v) modes.delete(k);
    return modes;
}

function umsTriggerFactories(source,clocks,fixedEvents,manifest,variableUnits=false,placedJSON="[]",includeTimers=false) {
    // A reference is permanent only if every use preserves its lifetime.
    // Unknown consumers, aliases and writes through shadowed locals fail closed.
    const stable=typeof fixedEvents==="string";
    const catalog=stable?JSON.parse(fixedEvents):{events:{},constants:{}};
    const events=new Map(Object.entries(catalog.events));
    const borrowedSlots=new Map(Object.entries(catalog.borrowed||{}));
    const immutable=new Map(Object.entries(catalog.constants));
    const constructors=new Map(Object.entries(catalog.constructors||{}));
    const ids=new Map(Object.entries(JSON.parse(manifest||"{}")).map(([k,v])=>[k,new Set(v)]));
    const creators=new Map(), listeners=new Map();
    const managed=new Set(JSON.parse(clocks)), bound=new Set();
    const file=umsAnalysisFile("source.galaxy",source);
    const placed = new Map(), subscriptions = new Map();
    if (stable && placedJSON!=="[]") {
        const planned = new Set(JSON.parse(placedJSON).map(row=>JSON.stringify(row)));
        const sites = new Map();
        umsRewindFacts(source,fixedEvents,file,sites,JSON.stringify([...(ids.get("PointFromId") || [])]));
        for (const [node,row] of sites) {
            if (planned.has(JSON.stringify(row))) placed.set(node,row);
        }
    }
    const timerFields=ids.get("timerFields");
    const order=timerFields?.size && events.has("TriggerAddEventTimer") ? new Map() : null;
    const startup=new Set(JSON.parse(umsStartupChain(source,"InitMap",file,order,stable && ids.has("libraryStartup"))));
    if (!startup.size) return "{}";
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
    const modes=stable && ids.has("modeGates") ? umsStartupModes(file,tag,spell,functions,constructors,events) : new Map();
    const borrowed=new Set();
    let borrows=null;
    if (stable) {
        const declarations=[];
        for (const v of file.statements) {
            if (tag(v)!=="VariableDeclaration" || v.modifiers?.some(m=>tag(m)==="ConstKeyword")) continue;
            let t=v.type;
            const dims=[];
            while (tag(t)==="ArrayType") { dims.push(spell(t.size)); t=t.elementType; }
            declarations.push([spell(v.name),spell(t),dims]);
        }
        const safe=new Set(allowed);
        safe.delete("TriggerDestroy");
        umsDispatch(file,source,declarations,{safe,local:functions,borrowed});
        borrows=umsBorrowedArguments(file,tag,spell,safe,functions);
    }
    // A native wildcard never identifies an object created in a later session.
    // Reject look-alike constants declared inside the map, including parameters.
    const playerSelectors=new Map(), playerGroups=new Set(), shadowedSelectors=new Set();
    if(ids.get("observePlayers")?.size) {
        for(const n of file.statements) {
            if(tag(n)==="VariableDeclaration" && spell(n.type)==="playergroup") playerGroups.add(spell(n.name));
        }
    }
    const exposed=stable?umsEscapingCallbacks(file,tag,spell,functions,true):new Set();
    if (stable) {
        const declared=new Set(), ambiguous=new Set();
        const scan=[file];
        while (scan.length) {
            const n=scan.pop();
            sdk_utils.forEachChild(n,c=>{scan.push(c);});
            if (n.name && ["VariableDeclaration","Parameter","ParameterDeclaration"].includes(tag(n))) {
                const name=spell(n.name);
                if (declared.has(name) || immutable.has(name)) ambiguous.add(name);
                declared.add(name);
                borrowedSlots.delete(name);
                shadowedSelectors.add(name);
                immutable.delete(name);
            }
            if (tag(n)==="FunctionDeclaration" && n.name) borrowedSlots.delete(spell(n.name));
            if (tag(n)==="CallExpression" && spell(n.expression)==="TriggerFind") {
                if (tag(n.arguments[0])!=="StringLiteral") return "{}";
                exposed.add(spell(n.arguments[0]).slice(1,-1));
            }
        }
        for(const name of ambiguous) playerGroups.delete(name);
        // Follow immutable aliases in declaration order. Never evaluate map
        // code, infer a type from a name, or accept a shadowed SDK constant.
        for (const n of file.statements) {
            if (tag(n)!=="VariableDeclaration" || !n.initializer ||
                !n.modifiers?.some(t=>tag(t)==="ConstKeyword")) continue;
            const name=spell(n.name), type=spell(n.type);
            if (ambiguous.has(name) || functions.has(name)) continue;
            let value=n.initializer;
            while (tag(value)==="ParenthesizedExpression") value=value.expression;
            if (!value) continue;
            const kind=tag(value), raw=spell(value);
            if ((kind==="Identifier" && immutable.get(raw)===type) ||
                (kind==="NumericLiteral" && (type==="fixed" ||
                    (type==="int" && /^(?:0|[1-9][0-9]*)$/.test(raw) && Number(raw)<=2147483647))) ||
                (kind==="StringLiteral" && type==="string") ||
                (type==="bool" && (raw==="true" || raw==="false"))) immutable.set(name,type);
        }
    }
    const timerOrigins=new Map(), recordSlots=new Map();
    let timerArrays=new Map();
    if (order && !functions.has("TimerCreate") && !functions.has("TriggerAddEventTimer")) {
        const candidates=new Set(), rejected=new Set();
        for (const n of file.statements) {
            if (tag(n)!=="VariableDeclaration" || spell(n.type)!=="timer" || n.initializer) continue;
            const key=spell(n.name);
            if (candidates.has(key)) rejected.add(key);
            if (timerFields.has(key)) candidates.add(key);
        }
        const scan=[file];
        const safeTimer=new Set(["TimerStart","TimerRestart","TimerPause","TimerGetRemaining",
            "TimerGetDuration","TimerGetElapsed","TimerIsPaused","TimerWindowCreate","libNtve_gf_StopTimer"]);
        timerArrays=umsStartupTimerArrays(file,tag,spell,timerFields,order,functions,safeTimer);
        for (const [key,item] of timerArrays) timerOrigins.set(key+"[i0]",item.created);
        const borrowsTimer=umsBorrowedArguments(file,tag,spell,safeTimer,functions,"timer");
        umsRecordTimers(file,tag,spell,timerFields,order,functions,safeTimer,borrowsTimer,timerOrigins,recordSlots);
        while (scan.length && candidates.size) {
            const n=scan.pop();
            sdk_utils.forEachChild(n,c=>{scan.push(c);});
            if (tag(n)!=="Identifier" || !candidates.has(spell(n))) continue;
            const key=spell(n), p=n.parent;
            if (tag(p)==="VariableDeclaration" && p.name===n && p.parent===file &&
                spell(p.type)==="timer" && !p.initializer) continue;
            if (tag(p)==="CallExpression") {
                const f=spell(p.expression);
                if (f==="TriggerAddEventTimer" && p.arguments[1]===n) continue;
                if (p.arguments[0]===n && safeTimer.has(f) && !functions.has(f)) continue;
                if (borrowsTimer(p,n)) continue;
            }
            if (tag(p)==="BinaryExpression" && p.left===n && spell(p.operatorToken)==="=" &&
                tag(p.right)==="CallExpression" && spell(p.right.expression)==="TimerCreate" &&
                !p.right.arguments.length && tag(p.parent)==="ExpressionStatement" &&
                order.has(p.parent) && !timerOrigins.has(key)) {
                timerOrigins.set(key,order.get(p.parent));
                continue;
            }
            rejected.add(key);
        }
        for (const key of rejected) timerOrigins.delete(key);
    }
    const unitPaths=new Map(), rangePoints=new Map();
    function placedCenter(arg,trigger) {
        const name=spell(arg.expression), args=arg.arguments;
        if (name==="PointWithOffset") {
            if (constructors.get(name)?.join(",")!=="point,point,fixed,fixed" || args.length!==3 ||
                !fixedArgument(args[1],"fixed",trigger) || !fixedArgument(args[2],"fixed",trigger)) return false;
            arg=args[0];
        }
        if (tag(arg)==="CallExpression" && spell(arg.expression)==="PointFromId")
            return fixedArgument(arg,"point",trigger);
        if (!ids.get("rangeUnits")?.size || tag(arg)!=="CallExpression" ||
            spell(arg.expression)!=="UnitGetPosition" || functions.has("UnitGetPosition") ||
            constructors.get("UnitGetPosition")?.join(",")!=="point,unit" || arg.arguments.length!==1) return false;
        const unit=arg.arguments[0];
        if (tag(unit)!=="CallExpression" || spell(unit.expression)!=="UnitFromId" || functions.has("UnitFromId") ||
            constructors.get("UnitFromId")?.join(",")!=="unit,int" || unit.arguments.length!==1 ||
            tag(unit.arguments[0])!=="NumericLiteral") return false;
        const id=spell(unit.arguments[0]);
        if (!/^[1-9][0-9]*$/.test(id) || !ids.get("rangeUnits").has(Number(id))) return false;
        if (!rangePoints.has(trigger)) rangePoints.set(trigger,[]);
        rangePoints.get(trigger).push([arg.pos,id]);
        return true;
    }
    // Anonymous regions are owned by the subscription. Reject even an indirect
    // escape through the event context before proving a persistent listener.
    let isolatedRegions;
    function regionsStayPrivate() {
        if (isolatedRegions!==undefined) return isolatedRegions;
        isolatedRegions=false;
        if (constructors.get("EventUnitRegion")?.join()!=="region" ||
            constructors.get("RegionGetCenter")?.join()!=="point,region" ||
            functions.has("RegionGetCenter") || functions.has("EventUnitRegion")) return false;
        const pending=[file];
        while (pending.length) {
            const n=pending.pop();
            sdk_utils.forEachChild(n,c=>{pending.push(c);});
            if (tag(n)!=="Identifier") continue;
            const key=spell(n);
            if (key==="RegionLastCreated") return false;
            if (key!=="EventUnitRegion") continue;
            const call=n.parent, use=call.parent;
            if (tag(call)!=="CallExpression" || call.expression!==n || call.arguments.length) return false;
            if (tag(use)==="CallExpression" && spell(use.expression)==="RegionGetCenter" &&
                use.arguments.length===1 && use.arguments[0]===call) continue;
            if (tag(use)==="BinaryExpression" && ["==","!="].includes(spell(use.operatorToken))) continue;
            return false;
        }
        return isolatedRegions=true;
    }
    // Only the registration owns this new shape. A bound can move later.
    // Compare the actual registered geometry, never rerun the source getter.
    const sampledAreas=new Map();
    function boundsSite(node,name,args,trigger) {
        if(!ids.get("observeBounds")?.size || sampledAreas.has(trigger) ||
            !ids.get("RegionFromId")?.size || !regionsStayPrivate()) return false;
        const event=node.parent, native="TriggerAddEventUnitRegion";
        if(tag(event)!=="CallExpression" || spell(event.expression)!==native ||
            shadowedSelectors.has(native) || events.get(native)?.join()!=="unitref,region,bool" ||
            event.arguments[2]!==node || tag(event.arguments[1])!=="NullKeyword" ||
            !["TrueKeyword","FalseKeyword"].includes(tag(event.arguments[3]))) return false;
        const matches=(a,names,signature)=>tag(a)==="CallExpression" &&
            names.includes(spell(a.expression)) && a.arguments.length===signature.length-1 &&
            constructors.get(spell(a.expression))?.join()===signature.join() &&
            !functions.has(spell(a.expression)) && !shadowedSelectors.has(spell(a.expression));
        function anchor(a) {
            if(!matches(a,["RegionGetBoundsMin","RegionGetBoundsMax"],["point","region"])) return null;
            const r=a.arguments[0];
            if(!matches(r,["RegionFromId"],["region","int"]) ||
                !fixedArgument(r,"region",trigger)) return null;
            return spell(a.expression)+"(RegionFromId("+spell(r.arguments[0])+"))";
        }
        let shape;
        if(name==="RegionCircle" && matches(node,[name],["region","point","fixed"])) {
            const center=anchor(args[0]);
            if(!center || tag(args[1])!=="NumericLiteral" || !/^[0-9]+(?:\.[0-9]+)?$/.test(spell(args[1])) ||
                !(Number(spell(args[1]))>0 && Number(spell(args[1]))<524288)) return false;
            shape=name+"("+center+","+spell(args[1])+")";
        } else if(name==="RegionRect" && matches(node,[name],["region","fixed","fixed","fixed","fixed"])) {
            const coords=[];
            for(const a of args) {
                if(!matches(a,["PointGetX","PointGetY"],["fixed","point"])) return false;
                const point=anchor(a.arguments[0]);
                if(!point) return false;
                coords.push(spell(a.expression)+"("+point+")");
            }
            shape=name+"("+coords.join(",")+")";
        } else return false;
        sampledAreas.set(trigger,[shape,spell(event.arguments[3])]);
        return true;
    }
    function literalRegion(node,name,args) {
        const owner=node.parent;
        if (tag(owner)!=="CallExpression" || spell(owner.expression)!=="TriggerAddEventUnitRegion" ||
            owner.arguments[2]!==node || !regionsStayPrivate()) return false;
        const fixed=n=>tag(n)==="NumericLiteral" && /^(0|[1-9][0-9]*)(\.[0-9]+)?$/.test(spell(n)) &&
            Number(spell(n))<524288;
        if (name==="RegionRect") return args.length===4 && args.every(fixed);
        const [center,radius]=args;
        return args.length===2 && fixed(radius) && Number(spell(radius))>0 &&
            tag(center)==="CallExpression" && spell(center.expression)==="Point" &&
            !functions.has("Point") && constructors.get("Point")?.join()==="point,fixed,fixed" &&
            center.arguments.length===2 && center.arguments.every(fixed);
    }
    // Only the player parameter is dynamic. Store the integer returned at
    // registration, never re-evaluate a mutable player group at checkpoint time.
    function samplePlayer(event,node,key) {
        if(!ids.get("observePlayers")?.size || tag(node)!=="CallExpression" ||
           spell(node.expression)!=="PlayerGroupPlayer" || node.arguments.length!==2 ||
           functions.has("PlayerGroupPlayer") || shadowedSelectors.has("PlayerGroupPlayer") ||
           constructors.get("PlayerGroupPlayer")?.join()!=="int,playergroup,int") return false;
        const name=spell(event.expression);
        if(shadowedSelectors.has(name)) return false;
        if(name==="TriggerAddEventDialogControl") {
            if(events.get(name)?.join()!=="int,int,int" || spell(event.arguments[2])!=="c_invalidDialogControlId" ||
               immutable.get("c_invalidDialogControlId")!=="int") return false;
        } else if(name!=="TriggerAddEventPlayerPropChange" || events.get(name)?.join()!=="int,int") return false;
        const [group,index]=node.arguments;
        if(tag(index)!=="NumericLiteral" || !/^[1-9][0-9]*$/.test(spell(index)) ||
           Number(spell(index))>2147483647) return false;
        if(tag(group)==="Identifier") {
            if(!playerGroups.has(spell(group))) return false;
        } else if(tag(group)!=="CallExpression" || spell(group.expression)!=="PlayerGroupActive" ||
                  group.arguments.length || functions.has("PlayerGroupActive") || shadowedSelectors.has("PlayerGroupActive") ||
                  constructors.get("PlayerGroupActive")?.join()!=="playergroup") return false;
        if(!playerSelectors.has(key)) playerSelectors.set(key,[]);
        playerSelectors.get(key).push([event.pos,name,tag(group)==="Identifier" ? spell(group) : "PlayerGroupActive()",spell(index)]);
        return true;
    }
    function fixedArgument(arg,type,trigger) {
        const kind=tag(arg), raw=spell(arg);
        if (type==="timer") {
            const stmt=arg.parent?.parent;
            if (kind==="ElementAccessExpression" && tag(arg.expression)==="Identifier") {
                const item=timerArrays.get(spell(arg.expression));
                const slot=spell(arg.argumentExpression);
                return !!item && order.has(stmt) && order.get(stmt)>item.created &&
                    tag(arg.argumentExpression)==="NumericLiteral" && /^(0|[1-9][0-9]*)$/.test(slot) &&
                    Number(slot)<item.size;
            }
            if (recordSlots.size && order.has(stmt)) {
                let current=arg, path="", index=null;
                while (tag(current)==="PropertyAccessExpression" || tag(current)==="ElementAccessExpression") {
                    if (tag(current)==="PropertyAccessExpression") path="."+spell(current.name)+path;
                    else {
                        const slot=current.argumentExpression;
                        if (index!==null || tag(slot)!=="NumericLiteral" || !/^(0|[1-9][0-9]*)$/.test(spell(slot)))
                            return false;
                        index=Number(spell(slot));
                        path="[i0]"+path;
                    }
                    current=current.expression;
                }
                if (index!==null && tag(current)==="Identifier") {
                    path=spell(current)+path;
                    return recordSlots.has(path) && index<recordSlots.get(path) &&
                        order.get(stmt)>timerOrigins.get(path);
                }
            }
            return (kind==="Identifier" || kind==="PropertyAccessExpression") && timerOrigins.has(raw) && order.has(stmt) &&
                order.get(stmt)>timerOrigins.get(raw);
        }
        if (raw==="null") return !["int","bool","fixed"].includes(type);
        if (type==="bool" && (raw==="true" || raw==="false")) return true;
        if (kind==="NumericLiteral") return type==="int" || type==="fixed";
        if (kind==="StringLiteral") return type==="string";
        if (kind==="Identifier") return immutable.has(raw) && immutable.get(raw)===type;
        if (kind!=="CallExpression") return false;
        const name=spell(arg.expression), args=arg.arguments;
        if (functions.has(name)) return false;
        if (name==="RegionEntireMap") return type==="region" && !args.length;
        const signature=constructors.get(name);
        if (!signature || signature[0]!==type || args.length+1!==signature.length) return false;
        if (name==="UnitFromId") return false;
        if (name==="UnitGetPosition" || name==="PointWithOffset") {
            const event=arg.parent;
            return type==="point" && tag(event)==="CallExpression" &&
                spell(event.expression)==="TriggerAddEventUnitRangePoint" && event.arguments[2]===arg &&
                tag(event.arguments[1])==="NullKeyword" && placedCenter(arg,trigger);
        }
        if (name==="UnitRefToUnit") return false;
        if (name==="UnitRefFromVariable") {
            if (!variableUnits || type!=="unitref" || signature[1]!=="string" ||
                functions.has("UnitRefToUnit") || constructors.get("UnitRefToUnit")?.join(",")!=="unit,unitref" ||
                tag(args[0])!=="StringLiteral") return false;
            const path=spell(args[0]).slice(1,-1);
            // The caller must also prove a serialized unit field and all index bounds.
            if (!/^[A-Za-z_]\w*(?:\.[A-Za-z_]\w*|\[(?:0|[1-9][0-9]*)\])*$/.test(path)) return false;
            if (!unitPaths.has(trigger)) unitPaths.set(trigger,new Set());
            unitPaths.get(trigger).add(path);
            return true;
        }
        if (name==="RegionRect" || name==="RegionCircle") return literalRegion(arg,name,args) || boundsSite(arg,name,args,trigger);
        if (name==="RegionFromName") {
            if (tag(args[0])!=="StringLiteral") return false;
            const key=spell(args[0]).slice(1,-1);
            return !key.includes("\\") && ids.get(name)?.has(key)===true;
        }
        if (name==="AbilityCommand") {
            return tag(args[0])==="StringLiteral" && tag(args[1])==="NumericLiteral" &&
                /^(0|[1-9][0-9]*)$/.test(spell(args[1])) && Number(spell(args[1]))<=2147483647;
        }
        return tag(args[0])==="NumericLiteral" && /^(0|[1-9][0-9]*)$/.test(spell(args[0])) &&
            ids.get(name)?.has(Number(spell(args[0])))===true;
    }
    // A runtime event owns its circle. Capture the point when the event is
    // registered. The point expression can depend on live map variables.
    const replay=ids.has("dynamicCircles"), circles=new Map(), retains=new Set();
    function dynamicCircle(event,key) {
        if (!replay || tag(event.parent)!=="ExpressionStatement" ||
            events.get("TriggerAddEventUnitRegion")?.join()!=="unitref,region,bool" ||
            event.arguments.length!==4 || tag(event.arguments[1])!=="NullKeyword" ||
            !["TrueKeyword","FalseKeyword"].includes(tag(event.arguments[3])) ||
            !regionsStayPrivate()) return false;
        const area=event.arguments[2];
        if (tag(area)!=="CallExpression" || spell(area.expression)!=="RegionCircle" ||
            constructors.get("RegionCircle")?.join()!=="region,point,fixed" || area.arguments.length!==2 ||
            ["TriggerAddEventUnitRegion","RegionCircle","TriggerCreate","TriggerDestroy","Point","PointGetX","PointGetY"]
                .some(name=>functions.has(name) || shadowedSelectors.has(name))) return false;
        const [point,radius]=area.arguments;
        if (!["Identifier","ElementAccessExpression","PropertyAccessExpression"].includes(tag(point)) ||
            tag(radius)!=="NumericLiteral" || !/^[0-9]+(?:\.[0-9]+)?$/.test(spell(radius)) ||
            !(Number(spell(radius))>0 && Number(spell(radius))<524288)) return false;
        const site=[event.pos,spell(point),spell(radius),spell(event.arguments[3])];
        if (!circles.has(key)) circles.set(key,[]);
        circles.get(key).push(site);
        return true;
    }
    const stack=[file];
    while (stack.length) {
        const node=stack.pop();
        sdk_utils.forEachChild(node,c=>{stack.push(c);});
        if (tag(node)!=="Identifier" || !names.has(spell(node))) continue;
        const key=spell(node), p=node.parent;
        if (tag(p)==="VariableDeclaration" && p.name===node && p.parent===file) continue;
        if (modes.get(key)?.expr===p) continue;
        if (replay && tag(p)==="CallExpression" && (borrowedSlots.has(spell(p.expression)) ||
            spell(p.expression)==="TriggerWaitForTrigger")) retains.add(key);
        if (borrowed.has(node) || (borrows && tag(p)==="CallExpression" && borrows(p,node))) continue;
        // The skip scope is serialized in the caller frame. Its callback is
        // a borrowed global, never an event binding on the target trigger.
        if (stable && tag(p)==="CallExpression" && tag(p.expression)==="Identifier") {
            const fn=spell(p.expression), slot=borrowedSlots.get(fn);
            if (slot && !functions.has(fn) &&
                p.arguments.length===slot[0] && p.arguments[slot[1]]===node) continue;
        }
        if (tag(p)==="CallExpression" && p.arguments[0]===node) {
            const fn=spell(p.expression);
            const clock=fn==="TriggerAddEventTimePeriodic" || fn==="TriggerAddEventTimeElapsed";
            // SC2 dispatches literal zero every game tick. Keep the native
            // subscription and suspend only its private listener during IO.
            const tick=stable && fn==="TriggerAddEventTimePeriodic" && !managed.has(key) &&
                p.arguments.length===3 && tag(p.arguments[1])==="NumericLiteral" &&
                /^0(?:\.0+)?$/.test(spell(p.arguments[1])) && tag(p.arguments[2])==="Identifier" &&
                spell(p.arguments[2])==="c_timeGame" && immutable.get("c_timeGame")==="int";
            if (stable && !functions.has(fn) && (events.has(fn) || tick || (clock && managed.has(key)))) {
                if (fn==="TriggerAddEventUnitRegion" && dynamicCircle(p,key)) continue;
                const stmt=p.parent, block=stmt.parent, init=block?.parent;
                if (tag(stmt)!=="ExpressionStatement" || tag(init)!=="FunctionDeclaration" ||
                        init.body!==block || !startup.has(spell(init.name))) {
                    unsafe.add(key);
                    continue;
                }
                if (!listeners.has(key)) listeners.set(key,[]);
                listeners.get(key).push([fn,init,p.pos]);
                if (placed.has(p)) {
                    const row=placed.get(p);
                    if (!subscriptions.has(key)) subscriptions.set(key,new Set());
                    const signatures=subscriptions.get(key);
                    if (signatures.has(JSON.stringify(row))) unsafe.add(key);
                    signatures.add(JSON.stringify(row));
                    continue;
                }
                if (tick && !bound.has(key)) {
                    bound.add(key);
                    continue;
                }
                if (!clock) {
                    const types=events.get(fn);
                    if (types.length+1!==p.arguments.length ||
                            !p.arguments.slice(1).every((arg,i)=>fixedArgument(arg,types[i],key) ||
                                (i===0 && samplePlayer(p,arg,key)))) unsafe.add(key);
                    continue;
                }
            }
            if (clock && !functions.has(fn) && managed.has(key) && !bound.has(key)) {
                bound.add(key);
                continue;
            }
            // The waiting caller retains its own continuation. The target
            // trigger itself is only borrowed for the native subscription.
            if (stable && fn==="TriggerWaitForTrigger" && !functions.has(fn) &&
                    p.arguments.length===2 && ["TrueKeyword","FalseKeyword"].includes(tag(p.arguments[1]))) continue;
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
                if (functions.has(name)) {
                    writes.set(key,name);
                    creators.set(key,[fn,p.pos]);
                    continue;
                }
            }
        }
        unsafe.add(key);
    }
    if (stable) {
        const result=Object.create(null);
        for (const [key,callback] of writes) {
            if (exposed.has(callback) || unsafe.has(key) || destroyed.has(key) || !/^[a-zA-Z_]\w*$/.test(callback)) continue;
            const [owner,start]=creators.get(key);
            const uses=listeners.get(key)||[];
            if (replay) {
                if (!circles.has(key) || uses.length || retains.has(key) || managed.has(key) ||
                    [...writes.values()].filter(x=>x===callback).length!==1) continue;
                const rows=circles.get(key).sort((a,b)=>a[0]-b[0]).map(r=>r.slice(1));
                if (rows.some(r=>r[1]!==rows[0][1] || r[2]!==rows[0][2])) continue;
                result[key]=[callback,rows];
                continue;
            }
            if (modes.has(key) && modes.get(key).fn!==owner) continue;
            if (uses.some(([,fn,pos])=>fn!==owner || pos<=start)) continue;
            if (bound.has(key) && !managed.has(key) && uses.length!==1) continue;
            if (rangePoints.has(key) && (uses.length!==rangePoints.get(key).length ||
                [...writes.values()].filter(x=>x===callback).length!==1)) continue;
            if (sampledAreas.has(key) && (uses.length!==1 ||
                [...writes.values()].filter(x=>x===callback).length!==1)) continue;
            if (playerSelectors.has(key) && (uses.length!==playerSelectors.get(key).length ||
                [...writes.values()].filter(x=>x===callback).length!==1)) continue;
            if (subscriptions.has(key) && unitPaths.has(key)) continue;
            result[key]=[callback,uses.map(([name])=>name)];
            if (subscriptions.has(key)) result[key].push([], [...subscriptions.get(key)].map(s=>JSON.parse(s)));
            if (unitPaths.has(key)) result[key].push([...unitPaths.get(key)].sort());
        }
        if (ids.has("modeGates")) return JSON.stringify([result,
            Object.fromEntries([...modes].filter(([key])=>result[key]).map(([key,v])=>[key,v.predicate]))]);
        return JSON.stringify(includeTimers ? [result,[...timerOrigins.keys()].sort(),Object.fromEntries([...rangePoints].map(([key,rows])=>[key,rows.sort((a,b)=>a[0]-b[0]).map(r=>r[1])])),
            Object.fromEntries([...playerSelectors].map(([key,rows])=>[key,rows.sort((a,b)=>a[0]-b[0]).map(r=>r.slice(1))])),Object.fromEntries(sampledAreas)] : result);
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
            !["Int","Fixed","String","Bool","Unit","UnitGroup","PlayerGroup"].includes(type) ||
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

// Only observe imported handles. Never replay a library initializer or its events.
// A library can have a guarded InitLib, so its availability is checked at runtime.
function umsImportedTriggers(source,requested) {
    const file=umsAnalysisFile("imported.galaxy",source);
    if (file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return "{}";
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>source.slice(n.pos,n.end).trim();
    const names=new Set(JSON.parse(requested)), invalid=new Set(), bodies=new Set(), declared=new Set();
    const bindings=new Map(), stack=[file];
    for (const n of file.statements) {
        if (tag(n)==="FunctionDeclaration" && n.body) bodies.add(spell(n.name));
        if (tag(n)==="VariableDeclaration" && spell(n.type)==="trigger" && !n.initializer) {
            const name=spell(n.name);
            if (declared.has(name)) invalid.add(name);
            declared.add(name);
        }
    }
    const consumers=new Set(["TriggerEnable","TriggerExecute","TriggerStop","TriggerIsEnabled",
        "TriggerActiveCount","TriggerGetFunction","TriggerGetExecCount","TriggerGetEvalCount"]);
    if (bodies.has("TriggerCreate")) return "{}";
    const exposed=umsEscapingCallbacks(file,tag,spell,bodies);
    while (stack.length) {
        const node=stack.pop();
        sdk_utils.forEachChild(node,c=>{stack.push(c);});
        if (tag(node)==="CallExpression" && spell(node.expression)==="TriggerFind") {
            if (tag(node.arguments[0])!=="StringLiteral") return "{}";
            exposed.add(spell(node.arguments[0]).slice(1,-1));
        }
        if (tag(node)!=="Identifier" || !names.has(spell(node))) continue;
        const key=spell(node), p=node.parent;
        if (tag(p)==="VariableDeclaration" && p.name===node && p.parent===file) continue;
        if (tag(p)==="CallExpression" && p.arguments[0]===node) {
            const fn=spell(p.expression);
            if (!bodies.has(fn) && (consumers.has(fn) || fn.startsWith("TriggerAddEvent"))) continue;
        }
        if (tag(p)==="BinaryExpression" && p.left===node && spell(p.operatorToken)==="=") {
            const expr=p.right;
            if (tag(expr)==="CallExpression" && spell(expr.expression)==="TriggerCreate" &&
                expr.arguments.length===1 && tag(expr.arguments[0])==="StringLiteral" && !bindings.has(key)) {
                const callback=spell(expr.arguments[0]).slice(1,-1);
                if (bodies.has(callback) && !exposed.has(callback)) {bindings.set(key,callback);continue;}
            }
        }
        invalid.add(key);
    }
    return JSON.stringify(Object.fromEntries([...bindings].filter(([key,callback])=>declared.has(key) && !invalid.has(key) && !exposed.has(callback))));
}

// Direct objective results belong to a slot only when the handle never
// escapes. Recreating an aliased handle would leave another slot stale.
function umsOwnedObjectives(source) {
    const file=umsAnalysisFile("objectives.galaxy",source);
    if (file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return "[]";
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>source.slice(n.pos,n.end).trim();
    const local=new Set(), candidates=new Map(), unsafe=new Set(), created=new Set();
    for (const n of file.statements) {
        if (tag(n)==="FunctionDeclaration" && n.body) local.add(spell(n.name));
        if (tag(n)!=="VariableDeclaration" || n.initializer) continue;
        let t=n.type, dims=0;
        while (tag(t)==="ArrayType") {dims++; t=t.elementType;}
        if (spell(t)==="int") candidates.set(spell(n.name),dims);
    }
    function stableIndex(slot) {
        const work=[slot];
        while (work.length) {
            const n=work.pop();
            if (tag(n)==="ElementAccessExpression") work.push(n.expression,n.argumentExpression);
            else if (tag(n)==="BinaryExpression" && ["+","-","*"].includes(spell(n.operatorToken))) work.push(n.left,n.right);
            else if (!["NumericLiteral","Identifier"].includes(tag(n))) return false;
        }
        return true;
    }
    const arity=new Map([["ObjectiveCreate",4],["ObjectiveCreateForPlayers",5]]);
    const methods=new Set(["ObjectiveSetName","ObjectiveSetDescription","ObjectiveSetState",
        "ObjectiveSetPriority","ObjectiveSetPrimary","ObjectiveSetPlayerGroup","ObjectiveShow",
        "ObjectiveGetName","ObjectiveGetDescription","ObjectiveGetState","ObjectiveGetPriority",
        "ObjectiveGetPrimary","ObjectiveGetPlayerGroup","ObjectiveVisible"]);
    const stack=[file];
    while (stack.length) {
        const node=stack.pop();
        sdk_utils.forEachChild(node,c=>{stack.push(c);});
        if (tag(node)==="CallExpression" && ["ObjectiveLastCreated","ObjectiveDestroy","ObjectiveDestroyAll"]
                .includes(spell(node.expression))) return "[]";
        if (tag(node)!=="Identifier" || !candidates.has(spell(node))) continue;
        const key=spell(node);
        let cur=node, p=node.parent, depth=0;
        if (tag(p)==="VariableDeclaration" && p.name===node && p.parent===file) continue;
        while (tag(p)==="ElementAccessExpression" && p.expression===cur) {
            depth++; cur=p; p=p.parent;
        }
        if (depth!==candidates.get(key)) {unsafe.add(key);continue;}
        if (tag(p)==="CallExpression" && p.arguments[0]===cur && methods.has(spell(p.expression))
                && !local.has(spell(p.expression))) continue;
        if (tag(p)==="BinaryExpression") {
            if (["==","!="].includes(spell(p.operatorToken)) && spell(p.left===cur?p.right:p.left)==="0") continue;
            const rhs=p.right;
            if (p.left===cur && spell(p.operatorToken)==="=" && tag(p.parent)==="ExpressionStatement" &&
                tag(rhs)==="CallExpression" && arity.get(spell(rhs.expression))===rhs.arguments.length &&
                !local.has(spell(rhs.expression))) {
                const block=p.parent.parent, guard=block?.parent;
                if (tag(block)==="Block" && block.statements[0]===p.parent &&
                    tag(guard)==="IfStatement" && guard.thenStatement===block &&
                    tag(guard.expression)==="BinaryExpression" && spell(guard.expression.operatorToken)==="==" &&
                    spell(guard.expression.right)==="0" && spell(guard.expression.left)===spell(cur) &&
                    stableIndex(cur)) {
                    created.add(key);
                    continue;
                }
            }
        }
        unsafe.add(key);
    }
    return JSON.stringify([...created].filter(key=>!unsafe.has(key)).map(key=>key+"[]".repeat(candidates.get(key))));
}

// A privately owned timer and window can be recreated as a pair when both
// handles are guarded, global, and have no observers outside these operations.
function umsPrivateCountdown(source,retire) {
    const file=umsAnalysisFile("clock.galaxy",source);
    if (file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return "[]";
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>n?source.slice(n.pos,n.end).trim():"";
    const timers=new Set(), windows=new Set(), local=new Set(), unsafe=new Set();
    const pairs=new Map(), initialized=new Set(), links=new Map();
    for (const n of file.statements) {
        if (tag(n)==="FunctionDeclaration" && n.body) local.add(spell(n.name));
        if (tag(n)!=="VariableDeclaration" || n.initializer) continue;
        if (spell(n.type)==="timer") timers.add(spell(n.name));
        if (spell(n.type)==="int") windows.add(spell(n.name));
    }
    function guard(cond,key,empty) {
        if (tag(cond)==="ParenthesizedExpression") return guard(cond.expression,key,empty);
        if (tag(cond)!=="BinaryExpression") return false;
        if (spell(cond.operatorToken)==="&&") return guard(cond.right,key,empty);
        return spell(cond.operatorToken)==="==" && spell(cond.left)===key && spell(cond.right)===empty;
    }
    const safe=new Set(["TimerStart","TimerGetRemaining","TimerPause","TimerGetDuration","TimerIsPaused"]);
    const stack=[file];
    while (stack.length) {
        const node=stack.pop();
        sdk_utils.forEachChild(node,c=>{stack.push(c);});
        if (retire && tag(node)==="CallExpression") {
            if (spell(node.expression)==="TimerLastStarted") return "[]";
            if (spell(node.expression)==="TimerWindowCreate") {
                const name=spell(node.arguments[0]);
                links.set(name,(links.get(name)||0)+1);
            }
        }
        if (tag(node)==="CallExpression" && ["TimerWindowLastCreated","TimerWindowDestroyAll"]
                .includes(spell(node.expression))) return "[]";
        if (tag(node)!=="Identifier") continue;
        const key=spell(node), p=node.parent;
        if (!timers.has(key) && !windows.has(key)) continue;
        if (tag(p)==="VariableDeclaration" && p.name===node && p.parent===file) continue;
        const timer=timers.has(key), empty=timer?"null":"0";
        if (timer && tag(p)==="CallExpression" && p.arguments[0]===node &&
             !local.has(spell(p.expression)) && (safe.has(spell(p.expression)) ||
             spell(p.expression)==="TimerWindowCreate")) continue;
        if (tag(p)==="BinaryExpression" && p.left===node) {
            if (spell(p.operatorToken)==="==" && spell(p.right)===empty) continue;
            const rhs=p.right, stmt=p.parent, block=stmt.parent, parent=block?.parent;
            if (spell(p.operatorToken)==="=" && tag(rhs)==="CallExpression" && !local.has(spell(rhs.expression))
                    && tag(stmt)==="ExpressionStatement" && tag(block)==="Block" && block.statements[0]===stmt
                    && tag(parent)==="IfStatement" && parent.thenStatement===block && guard(parent.expression,key,empty)) {
                if (timer && spell(rhs.expression)==="TimerCreate" && !rhs.arguments.length) {
                    initialized.add(key);
                    continue;
                }
                const args=rhs.arguments.map(spell);
                if (!timer && !pairs.has(key) && spell(rhs.expression)==="TimerWindowCreate" &&
                    args.length===4 && timers.has(args[0]) && args[1]==="null" &&
                    args.slice(2).every(s=>["true","false"].includes(s))) {
                    pairs.set(key,args);
                    continue;
                }
            }
        }
        unsafe.add(key);
    }
    return JSON.stringify([...pairs].filter(([key,[t]])=>!unsafe.has(key) && initialized.has(t) && !unsafe.has(t)
        && (!retire || links.get(t)===1)));
}

// A library may own the allocation while only the instrumented map uses
// the clock. Never infer that raw elapsed reads in a dependency are routed.
function umsImportedClocks(library,map,requested) {
    const source=library+"\n"+map;
    const file=umsAnalysisFile("imported-clocks.galaxy",source);
    if (file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return "{}";
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>n ? source.slice(n.pos,n.end).trim() : "";
    const names=new Set(JSON.parse(requested)), created=new Map(), declared=new Set();
    const bodies=new Map(), callers=new Map(), reject=new Set();
    const operations=new Map([["TimerStart",4],["TimerPause",2],["TimerGetElapsed",1],
        ["TimerGetRemaining",1],["TimerGetDuration",1],["TimerIsPaused",1],["TimerRestart",1]]);
    for (const n of file.statements) {
        const name=spell(n.name);
        if (tag(n)==="FunctionDeclaration" && n.body) {
            if (operations.has(name) || name==="TimerCreate") return "{}";
            bodies.set(name,bodies.has(name) ? null : n);
        }
        if (tag(n)==="VariableDeclaration" && names.has(name)) {
            if (declared.has(name) || n.initializer || spell(n.type)!=="timer" || n.pos>=library.length) reject.add(name);
            declared.add(name);
        }
    }
    const external=new Map(), guardInitializers=new Map(), guardUses=new Map();
    const stack=[file];
    while (stack.length) {
        const n=stack.pop(), p=n.parent;
        sdk_utils.forEachChild(n,c=>{stack.push(c);});
        if (tag(n)==="CallExpression" && spell(n.expression)==="TimerLastStarted") return "{}";
        if (tag(n)==="StringLiteral") {
            const name=spell(n).slice(1,-1);
            if (bodies.has(name)) callers.set(name,null);
        }
        if (tag(n)!=="Identifier") continue;
        const key=spell(n);
        if (bodies.has(key) && !(tag(p)==="FunctionDeclaration" && p.name===n)) {
            const stmt=p.parent, fn=stmt?.parent?.parent;
            if (callers.has(key) || tag(p)!=="CallExpression" || p.expression!==n || p.arguments.length ||
                tag(stmt)!=="ExpressionStatement" || tag(fn)!=="FunctionDeclaration" || fn.body!==stmt.parent)
                callers.set(key,null);
            else callers.set(key,stmt);
        }
        if (key.endsWith("_completed")) {
            if (tag(p)==="VariableDeclaration" && p.name===n && p.parent===file &&
                spell(p.type)==="bool" && spell(p.initializer)==="false") guardInitializers.set(key,n);
            if (!guardUses.has(key)) guardUses.set(key,[]);
            guardUses.get(key).push(n);
        }
        if (!names.has(key)) continue;
        if (tag(p)==="VariableDeclaration" && p.name===n && p.parent===file) continue;
        if (tag(p)==="CallExpression" && p.arguments[0]===n &&
            operations.get(spell(p.expression))===p.arguments.length) {
            if (n.pos<library.length) {
                if (!external.has(key)) external.set(key,[]);
                external.get(key).push([spell(p.expression),p.line+1]);
            }
            continue;
        }
        if (n.pos<library.length && tag(p)==="BinaryExpression" && p.left===n &&
            spell(p.operatorToken)==="=" && tag(p.right)==="CallExpression" &&
            spell(p.right.expression)==="TimerCreate" && !p.right.arguments.length &&
            tag(p.parent)==="ExpressionStatement" && !created.has(key)) created.set(key,p.parent);
        else reject.add(key);
    }
    function startup(stmt) {
        const seen=new Set();
        while (stmt) {
            const fn=stmt.parent?.parent;
            if (tag(fn)!=="FunctionDeclaration" || fn.body!==stmt.parent || fn.parameters.length) return false;
            const key=spell(fn.name);
            if (seen.has(key) || bodies.get(key)!==fn) return false;
            seen.add(key);
            // Accept the editor's one-time initializer guard. Any other
            // early return or wait before the required statement is unsafe.
            const before=fn.body.statements.slice(0,fn.body.statements.indexOf(stmt));
            for (const prior of before) {

                if (tag(prior)==="IfStatement" && !prior.elseStatement &&
                    spell(prior.expression)===key+"_completed" &&
                    guardInitializers.has(key+"_completed") && guardUses.get(key+"_completed")?.length===3 &&
                    prior.thenStatement?.statements?.length===1 &&
                    tag(prior.thenStatement.statements[0])==="ReturnStatement" &&
                    before.some(s=>tag(s.expression)==="BinaryExpression" && s.pos>prior.pos &&
                        spell(s.expression.left)===key+"_completed" && spell(s.expression.operatorToken)==="=" &&
                        spell(s.expression.right)==="true")) continue;
                const todo=[prior];
                while (todo.length) {
                    const x=todo.pop();
                    if (tag(x)==="ReturnStatement" || (tag(x)==="CallExpression" && spell(x.expression)==="Wait")) return false;
                    sdk_utils.forEachChild(x,c=>{todo.push(c);});
                }
            }
            if (key==="InitMap") return !callers.has(key);
            stmt=callers.get(key);
        }
        return false;
    }
    return JSON.stringify(Object.fromEntries([...declared].filter(k=>!reject.has(k) && startup(created.get(k)))
        .map(k=>[k,(external.get(k)||[]).reverse()])));
}

// A single non-yielding builder can assign the new board to one of several
// private global slots. No other consumer may depend on the session ID.
function umsPrivateBoards(source) {
    const file=umsAnalysisFile("boards.galaxy",source);
    if (file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return "[]";
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>n?source.slice(n.pos,n.end).trim():"";
    const call=n=>tag(n)==="CallExpression"?spell(n.expression):"";
    const allowed=new Set(["BoardDestroy","BoardItemSetSortValue","BoardItemSetText",
        "BoardItemSetIcon","BoardItemSetFontSize","BoardItemSetTextColor","BoardSetState",
        "BoardMinimizeSetState","BoardSort","BoardSetAnchor"]);
    const slots=new Set(), rejected=new Set(), assigned=new Set(), calls=[], bindings=[];
    const pure=new Set(["Color","StringToText","StringExternal","IntToText","PlayerGroupSingle","PlayerGroupAll"]);
    let creator,fn;
    for(const n of file.statements) {
        const name=spell(n.name);
        if(tag(n)==="FunctionDeclaration" && n.body && (pure.has(name)||name.startsWith("Board"))) return "[]";
        if(tag(n)==="VariableDeclaration" && spell(n.type)==="int" &&
            ["","0","c_boardNone"].includes(spell(n.initializer))) slots.add(name);
    }
    const queue=[file];
    while(queue.length) {
        const n=queue.pop(),p=n.parent;
        sdk_utils.forEachChild(n,c=>{queue.push(c);});
        if(call(n)) {
            const name=call(n);
            if(name==="BoardCreate") {
                if(creator || tag(p)!=="ExpressionStatement" || tag(p.parent?.parent)!=="FunctionDeclaration") return "[]";
                // Birth numbers can coincide in a new game. Only a fixed title and
                // color are safe to reuse without reading write-only properties.
                const [cols,rows,title,tint]=n.arguments;
                if(n.arguments.length!==4 || tag(cols)!=="NumericLiteral" || tag(rows)!=="NumericLiteral" ||
                    !["StringToText","StringExternal"].includes(call(title)) || title.arguments.length!==1 ||
                    tag(title.arguments[0])!=="StringLiteral" || call(tint)!=="Color" ||
                    tint.arguments.length!==3 || tint.arguments.some(x=>tag(x)!=="NumericLiteral")) return "[]";
                creator=n; fn=p.parent.parent;
            }
            if(name.startsWith("Board") && name!=="BoardCreate" && name!=="BoardLastCreated" && !allowed.has(name)) return "[]";
            if(name==="BoardLastCreated" && !(allowed.has(call(p)) && p.arguments[0]===n) &&
                !(tag(p)==="BinaryExpression" && p.right===n && slots.has(spell(p.left)) && spell(p.operatorToken)==="=")) return "[]";
            calls.push(n);
        }
        if(tag(n)!=="Identifier" || !slots.has(spell(n))) continue;
        const key=spell(n);
        if(tag(p)==="VariableDeclaration" && p.name===n && p.parent===file) continue;
        if(allowed.has(call(p)) && p.arguments[0]===n) continue;
        if(tag(p)==="BinaryExpression" && p.left===n) {
            if(["==","!="].includes(spell(p.operatorToken)) && ["0","c_boardNone"].includes(spell(p.right))) continue;
            if(spell(p.operatorToken)==="=" && call(p.right)==="BoardLastCreated" &&
                tag(p.parent)==="ExpressionStatement") {assigned.add(key);bindings.push(p);continue;}
        }
        rejected.add(key);
    }
    if(!creator || bindings.some(n=>n.pos<creator.end || n.end>fn.end)) return "[]";
    const start=Math.min(creator.pos,...calls.filter(c=>call(c)==="BoardDestroy").map(c=>c.pos));
    if(start<fn.pos) return "[]";
    for(const c of calls) {
        const name=call(c);
        if(name==="BoardLastCreated" && (c.pos<creator.end || c.end>fn.end)) return "[]";
        if(name==="BoardDestroy" && (c.end>creator.pos || c.pos<fn.pos)) return "[]";
        if(name==="BoardSort" && (c.arguments.length!==4 || tag(c.arguments[3])!=="NumericLiteral")) return "[]";
        if(c.pos>=start && c.end<=fn.end && !pure.has(name) && !allowed.has(name) &&
            name!=="BoardCreate" && name!=="BoardLastCreated") return "[]";
    }
    return JSON.stringify([...assigned].filter(k=>!rejected.has(k)));
}
