
// Collect the complete set of simple scalar reference assignments, including
// assignments in library initialization. An opaque expression voids the proof.
function umsReadOnlyAreas(text, names) {
    return umsStaticReferences(text, names, true);
}

function umsStaticReferences(text, names, areasOnly=false) {
    const file = umsAnalysisFile("refs.galaxy",text);
    if (file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return null;
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>text.slice(n.pos,n.end).trim();
    const out=Object.create(null),stack=[file];
    const declarations=new Set();
    // A reference is replayable only in the scope where its RHS was read.
    // Other functions may use the same local name without changing this site.
    const scopes=new Map();
    const customRegion=file.statements.some(n=>tag(n)==="FunctionDeclaration" && n.body &&
        spell(n.name)==="RegionFromId");
    function shadowed(node) {
        let owner=node.parent;
        while(owner && owner!==file && tag(owner)!=="FunctionDeclaration") owner=owner.parent;
        if(!owner || owner===file) return false;
        if(!scopes.has(owner)) {
            const locals=new Set((owner.parameters || []).map(p=>spell(p.name)));
            for(const stmt of owner.body?.statements || [])
                if(tag(stmt)==="VariableDeclaration") locals.add(spell(stmt.name));
            scopes.set(owner,locals);
        }
        return scopes.get(owner).has(spell(node));
    }
    const readers=new Set(["RegionRandomPoint","RegionGetCenter","RegionContainsPoint",
        "RegionGetBoundsMin","RegionGetBoundsMax","RegionGetOffset","RegionGetAttachUnit"]);
    for (const name of JSON.parse(names)) out[name]=[];
    while(stack.length) {
        const node=stack.pop();
        sdk_utils.forEachChild(node,c=>{stack.push(c);});
        if(tag(node)!=="Identifier") continue;
        const id=spell(node), p=node.parent;
        if(areasOnly) {
            // Changing the geometry through another alias also breaks identity-only replay.
            if(["RegionAddRegion","RegionAddRect","RegionAddCircle"].includes(id)) return null;
            if((id==="RegionFromId" || readers.has(id)) && p.name===node) return null;
        }
        if(!out[id]) continue;
        let rhs;
        if (tag(p)==="VariableDeclaration" && p.name===node && p.parent===file) {
            if(declarations.has(id)) {out[id]=null;continue;}
            declarations.add(id);
            rhs=p.initializer;
            if (!rhs) continue;
        } else if (tag(p)==="BinaryExpression" && p.left===node) {
            if (tag(p.operatorToken)==="EqualsToken") rhs=p.right;
            else if (!["EqualsEqualsToken","ExclamationEqualsToken"].includes(tag(p.operatorToken)))
                out[id]=null;
        } else if (areasOnly) {
            if(tag(p)!=="CallExpression" || p.arguments[0]!==node || !readers.has(spell(p.expression)))
                out[id]=null;
        } else if (p.name===node) out[id]=null;
        if(!rhs || tag(rhs)==="NullKeyword") continue;
        if(tag(rhs)==="Identifier" && /^gt_\w+$/.test(spell(rhs)) && !shadowed(rhs)) out[id].push(spell(rhs));
        else if(!customRegion && tag(rhs)==="CallExpression" && spell(rhs.expression)==="RegionFromId" &&
                !shadowed(rhs.expression) &&
                rhs.arguments.length===1 && tag(rhs.arguments[0])==="NumericLiteral" &&
                /^\d+$/.test(spell(rhs.arguments[0]))) out[id].push(Number(spell(rhs.arguments[0])));
        else out[id]=null;
    }
    if(areasOnly) for(const id of Object.keys(out)) if(!declarations.has(id)) delete out[id];
    return JSON.stringify(out);
}

// A library-owned revealer can join the map registry when its array index
// is the player and its only writer takes the immediately preceding creation.
function umsPlayerVision(text, candidate, providerOnly=false) {
    const file=umsAnalysisFile("vision.galaxy",text);
    if(file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return 0;
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>text.slice(n.pos,n.end).trim();
    const call=(n,name,count)=>tag(n)==="CallExpression" && spell(n.expression)===name && n.arguments.length===count;
    let region=0;
    const visit=[file];
    while(visit.length) {
        const node=visit.pop();
        sdk_utils.forEachChild(node,c=>{visit.push(c);});
        if(tag(node)!=="Identifier") continue;
        if(providerOnly && ["VisRevealerLastCreated","VisRevealerCreate","RegionFromId","VisRevealerEnable"].includes(spell(node)) &&
           tag(node.parent)==="FunctionDeclaration" && node.parent.body) return 0;
        if(spell(node)!==candidate) continue;
        const ref=node.parent;
        if(tag(ref)==="VariableDeclaration" && ref.name===node && !ref.initializer && ref.parent===file) continue;
        if(tag(ref)!=="ElementAccessExpression" || ref.expression!==node) return 0;
        const use=ref.parent;
        if(call(use,"VisRevealerEnable",2) && use.arguments[0]===ref) {
            // A provider-local toggle bypasses the observing map wrapper.
            if(providerOnly) return 0;
            continue;
        }
        if(providerOnly && (tag(use.parent)!=="ExpressionStatement" || use.parent.expression!==use)) return 0;
        if(region || tag(use)!=="BinaryExpression" || use.left!==ref || spell(use.operatorToken)!=="=" ||
           !call(use.right,"VisRevealerLastCreated",0) || tag(ref.argumentExpression)!=="Identifier") return 0;
        const list=use.parent?.parent?.statements;
        if(!list) return 0;
        const create=list[list.indexOf(use.parent)-1]?.expression;
        if(!call(create,"VisRevealerCreate",2) || spell(create.arguments[0])!==spell(ref.argumentExpression) ||
           !call(create.arguments[1],"RegionFromId",1)) return 0;
        const id=create.arguments[1].arguments[0];
        if(tag(id)!=="NumericLiteral" || !/^[1-9][0-9]*$/.test(spell(id))) return 0;
        region=Number(spell(id));
    }
    return region;
}

// A region parameter can flow only into a known geometry query, another
// proved reader argument, or a comparison against null. Return the required
// callees for a conservative fixed point over all supplied definitions.
function umsShapeRead(node,spell,tag,resolve=false) {
    const p=node.parent;
    if (tag(p)==="BinaryExpression" && ["==","!="].includes(spell(p.operatorToken)) &&
        spell(p.left===node?p.right:p.left)==="null") return "";
    if (tag(p)!=="CallExpression" || tag(p.expression)!=="Identifier") return null;
    const position=p.arguments.indexOf(node);
    if (position<0) return null;
    const name=spell(p.expression);
    if (!resolve && position===0 && ["RegionRandomPoint","RegionGetCenter","RegionContainsPoint",
        "RegionGetBoundsMin","RegionGetBoundsMax"].includes(name)) return "";
    return name+"/"+p.arguments.length+"/"+position;
}

function umsRegionReaders(source) {
    const file=umsAnalysisFile("reader.galaxy",source);
    if (file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return "{}";
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>source.slice(n.pos,n.end).trim();
    const fn=file.statements[0], out=Object.create(null);
    if (file.statements.length!==1 || !fn?.body || !fn.parameters) return "{}";
    fn.parameters.forEach((arg,i)=>{
        if (spell(arg.type)!=="region") return;
        const id=spell(arg.name), needs=new Set();
        let valid=true;
        function visit(node) {
            if (tag(node)==="Identifier" && spell(node)===id) {
                const reader=umsShapeRead(node,spell,tag,true);
                if (reader===null) valid=false;
                else if (reader) needs.add(reader);
            }
            sdk_utils.forEachChild(node,c=>{ visit(c); });
        }
        visit(fn.body);
        if (valid) out[spell(fn.name)+"/"+fn.parameters.length+"/"+i]=[...needs];
    });
    return JSON.stringify(out);
}

// Portable only if a local has no observable identity or external mutations.
// Distinguish assignments from reads even in nested calls and short circuits.
function umsLocalShapes(source, names, readers, forwarded="{}") {
    const file=umsAnalysisFile("shapes.galaxy",source);
    if (file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return "{}";
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>source.slice(n.pos,n.end).trim();
    const allowed=new Set(JSON.parse(names));
    const made=new Map(), unsafe=new Set(), declared=new Set();
    const proven=new Set(JSON.parse(readers));
    const slots=new Map(Object.entries(JSON.parse(forwarded)));
    function assign(id,expr) {
        let kind=null;
        if(tag(expr)==="CallExpression") {
            const f=spell(expr.expression);
            kind=f==="RegionCircle" && expr.arguments.length===2 ? "localcircle" :
                 f==="RegionRect" && expr.arguments.length===4 ? "localrect" : null;
        } else if(tag(expr)==="Identifier") {
            kind=slots.get(spell(expr));
        }
        if(!kind || (made.has(id) && made.get(id)!==kind)) unsafe.add(id);
        else made.set(id,kind);
    }
    function visit(node) {
        if (tag(node)==="Identifier" && allowed.has(spell(node))) {
            const id=spell(node), p=node.parent;
            if (tag(p)==="VariableDeclaration" && p.name===node && !declared.has(id)) {
                declared.add(id);
                if (p.initializer) {
                    if (tag(p.initializer)==="Identifier") assign(id,p.initializer);
                    else unsafe.add(id);
                }
            } else if (tag(p)==="BinaryExpression" && p.left===node && spell(p.operatorToken)==="="
                     && tag(p.parent)==="ExpressionStatement") {
                assign(id,p.right);
            } else {
                const reader=umsShapeRead(node,spell,tag,true);
                if (reader===null || (reader && !proven.has(reader))) unsafe.add(id);
            }
        }
        sdk_utils.forEachChild(node,c=>{ visit(c); });
    }
    visit(file);
    const result=Object.create(null);
    for (const [id,kind] of made) if (declared.has(id) && !unsafe.has(id)) result[id]=kind;
    return JSON.stringify(result);
}

// A conditional or duplicate registration cannot be moved to one-time install.
function umsPeriodicSite(source,owner,eventName="TriggerAddEventTimePeriodic") {
    const file=umsAnalysisFile("clock.galaxy",source);
    if (file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return null;
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>source.slice(n.pos,n.end).trim();
    const block=file.statements[0]?.body;
    if (!block || file.statements.length!==1) return null;
    let call=null, valid=true;
    function visit(n) {
        if (tag(n)==="ReturnStatement") valid=false;
        if (tag(n)==="CallExpression" && spell(n.expression)===eventName) {
            if (call || n.parent?.parent!==block || tag(n.parent)!=="ExpressionStatement") valid=false;
            call=n;
        }
        sdk_utils.forEachChild(n,c=>{ visit(c); });
    }
    visit(block);
    if (!valid || !call || call.arguments.length!==3) return null;
    const [target,interval,clock]=call.arguments;
    if (spell(target)!==owner || tag(clock)!=="Identifier" || !["c_timeGame","c_timeReal","c_timeAI"].includes(spell(clock))) return null;
    const computed=tag(interval)==="CallExpression" && tag(interval.expression)==="Identifier";
    if (computed && spell(clock)==="c_timeAI") return null;
    if (!computed && tag(interval)!=="NumericLiteral") return null;
    return JSON.stringify([call.parent.pos,call.parent.end,spell(interval),computed,spell(clock)]);
}

// Region ownership depends on visiting a call before its destination.
// Keep the original reverse sibling order and node identity in all views.
// Retain references only for this file, never across worker invocations.
function umsWorldNodes(file,shapes=false) {
    const symbols=[], allocations=[], declarations=[], pending=[file];
    while(pending.length) {
        const node=pending.pop(), kind=sdk_utils.getKindName(node.kind);
        if(kind==="Identifier" || kind==="StringLiteral") symbols.push(node);
        if(shapes) {
            if(kind==="Identifier" || kind==="CallExpression") allocations.push(node);
            if(kind==="Identifier" || kind==="VariableDeclaration" ||
               kind==="ParameterDeclaration") declarations.push(node);
        }
        sdk_utils.forEachChild(node,child=>{pending.push(child);});
    }
    return {symbols,allocations,declarations};
}

// Direct, one-time startup calls in the editor wrapper for a source-only map.
// Any indirect reference, second call, or branch on the path is ambiguous.
function umsStartupChain(source,entry,parsed,order,guarded=false,views=null) {
    const file=parsed || umsAnalysisFile("source.galaxy",source);
    if (file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return "[]";
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>source.slice(n.pos,n.end).trim();
    const bodies=new Map(), unsafe=new Set(), calls=new Map();
    for (const fn of file.statements) {
        if (tag(fn)!=="FunctionDeclaration" || !fn.body || !fn.name) continue;
        const name=spell(fn.name);
        if (bodies.has(name) || fn.parameters.length) unsafe.add(name);
        bodies.set(name,fn);
    }
    // A one-shot library guard must be private. Count every use, including
    // shadowed parameters, before trusting the early return in an initializer.
    const flags=new Map(), reads=new Map();
    if (guarded) for (const n of file.statements) {
        if (tag(n)==="VariableDeclaration" && tag(n.initializer)==="FalseKeyword" &&
            spell(n.type)==="bool") flags.set(spell(n.name),n);
    }
    // Parser trees can be thousands of nodes deep for generated expressions.
    // Avoid recursive descent through the host VM for startup ownership.
    for(const n of (views || umsWorldNodes(file)).symbols) {
        if (tag(n)==="Identifier") {
            const name=spell(n), p=n.parent;
            if (flags.has(name)) reads.set(name,(reads.get(name)||0)+1);
            if (bodies.has(name) && !(tag(p)==="FunctionDeclaration" && p.name===n)) {
                const stmt=p?.parent, block=stmt?.parent, fn=block?.parent;
                if (tag(p)!=="CallExpression" || p.expression!==n || p.arguments.length ||
                    tag(stmt)!=="ExpressionStatement" || fn?.body!==block ||
                    tag(fn)!=="FunctionDeclaration" || calls.has(name)) unsafe.add(name);
                else calls.set(name,spell(fn.name));
            }
        }
        if (tag(n)==="StringLiteral") {
            const name=spell(n).slice(1,-1);
            if (bodies.has(name)) unsafe.add(name);
        }
    }

    const visited=new Set(), pending=[entry];
    if (calls.has(entry)) return "[]";
    while (pending.length) {
        const name=pending.pop(), fn=bodies.get(name);
        if (!fn || unsafe.has(name) || visited.has(name)) continue;
        const rows=fn.body.statements;
        if (!rows.every(stmt=>tag(stmt)==="ExpressionStatement")) {
            const guard=rows[0], set=rows[1]?.expression;
            if (!guarded || tag(guard)!=="IfStatement" || guard.elseStatement ||
                tag(guard.expression)!=="Identifier" || tag(guard.thenStatement)!=="Block" ||
                guard.thenStatement.statements.length!==1 ||
                tag(guard.thenStatement.statements[0])!=="ReturnStatement" ||
                guard.thenStatement.statements[0].expression ||
                tag(set)!=="BinaryExpression" || spell(set.operatorToken)!=="=" ||
                tag(set.left)!=="Identifier" || tag(set.right)!=="TrueKeyword" ||
                !rows.slice(1).every(stmt=>tag(stmt)==="ExpressionStatement")) continue;
            const key=spell(guard.expression);
            if (reads.get(key)!==3 || key!==spell(set.left)) continue;
        }
        visited.add(name);
        for (const [callee,owner] of calls) if (owner===name) pending.push(callee);
    }
    if (order && visited.has(entry)) {
        // Number direct statements by execution order, independent of definition
        // order. A leaf initializer can have array loops before a scalar write.
        // Never step into a branch, a repeated call or a possible early return.
        const queue=[...bodies.get(entry).body.statements].reverse();
        const entered=new Set([entry]);
        while (queue.length) {
            const stmt=queue.pop();
            order.set(stmt,order.size);
            if (tag(stmt)!=="ExpressionStatement" || tag(stmt.expression)!=="CallExpression") continue;
            const name=spell(stmt.expression.expression);
            if (!calls.has(name) || unsafe.has(name) || entered.has(name)) continue;
            const body=bodies.get(name)?.body;
            if (!body) continue;
            entered.add(name);
            if (!visited.has(name)) {
                let early=false;
                const scan=[body];
                while (scan.length && !early) {
                    const node=scan.pop();
                    if (tag(node)==="ReturnStatement") early=true;
                    else sdk_utils.forEachChild(node,c=>{scan.push(c);});
                }
                if (early) continue;
            }
            for (let i=body.statements.length-1;i>=0;i--) queue.push(body.statements[i]);
        }
    }
    return JSON.stringify([...visited]);
}


// Geometry-only global slots can be reconstructed across matches. Reject
// whole-record copies, escaping handles, event registrations, mixed shapes,
// shadowed declarations and any mutation, including writes through aliases.
// A startup handle can escape into a waiting callback. Rebind it to the
// existing object in the new match, preserving identity across all aliases.
function umsStartupRegions(file,source,views) {
    const order=new Map();
    umsStartupChain(source,"InitMap",file,order,false,views);
    if (!order.size) return [];
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>source.slice(n.pos,n.end).trim();
    const records=new Map(), roots=new Map(), invalid=new Set(), made=new Map();
    for (const n of file.statements) {
        if (tag(n)==="FunctionDeclaration" && ["RegionRect","RegionCircle","Point"].includes(spell(n.name))) return [];
        if (tag(n)==="StructDeclaration")
            records.set(spell(n.name),new Map(n.members.map(m=>[spell(m.name),spell(m.type)])));
        if (tag(n)==="VariableDeclaration") {
            if (n.initializer || roots.has(spell(n.name))) invalid.add(spell(n.name));
            else roots.set(spell(n.name),spell(n.type));
        }
    }
    const num=a=>tag(a)==="NumericLiteral" ||
        (tag(a)==="PrefixUnaryExpression" && spell(a).startsWith("-") && tag(a.operand)==="NumericLiteral");
    function literal(a) {
        if (tag(a)!=="CallExpression") return false;
        const args=a.arguments, name=spell(a.expression);
        if (name==="RegionRect") return args.length===4 && args.every(num);
        const point=args[0];
        return name==="RegionCircle" && args.length===2 && num(args[1]) &&
            tag(point)==="CallExpression" && spell(point.expression)==="Point" &&
            point.arguments.length===2 && point.arguments.every(num);
    }
    const owned=new Set(), targets=new Set(), calls=new Set();
    const writers=new Set(["RegionAddRect","RegionAddCircle","RegionAddRegion"]);
    for(let n of views.allocations) {
        if (tag(n)==="CallExpression" && writers.has(spell(n.expression))) calls.add(n);
        if (tag(n)==="Identifier" && writers.has(spell(n)) &&
            !(tag(n.parent)==="CallExpression" && n.parent.expression===n)) calls.add(n);
        if (tag(n)!=="Identifier" || !roots.has(spell(n))) continue;
        let key=spell(n), type=roots.get(key), p=n.parent;
        if (tag(p)==="VariableDeclaration" && p.name===n && p.parent===file) continue;
        if (tag(p)==="PropertyAccessExpression" && p.name===n) continue;
        while (tag(p)==="PropertyAccessExpression" && p.expression===n) {
            type=records.get(type)?.get(spell(p.name));
            key+="."+spell(p.name);
            n=p; p=p.parent;
        }
        // Collapse every index of an array into a single may-alias set.
        // Every assignment to that set must construct a fresh shape.
        while (tag(p)==="ElementAccessExpression" && p.expression===n && type?.endsWith("]")) {
            type=type.slice(0,type.indexOf("["));
            key+="[]"; n=p; p=p.parent;
        }
        // Whole-record copies and structref escapes invalidate every child.
        if (type!=="region") { invalid.add(key); continue; }
        if (tag(p)==="BinaryExpression" && p.left===n && spell(p.operatorToken)==="=") {
            if (literal(p.right)) owned.add(key);
            else invalid.add(key);
            if (key.includes("[]")) continue;
            if (made.has(key) || !order.has(p.parent) || p.parent.expression!==p || !literal(p.right))
                made.set(key,null);
            else made.set(key,spell(p.right));
        } else if (tag(p)==="CallExpression" && writers.has(spell(p.expression)) && p.arguments[0]===n) {
            targets.add(key);
            calls.delete(p);
        } else if (p.name===n || tag(p)==="ParenthesizedExpression") invalid.add(key);
    }
    const safe=key=>!key.split(".").some((_,i,arr)=>{
        const prefix=arr.slice(0,i+1).join(".");
        return invalid.has(prefix) || invalid.has(prefix.split("[")[0]);
    });
    const isolated=!calls.size && [...targets].every(key=>owned.has(key) && safe(key));
    return [...made].filter(([key,recipe])=>recipe && safe(key)).map(([key,recipe])=>
        [key,recipe,isolated && !targets.has(key)]);
}

// Rebuild unions only when a literal extension changes the measured bounds.
// Never emit original source snippets or re-evaluate map expressions.
function umsUnionOperand(node,tag,spell) {
    if(tag(node)!=="CallExpression" || tag(node.expression)!=="Identifier") return null;
    const name=spell(node.expression), args=node.arguments;
    const number=n=>{
        if(tag(n)==="NumericLiteral" || (tag(n)==="PrefixUnaryExpression" && tag(n.operand)==="NumericLiteral")) {
            const s=spell(n);
            if(/^-?\d+(?:\.\d+)?$/.test(s) && Math.abs(Number(s))<8192) return s;
        }
        return null;
    };
    if(name==="RegionRect" && args.length===4) {
        const a=args.map(number);
        if(!a.includes(null) && +a[0]<+a[2] && +a[1]<+a[3])
            return ["RegionRect("+a.join(",")+")",a.map(Number)];
    }
    if(name==="RegionCircle" && args.length===2 && tag(args[0])==="CallExpression" &&
       spell(args[0].expression)==="Point" && args[0].arguments.length===2) {
        const [x,y]=args[0].arguments.map(number), r=number(args[1]);
        if(x!==null && y!==null && +r>0)
            return ["RegionCircle(Point("+x+","+y+"),"+r+")",[x-r,y-r,Number(x)+Number(r),Number(y)+Number(r)]];
    }
    return null;
}

function umsGlobalShapes(file,source,views) {
    const bases=new Map(), extras=new Map(), opaque=new Set(), shadows=new Set();
    function unique(records,key,value) {
        if(!value || records.has(key)) opaque.add(key);
        else records.set(key,value);
    }
    const follows=new Set(), placed=new Map();
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>source.slice(n.pos,n.end).trim();
    const roots=new Set(), unsafe=new Set(), made=new Map(), overrides=new Set(), needs=new Map();
    for (const n of file.statements) {
        if (tag(n)==="FunctionDeclaration") overrides.add(spell(n.name));
        if (tag(n)==="VariableDeclaration" && !n.initializer) roots.add(spell(n.name));
    }
    for(let n of views.declarations) {
        if (["VariableDeclaration","ParameterDeclaration"].includes(tag(n)) && n.parent!==file)
            shadows.add(spell(n.name));
        if (tag(n)!=="Identifier" || !roots.has(spell(n))) continue;
        let key=spell(n),p=n.parent;
        if (tag(p)==="VariableDeclaration" && p.name===n && p.parent===file) continue;
        if (tag(p)==="PropertyAccessExpression" && p.name===n) continue;
        while (p.expression===n && ["PropertyAccessExpression","ElementAccessExpression"].includes(tag(p))) {
            key+=tag(p)==="ElementAccessExpression"?"[]":"."+spell(p.name);
            n=p;
            p=p.parent;
        }
        if (tag(p)==="BinaryExpression" && p.left===n && spell(p.operatorToken)==="="
                && tag(p.parent)==="ExpressionStatement") {
            if (spell(p.right)==="null") continue;
            if (tag(p.right)==="CallExpression") {
                const f=spell(p.right.expression);
                if (f==="RegionFromId" && !overrides.has(f) && p.right.arguments.length===1 &&
                    tag(p.right.arguments[0])==="NumericLiteral" && /^[1-9][0-9]*$/.test(spell(p.right.arguments[0]))) {
                    if (!placed.has(key)) placed.set(key,new Set());
                    placed.get(key).add(Number(spell(p.right.arguments[0])));
                    continue;
                }
                if (!overrides.has(f) && ((f==="RegionRect" && p.right.arguments.length===4) ||
                    (f==="RegionCircle" && p.right.arguments.length===2))) {
                    if (made.has(key) && made.get(key)!==f) unsafe.add(key);
                    unique(bases,key,umsUnionOperand(p.right,tag,spell));
                    made.set(key,f);
                    continue;
                }
            }
        }
        if (tag(p)==="CallExpression" && spell(p.expression)==="RegionAttachToUnit" &&
            p.arguments[0]===n) {
            if (p.arguments.length===3 && !overrides.has("RegionAttachToUnit")) follows.add(key);
            else unsafe.add(key);
            continue;
        }
        if(tag(p)==="CallExpression" && spell(p.expression)==="RegionAddRegion") {
            if(p.arguments[0]===n && p.arguments.length===2 && tag(p.parent)==="ExpressionStatement")
                unique(extras,key,umsUnionOperand(p.arguments[1],tag,spell));
            else opaque.add(key);
        }
        if(tag(p)==="CallExpression" && spell(p.expression)==="RegionRandomPoint") opaque.add(key);
        const reader=umsShapeRead(n,spell,tag);
        if (reader==="" && !(tag(p)==="CallExpression" && overrides.has(spell(p.expression)))) continue;
        if (reader && tag(p)==="CallExpression") {
            if (!needs.has(key)) needs.set(key,new Set());
            needs.get(key).add(reader);
            continue;
        }
        unsafe.add(key);
    }
    return [...made].filter(([key])=>{
        for (let i=0;i<key.length;i++) if ((key[i]==="." || key[i]==="[") &&
            (unsafe.has(key.slice(0,i)) || needs.has(key.slice(0,i)))) return false;
        if (placed.has(key) && (key.includes("[") || follows.has(key) || extras.has(key) ||
            shadows.has(key.split(".")[0]) || made.get(key)!=="RegionRect")) return false;
        return !unsafe.has(key);
    }).map(([key,form])=>{
        const deps=[...(needs.get(key)||[])], base=bases.get(key), extra=extras.get(key);
        if (placed.has(key)) return [key,"MixedRect49:"+[...placed.get(key)].sort((a,b)=>a-b).join(","),deps];
        if(base && extra && deps.length===1 && deps[0]==="RegionAddRegion/2/0" &&
           !key.includes("[") && !follows.has(key) && !opaque.has(key) &&
           !shadows.has(key.split(".")[0]) &&
           !["Point","RegionCircle","RegionRect","RegionAddRegion"].some(name=>overrides.has(name))) {
            // Require separation well above fixed-point rounding error.
            if(extra[1].some((v,i)=>(v-base[1][i])*(i<2?-1:1)>0.01))
                return [key,"Union49:"+base[0]+"|"+extra[0],[]];
        }
        return [key,form+(follows.has(key)?"Attached":""),deps];
    });
}

// Identify generation stamps by their executable AST, independent of comments.
function umsPanelStamps(text) {
    const file = umsAnalysisFile("panel.galaxy", text);
    if (file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return "null";
    const tag = n => n && sdk_utils.getKindName(n.kind);
    const spell = n => n && text.slice(n.pos,n.end).trim();
    const owns = new Set(), needs = new Set(), stack = [file];
    while (stack.length) {
        const node = stack.pop();
        sdk_utils.forEachChild(node, child => {stack.push(child);});
        if (tag(node)!=="CallExpression" || tag(node.expression)!=="Identifier") continue;
        const name = spell(node.expression), args = node.arguments;
        if (!["DataTableSetInt","DataTableGetInt"].includes(name) || spell(args[0])!=="true") continue;
        const key = args[1];
        if (tag(key)!=="BinaryExpression" || spell(key.left)!=='"UMS47.Sequence."' ||
            text.slice(key.left.end,key.right.pos).trim()!=="+" ||
            tag(key.right)!=="CallExpression" || spell(key.right.expression)!=="IntToString" ||
            key.right.arguments.length!==1) continue;
        const id = spell(key.right.arguments[0]);
        if (name==="DataTableSetInt" && args.length===3 && spell(args[2])==="uwEpoch") owns.add(id);
        if (name==="DataTableGetInt" && args.length===2) needs.add(id);
    }
    return JSON.stringify([Array.from(owns), Array.from(needs)]);
}


// Observe only complete actions on a record's placed doodad. Expressions
// in the subscript or formatting operand must never be executed twice.
function umsDoodadActions(source) {
    const file=umsAnalysisFile("doodads.galaxy",source);
    if (file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return "[]";
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const text=n=>source.slice(n.pos,n.end).trim();
    const is=(n,name,k)=>tag(n)==="CallExpression" && tag(n.expression)==="Identifier" &&
        text(n.expression)===name && n.arguments.length===k;
    const atom=n=>["Identifier","NumericLiteral"].includes(tag(n));
    const unwrap=n=>tag(n)==="ParenthesizedExpression" ? n.expression : n;
    const simple=n=>tag(n)==="Identifier" ||
        (tag(n)==="PropertyAccessExpression" && simple(n.expression)) ||
        (tag(n)==="ElementAccessExpression" && atom(n.argumentExpression) && simple(n.expression));
    const sites=[], stack=[file], declared=new Set();
    while (stack.length) {
        const node=stack.pop();
        sdk_utils.forEachChild(node,c=>{stack.push(c);});
        if (node.name && ["VariableDeclaration","Parameter","ParameterDeclaration","FunctionDeclaration"].includes(tag(node)))
            declared.add(text(node.name));
        if (tag(node)!=="ExpressionStatement") continue;
        const e=node.expression;
        if (!is(e,"ActorSend",2) && !is(e,"libNtve_gf_PlayAnimation",5)) continue;
        const host=e.arguments[0];
        if (!is(host,"ActorFromDoodad",1)) continue;
        const site=host.arguments[0];
        // Resolve literal placements only against the archive manifest.
        // Never duplicate arbitrary calls or turn a dynamic ID into a constant.
        if (is(site,"DoodadFromId",1) && tag(site.arguments[0])==="NumericLiteral" &&
            /^[1-9][0-9]{0,9}$/.test(text(site.arguments[0]))) {
            if (!is(e,"ActorSend",2)) continue;
            const id=Number(text(site.arguments[0])), msg=unwrap(e.arguments[1]);
            if (is(msg,"libNtve_gf_SetPosition2DH",2) &&
                msg.arguments.every(a=>atom(a) || tag(a)==="PropertyAccessExpression" && simple(a))) {
                sites.push([e.pos,e.end,text(site),"XY",msg.arguments.map(text),id]);
            } else if (tag(msg)==="StringLiteral") {
                const exact=/^"SetZ (-?(?:0|[1-9][0-9]{0,5}))(?:\.0{1,6})?"$/.exec(text(msg));
                if (exact && Math.abs(Number(exact[1]))<524288)
                    sites.push([e.pos,e.end,text(site),"Z",[exact[1]+".0"],id]);
            } else if (tag(msg)==="BinaryExpression" && text(msg.operatorToken)==="+" && text(msg.left)==='"SetZ "' &&
                       is(msg.right,"FixedToString",2) && atom(msg.right.arguments[0]) && text(msg.right.arguments[1])==="6") {
                sites.push([e.pos,e.end,text(site),"Z",[text(msg.right.arguments[0])],id]);
            }
            continue;
        }
        if (!simple(site)) continue;
        if (is(e,"ActorSend",2)) {
            const msg=unwrap(e.arguments[1]);
            if (is(msg,"libNtve_gf_SetTintColor",3) && simple(msg.arguments[0]) &&
                (simple(msg.arguments[1]) || tag(msg.arguments[1])==="NumericLiteral") &&
                tag(msg.arguments[2])==="NumericLiteral" && Number(text(msg.arguments[2]))===0) {
                sites.push([e.pos,e.end,text(site),"T",msg.arguments.slice(0,2).map(text)]);
                continue;
            }
            if (tag(site)==="Identifier") continue;
            if (tag(msg)!=="BinaryExpression" || text(msg.operatorToken)!=="+" || text(msg.left)!=='"SetZ "' ||
                !is(msg.right,"FixedToString",2) || !atom(msg.right.arguments[0]) ||
                text(msg.right.arguments[1])!=="6") continue;
            sites.push([e.pos,e.end,text(site),"Z",[text(msg.right.arguments[0])]]);
        } else if (tag(site)!=="Identifier" && text(e.arguments[1])==="c_animNameDefault" && tag(e.arguments[2])==="StringLiteral") {
            sites.push([e.pos,e.end,text(site),"A",e.arguments.slice(1).map(text)]);
        }
    }
    for (const fn of ["ActorFromDoodad","DoodadFromId","libNtve_gf_PlayAnimation","FixedToString","ActorSend"]) {
        if (declared.has(fn)) return "[]";
    }
    return JSON.stringify(sites.reverse().filter(([, , , kind, values])=>
        kind==="XY" ? !declared.has("libNtve_gf_SetPosition2DH") :
        kind==="T" ? !declared.has("libNtve_gf_SetTintColor") : kind!=="A" || values.every((arg,i)=>i===1 ||
            !(arg.match(/\b(?:libNtve_)?c_\w+/g)||[]).some(name=>declared.has(name)))));
}


// Editor callbacks often copy a global handoff into a local before
// querying a unit group. Check the entire use set (including nested calls)
// and retain the same library-reader evidence as for direct arguments.
function umsPlacedLocal(decl,{tag,spell,local,roots}) {
    const fn=decl.parent?.parent;
    if(tag(fn)!=="FunctionDeclaration" || decl.parent!==fn.body ||
       spell(decl.type)!=="region") return null;
    const id=spell(decl.name);
    if(roots.has(id) || fn.parameters.some(p=>spell(p.name)===id)) return null;
    const readers=new Set(), helpers=new Set();
    if(!umsEveryNode(fn.body,n=>{
        if(tag(n)!=="Identifier" || spell(n)!==id || n===decl.name) return true;
        if(n.pos<decl.end) return false;
        const read=umsShapeRead(n,spell,tag);
        if(read===null) return false;
        if(read) readers.add(read);
        else if(tag(n.parent)==="CallExpression") {
            const name=spell(n.parent.expression);
            if(local.has(name)) return false;
            helpers.add(name);
        }
        return true;
    })) return null;
    return {readers,helpers};
}


// Prove the origin of a region field independently of its runtime handle.
// Whole-record operations, indirect writes and unresolved callers invalidate
// the proof. A numeric index is always checked against the archive manifest.
function umsPlacedRegionOrigins(file,text,views) {
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>text.slice(n.pos,n.end).trim();
    const roots=new Set(), local=new Map(), calls=new Map(), escapes=new Set();
    for (const n of file.statements) {
        if (tag(n)==="VariableDeclaration" && !n.initializer) roots.add(spell(n.name));
        if (tag(n)==="FunctionDeclaration" && n.body) local.set(spell(n.name),n);
    }
    const localReads=new Map();
    // A whole-map reference has no placed ID. Admit it only when every
    // consumer reads geometry and cannot retain, compare or mutate identity.
    const scopeUses=text.includes('RegionEntireMap') ? new Map() : null;
    const borrowers=new Map(), slots=new Map(), destinations=new Map();
    const writes=new Map(), uses=new Set(), invalid=new Set();
    for(let n of views.symbols) {
        if (tag(n)==="StringLiteral") {
            escapes.add(spell(n).slice(1,-1));
            continue;
        }
        if (tag(n)!=="Identifier") continue;
        let key=spell(n), p=n.parent;
        if (local.has(key)) {
            if (tag(p)==="CallExpression" && p.expression===n) {
                if (!calls.has(key)) calls.set(key,[]);
                calls.get(key).push(p);
            } else if (tag(p)!=="FunctionDeclaration" || p.name!==n) escapes.add(key);
        }
        if (!roots.has(key)) continue;
        if (tag(p)==="VariableDeclaration" && p.name===n && p.parent===file) continue;
        if (tag(p)==="PropertyAccessExpression" && p.name===n) continue;
        while (p.expression===n && ["PropertyAccessExpression","ElementAccessExpression"].includes(tag(p))) {
            key+=tag(p)==="ElementAccessExpression"?"[]":"."+spell(p.name);
            n=p;
            p=p.parent;
        }
        uses.add(key);
        if (scopeUses && !(tag(p)==="BinaryExpression" && p.left===n && spell(p.operatorToken)==="=")) {
            if (!scopeUses.has(key)) scopeUses.set(key,[]);
            scopeUses.get(key).push(n);
        }
        if(tag(p)==="VariableDeclaration" && p.initializer===n) {
            const evidence=umsPlacedLocal(p,{tag,spell,local,roots});
            if(!evidence) invalid.add(key);
            else {
                if(!localReads.has(key)) localReads.set(key,[]);
                localReads.get(key).push(evidence);
            }
            continue;
        }
        if (tag(p)==="BinaryExpression") {
            const op=spell(p.operatorToken);
            if (["==","!="].includes(op)) continue;
            if (op==="=" && p.left===n && tag(p.parent)==="ExpressionStatement") {
                if (!writes.has(key)) writes.set(key,[]);
                destinations.set(p.right,key);
                writes.get(key).push(p.right);
                continue;
            }
        }
        if (tag(p)==="CallExpression" && p.arguments.includes(n)) {
            const name=spell(p.expression);
            if (local.has(name)) {
                if (!borrowers.has(key)) borrowers.set(key,[]);
                borrowers.get(key).push([p,name,p.arguments.indexOf(n)]);
                slots.set(n,key);
                continue;
            }
            if (!local.has(name) && !["RegionAddRegion","RegionAddRect","RegionAddCircle"].includes(name)) continue;
        }
        invalid.add(key);
    }
    // A placed global can be passed by value to a local reader or a typed
    // storage helper. A retained alias must independently pass the same proof.
    function borrow([site,name,index],facts) {
        const fn=local.get(name), param=fn.parameters[index];
        if (!param || fn.parameters.length!==site.arguments.length || escapes.has(name) ||
            spell(param.type)!=="region") return false;
        facts.helpers.add(name);
        const pending=[fn.body], id=spell(param.name);
        while (pending.length) {
            const item=pending.pop();
            sdk_utils.forEachChild(item,c=>{pending.push(c);});
            if (tag(item)!=="Identifier" || spell(item)!==id) continue;
            const p=item.parent;
            if (tag(p)==="CallExpression" && p.arguments.includes(item)) {
                const reader=spell(p.expression);
                const requirement=umsShapeRead(item,spell,tag);
                if (requirement!==null && !local.has(reader)) {
                    if (requirement) facts.readers.add(requirement);
                    else facts.helpers.add(reader);
                    continue;
                }
            }
            if (destinations.has(item)) {
                facts.deps.add(destinations.get(item));
                continue;
            }
            return false;
        }
        return true;
    }
    function prove(n,facts,seen) {
        while (tag(n)==="ParenthesizedExpression") n=n.expression;
        if (tag(n)==="NullKeyword") return true;
        if (slots.has(n)) {
            const source=slots.get(n);
            if (seen.has(source) || seen.size>=64 || !writes.has(source)) return false;
            facts.deps.add(source);
            return writes.get(source).every(v=>prove(v,facts,new Set(seen).add(source)));
        }
        if (tag(n)==="Identifier") {
            let fn=n.parent;
            while (fn && tag(fn)!=="FunctionDeclaration") fn=fn.parent;
            if (!fn || seen.has(fn) || seen.size>=64) return false;
            const name=spell(fn.name), sites=calls.get(name);
            if (!sites?.length || escapes.has(name)) return false;
            const slot=fn.parameters.findIndex(v=>spell(v.type)==="region" && spell(v.name)===spell(n));
            if (slot<0) return false;
            // Accept an unmodified parameter, never a local with the same spelling.
            const pending=[fn.body];
            while (pending.length) {
                const item=pending.pop();
                sdk_utils.forEachChild(item,c=>{pending.push(c);});
                if (tag(item)!=="Identifier" || spell(item)!==spell(n)) continue;
                // Whole-map arguments must flow only to this storage cell.
                if (item!==n) facts.otherParamUse=true;
                let dest=item;
                while (tag(dest.parent)==="ParenthesizedExpression") dest=dest.parent;
                const p=dest.parent;
                if (tag(p)==="VariableDeclaration" || (tag(p)==="BinaryExpression" &&
                    p.left===dest && spell(p.operatorToken)==="=")) return false;
            }
            const next=new Set(seen).add(fn);
            facts.helpers.add(name);
            return sites.every(site=>site.arguments.length===fn.parameters.length &&
                prove(site.arguments[slot],facts,next));
        }
        if (tag(n)!=="CallExpression") return false;
        if (spell(n.expression)==="RegionEntireMap" && !n.arguments.length && !local.has("RegionEntireMap")) {
            facts.entire=true;
            return true;
        }
        if (n.arguments.length!==1) return false;
        const name=spell(n.expression), arg=n.arguments[0];
        if (local.has(name)) return false;
        if (name==="RegionFromName") {
            // A computed lookup can only return a placed handle or null.
            // Its actual ID is checked by the emitted field codec.
            if (tag(arg)!=="StringLiteral" || spell(arg).includes("\\")) facts.computed=true;
            else facts.named.add(spell(arg).slice(1,-1));
            return true;
        }
        if (name!=="RegionFromId" || tag(arg)!=="NumericLiteral" || !/^(0|[1-9][0-9]*)$/.test(spell(arg))) return false;
        facts.ids.add(Number(spell(arg)));
        return true;
    }
    const result=new Map();
    for (const [key,values] of writes) {
        if (invalid.has(key) || !values.some(n=>["CallExpression","Identifier"].includes(tag(n)))) continue;
        let whole=false;
        for (let i=0;i<key.length;i++) if ((key[i]==="." || key[i]==="[") && uses.has(key.slice(0,i))) whole=true;
        if (whole) continue;
        const facts={ids:new Set(),named:new Set(),helpers:new Set(),deps:new Set(),readers:new Set(),computed:false};
        for(const proof of localReads.get(key)||[]) {
            for(const read of proof.readers) facts.readers.add(read);
            for(const helper of proof.helpers) facts.helpers.add(helper);
        }
        if (!(borrowers.get(key)||[]).every(site=>borrow(site,facts))) continue;
        if (!values.every(n=>prove(n,facts,new Set()))) continue;
        if (facts.entire) {
            if (facts.otherParamUse || facts.deps.size || facts.computed ||
                facts.named.size || !facts.ids.size || borrowers.has(key)) continue;
            const valid=(scopeUses.get(key)||[]).every(n=>{
                const read=umsShapeRead(n,spell,tag), p=n.parent;
                if (read===null) return false;
                if (tag(p)==="CallExpression") {
                    const fn=spell(p.expression);
                    if (local.has(fn) || (!read && p.arguments.length!==(fn==="RegionContainsPoint"?2:1))) return false;
                }
                if (read) facts.readers.add(read);
                return true;
            });
            if (!valid) continue;
        }
        if (facts.ids.size || facts.named.size || facts.computed) result.set(key,facts);
    }
    // Check connected aliases together, including manifest and include guards
    // in the caller. A rejected destination invalidates its upstream proof.
    const rows=[];
    for (const [key,facts] of result) {
        const pending=[key], visited=new Set(), ids=new Set(), named=new Set(), helpers=new Set();
        const readers=new Set();
        let computed=false, valid=true;
        while (pending.length) {
            const dep=pending.pop();
            if (visited.has(dep)) continue;
            visited.add(dep);
            const next=result.get(dep);
            if (!next) { valid=false; break; }
            if (dep!==key) helpers.add(dep.split(/[.\[]/)[0]);
            for (const reader of next.readers) readers.add(reader);
            for (const x of next.deps) pending.push(x);
            for (const x of next.ids) ids.add(x);
            for (const x of next.named) named.add(x);
            for (const x of next.helpers) helpers.add(x);
            computed=computed || next.computed;
        }
        if (valid) {
            const row=[key,[...ids],[...named],[...helpers],computed,[...readers]];
            if (facts.entire) row.push("whole");
            rows.push(row);
        }
    }
    return rows;
}

// Project string literals and decimal substitutions without executing map code.
// Unknown branches and ambiguous numeric addition retain the computed status.
function umsCatalogSelector(expression) {
    const source="string selector(){return "+expression+";}";
    const file=umsAnalysisFile("Selector.galaxy",source);
    if (file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length ||
        file.statements.length!==1) return null;
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const text=n=>source.slice(n.pos,n.end).trim();
    const body=file.statements[0].body?.statements;
    if (!body || body.length!==1 || tag(body[0])!=="ReturnStatement") return null;
    function project(n,depth) {
        if (!n || depth>32) return null;
        if (tag(n)==="ParenthesizedExpression") return project(n.expression,depth+1);
        if (tag(n)==="StringLiteral") {
            const literal=text(n);
            return literal.includes("\\") ? null : [literal.slice(1,-1)];
        }
        if (tag(n)==="CallExpression" && tag(n.expression)==="Identifier" &&
            text(n.expression)==="IntToString" && n.arguments.length===1) return [null];
        if (tag(n)!=="BinaryExpression" || text(n.operatorToken)!=="+") return null;
        const left=project(n.left,depth+1), right=project(n.right,depth+1);
        return left && right && left.length+right.length<=16 ? left.concat(right) : null;
    }
    const parts=project(body[0].expression,0);
    return parts ? JSON.stringify(parts) : null;
}

// Record the arguments once in the owning continuation. Do not lift calls
// from expressions or unbraced branches into the enclosing block.
function umsSkipScope(text,begin,end) {
    const file=umsAnalysisFile("skip.galaxy",text);
    if(file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return null;
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>text.slice(n.pos,n.end).trim();
    const stack=[[file,null,null]], edits=[];
    let opened=false;
    while(stack.length) {
        const [node,parent,block]=stack.pop();
        if(tag(node)==="CallExpression" && tag(node.expression)==="Identifier") {
            const name=spell(node.expression);
            if(name==="TriggerSkippableBegin" || name==="TriggerSkippableEnd") {
                const start=name==="TriggerSkippableBegin";
                if(tag(parent)!=="ExpressionStatement" || !block?.statements?.includes(parent) ||
                   node.arguments.length!==(start?5:0) || text[parent.end-1]!==";") return null;
                const left=node.expression.pos+text.slice(node.expression.pos,node.expression.end).search(/\S/);
                let body=start?begin:end;
                if(start) {
                    opened=true;
                    body=body.replace(/@([0-4])/g,(_,i)=>spell(node.arguments[i]));
                }
                edits.push([left,parent.end,body]);
            }
        }
        sdk_utils.forEachChild(node,c=>{stack.push([c,node,parent]);});
    }
    if(!opened) return null;
    let limit=text.length;
    for(const [a,b,replacement] of edits.sort((x,y)=>y[0]-x[0])) {
        if(b>limit) return null;
        text=text.slice(0,a)+replacement+text.slice(b);
        limit=a;
    }
    return text;
}

// Return the exact arguments of catalog mutations, excluding user-defined
// overloads, declarations, comments and lookalike names.
function umsCatalogTargets(text, names) {
    const file=umsAnalysisFile("catalog.galaxy",text);
    if(file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return null;
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>text.slice(n.pos,n.end).trim();
    const wanted=new Set(JSON.parse(names)), out=[];
    for(const n of file.statements) {
        if(tag(n)==="FunctionDeclaration" && n.name && n.body) wanted.delete(spell(n.name));
    }
    const stack=[[file,""]];
    while(stack.length) {
        let [node,owner]=stack.pop();
        if(tag(node)==="FunctionDeclaration" && node.name) owner=spell(node.name);
        if(tag(node)==="CallExpression" && tag(node.expression)==="Identifier") {
            const name=spell(node.expression);
            if(wanted.has(name)) out.push([owner,name,node.arguments.map(spell)]);
        }
        sdk_utils.forEachChild(node,c=>{stack.push([c,owner]);});
    }
    return JSON.stringify(out.reverse());
}

// A fresh native thread has no useful UnitLastCreated register. Carry a
// register over a straight-line run only to the first possible new producer.
function umsLastUnit(text,known) {
    const file=umsAnalysisFile("register.galaxy",text);
    if(file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return null;
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>text.slice(n.pos,n.end).trim();
    const name=n=>tag(n)==="CallExpression" && tag(n.expression)==="Identifier"?spell(n.expression):"";
    const native=new Set(JSON.parse(known));
    const edits=[], nodes=[file];
    while(nodes.length) {
        const node=nodes.pop();
        sdk_utils.forEachChild(node,c=>{nodes.push(c);});
        if(!node.statements || node===file) continue;
        let parked=null, used=false;
        for(const stmt of node.statements) {
            if(tag(stmt)!=="ExpressionStatement") { parked=null; continue; }
            const expr=stmt.expression;
            if(name(expr)==="Wait" && expr.arguments.length===2) {
                // Evaluate the register before Wait only if its arguments cannot replace it.
                const args=[...expr.arguments];
                let safe=true;
                while(args.length) {
                    const arg=args.pop();
                    sdk_utils.forEachChild(arg,c=>{args.push(c);});
                    if(tag(arg)==="CallExpression" && (!native.has(name(arg)) ||
                        name(arg)==="UnitCreate" || name(arg)==="TriggerExecute")) safe=false;
                }
                if(!safe) { parked=null; continue; }
                if(!parked) { parked=expr; used=false; }
                continue;
            }
            if(!parked) continue;
            const walk=[expr], reads=[];
            let barrier=false;
            const opaque=[];
            while(walk.length) {
                const child=walk.pop();
                sdk_utils.forEachChild(child,c=>{walk.push(c);});
                if(tag(child)!=="CallExpression") continue;
                const target=name(child);
                if(target==="UnitLastCreated" && !child.arguments.length) reads.push(child);
                else if(target==="UnitCreate" || target==="TriggerExecute" || !native.has(target)) {
                    barrier=true;
                    if(child!==expr) opaque.push(child);
                }
            }
            // Enclosing calls cannot run before their own arguments. Keep
            // siblings conservative regardless of VM argument evaluation order.
            const stable=reads.filter(r=>opaque.every(c=>c.pos<=r.pos && r.end<=c.end));
            if(stable.length) {
                if(!used) {
                    const pos=parked.expression.pos+text.slice(parked.expression.pos,parked.expression.end).search(/\S/);
                    edits.push([pos,pos,"uwLastUnit47=UnitLastCreated();\n"]);
                    used=true;
                }
                for(const read of stable) edits.push([read.pos,read.end," uwLastUnit47"]);
            }
            if(barrier) parked=null;
        }
    }
    for(const [a,b,replacement] of edits.sort((x,y)=>y[0]-x[0])) {
        text=text.slice(0,a)+replacement+text.slice(b);
    }
    return edits.length ? text : null;
}
