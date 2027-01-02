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
function umsRewindFacts(text, catalogJSON, existing, qualified, pointJSON="[]", regionJSON="[]", unitJSON="[]") {
    const pointIds=new Set(JSON.parse(pointJSON));
    const regionIds=new Set(JSON.parse(regionJSON));
    const unitIds=new Set(JSON.parse(unitJSON));
    const file=existing || umsAnalysisFile("rewind.galaxy",text);
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>text.slice(n.pos,n.end).trim();
    const local=new Set(file.statements.filter(n=>tag(n)==="FunctionDeclaration" && n.body && n.name)
        .map(n=>spell(n.name)));
    const ids=new Set(), destroyed=new Set(), registered=new Set(), events=[];
    const catalog=JSON.parse(catalogJSON || "{}");
    const startup=catalog.events ? new Set(JSON.parse(umsStartupChain(text,"InitMap",file))) : new Set();
    const constants=new Map(Object.entries(catalog.constants||{}));
    const selectors=new Set(["TriggerAddEventUnitRegion","TriggerAddEventUnitRange","TriggerAddEventUnitRangePoint",
        "UnitRefFromUnit","UnitRefFromVariable","UnitFromId","RegionFromId","UnitGetPosition"]);
    let selectorsSafe=!file.parseDiagnostics.length && !file.additionalSyntacticDiagnostics.length &&
        ![...selectors].some(s=>local.has(s));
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
            if (n.name && ["VariableDeclaration","Parameter","ParameterDeclaration"].includes(tag(n))) {
                constants.delete(spell(n.name));
                if (selectors.has(spell(n.name))) selectorsSafe=false;
            }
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
        // A wildcard entering unit and a placed center use one handle.
        // For two placements the replay must track both replacements.
        const variable=selectorsSafe && call(ref)==="UnitRefFromVariable" && ref.arguments.length===1 &&
            tag(ref.arguments[0])==="StringLiteral" && /^"[A-Za-z_]\w*(?:\.[A-Za-z_]\w*|\[(?:0|[1-9][0-9]*)\])*"$/.test(spell(ref.arguments[0])) &&
            catalog.constructors?.UnitRefFromVariable?.join()==="unitref,string";
        const center=name==="TriggerAddEventUnitRange" && (tag(ref)==="NullKeyword" || variable) && types[1]==="unit";
        let uid=null;
        if (center) uid=placed(args[2]);
        else if (call(ref)==="UnitRefFromUnit" && !local.has("UnitRefFromUnit") && ref.arguments.length===1)
            uid=placed(ref.arguments[0]);
        if (uid===null) continue;
        const offset=center?3:2;
        let tail;
        if (name==="TriggerAddEventUnitRegion") {
            // Replay only a placement from the map's region table. Never
            // re-evaluate a variable region, a region builder or an expression.
            const region=unwrap(args[2]), direction=unwrap(args[3]);
            if (!selectorsSafe || types.join()!=="unitref,region,bool" ||
                catalog.constructors?.RegionFromId?.join()!=="region,int" ||
                catalog.constructors?.UnitRefFromUnit?.join()!=="unitref,unit" ||
                call(region)!=="RegionFromId" || region.arguments.length!==1 ||
                !["TrueKeyword","FalseKeyword"].includes(tag(direction))) continue;
            const key=unwrap(region.arguments[0]);
            if (tag(key)!=="NumericLiteral" || !/^[1-9][0-9]*$/.test(spell(key)) ||
                !regionIds.has(Number(spell(key)))) continue;
            tail=", RegionFromId("+spell(key)+"), "+spell(direction);
        } else if (name==="TriggerAddEventUnitRangePoint" && call(args[2])==="UnitGetPosition") {
            const pos=unwrap(args[2]);
            if (!selectorsSafe || types.join()!=="unitref,point,fixed,bool" || pos.arguments.length!==1 ||
                catalog.constructors?.UnitGetPosition?.join()!=="point,unit" ||
                !unitIds.has(Number(placed(pos.arguments[0]))) || !unitIds.has(Number(uid)) ||
                !literal(args[3],"fixed") || !literal(args[4],"bool")) continue;
            tail=", UMSX_RangeOrigin("+handle+"), "+spell(unwrap(args[3]))+", "+spell(unwrap(args[4]));
        } else if (name==="TriggerAddEventUnitRange" && !center && call(args[2])==="UnitFromId") {
            const other=placed(args[2]), radius=unwrap(args[3]), direction=unwrap(args[4]);
            if (!selectorsSafe || !unitIds.has(Number(uid)) || !unitIds.has(Number(other)) ||
                types.join()!=="unitref,unit,fixed,bool" ||
                catalog.constructors?.UnitFromId?.join()!=="unit,int" ||
                catalog.constructors?.UnitRefFromUnit?.join()!=="unitref,unit" ||
                !/^[1-9][0-9]*$/.test(other || "") || other===uid ||
                tag(radius)!=="NumericLiteral" || !/^[0-9]+(?:\.[0-9]+)?$/.test(spell(radius)) ||
                !["TrueKeyword","FalseKeyword"].includes(tag(direction))) continue;
            tail=", UnitFromId("+other+"), "+spell(radius)+", "+spell(direction);
        } else {
            if (!args.slice(offset).every((arg,i)=>literal(arg,types[offset+i-1]))) continue;
            tail=args.slice(offset).map(arg=>", "+spell(unwrap(arg))).join("");
            if (center && variable) tail="UnitRefFromVariable("+spell(ref.arguments[0])+")"+tail;
        }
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
                (["TriggerAddEventTimer","TimerWindowSetTimer"].includes(name) && p.arguments[1]===slot && p.arguments.length===2)) continue;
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
