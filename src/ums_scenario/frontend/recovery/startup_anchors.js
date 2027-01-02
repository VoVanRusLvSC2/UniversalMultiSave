// An anchor created by a private map initializer may outlive its local
// variable. Project only direct scalar handoffs and their layout consumers.
function umsStartupAnchors(file,{preservesLast,stockParts,stockSlots,stockRecipes,stockWriters,layoutRuns,layoutGroups,tag,spell,call,defs,hiddenCalls,sdkUI,stockType,strings,referenced,claimTail,controlParent,startupCaptions,safeArguments,startupWindows,shadowedConstants,localNames,startupPositions,fixedWindows,eagerChildren,projectedRosters,boundedRosters,atomicWindows,preset,seatCursor,broadcasts,broadcastCursor}) {
    const result=[], slotOwners=new Map();
    if (["TriggerCreate","TriggerAddEventMapInit"].some(n=>defs.has(n)||hiddenCalls.has(n))) return result;
    const eq=n=>tag(n)==="BinaryExpression" && tag(n.operatorToken)==="EqualsToken";
    const refs=new Map();
    function track(name) { if (!refs.has(name)) refs.set(name,[]); }
    const closes=umsCaptionExit({tag,spell,call,defs,hiddenCalls,stockType,safeArguments});
    const candidates=[];
    for (const [name,fn] of defs) {
        const literal=strings.get(name);
        if (!fn || !literal || referenced.has(name) || spell(fn.type)!=="bool" ||
            fn.parameters.length!==2 || !fn.parameters.every(p=>spell(p.type)==="bool") ||
            !fn.body.statements.some(s=>defs.has(call(s.expression)) || call(s.expression?.right)==="DialogLastCreated" || tag(s)==="ForStatement" || tag(s)==="WhileStatement" || ["DialogControlSetPositionRelative","DialogControlHookupStandard"].includes(call(s.expression)))) continue;
        const create=literal.parent, assign=create.parent, block=assign?.parent?.parent;
        if (call(create)!=="TriggerCreate" || create.arguments.length!==1 || !eq(assign) ||
            assign.right!==create || tag(assign.left)!=="Identifier" ||
            tag(assign.parent)!=="ExpressionStatement" || tag(block?.parent)!=="FunctionDeclaration") continue;
        const handle=spell(assign.left);
        track(handle);
        candidates.push({name,fn,handle,assign,block});
    }
    if (!candidates.length) return result;
    // A once-only event is insufficient if its registration can run twice.
    // Trace direct top-level calls all the way to the engine entry point.
    for (const name of defs.keys()) track(name);
    const positionIndex=umsPositionIndex(file,candidates,{tag,spell,call});
    const stack=[file];
    while(stack.length) {
        const node=stack.pop(), kind=tag(node);
        if(positionIndex.collect) positionIndex.collect(node,kind);
        if (kind==="Identifier") {
            if (tag(node.parent)!=="FunctionDeclaration" || node.parent.name!==node)
                refs.get(spell(node))?.push(node);
        }
        sdk_utils.forEachChild(node,c=>{stack.push(c);});
    }
    function startup(fn,chain) {
        while (tag(fn)==="FunctionDeclaration") {
            const name=spell(fn.name), sites=refs.get(name);
            if (defs.get(name)!==fn || strings.has(name) || chain.includes(name)) return false;
            chain.push(name);
            if (name===umsStartupSymbols(file,tag,spell).entry) return !sites.length;
            if (sites.length!==1) return false;
            const invoke=sites[0].parent, statement=invoke.parent;
            if (call(invoke)!==name || invoke.expression!==sites[0] ||
                tag(statement)!=="ExpressionStatement" || tag(statement.parent)!=="Block") return false;
            fn=statement.parent.parent;
        }
        return false;
    }
    for (const {name,fn,handle,assign,block} of candidates) {
        const chain=[name,handle], uses=refs.get(handle);
        const decl=uses.find(n=>tag(n.parent)==="VariableDeclaration" && n.parent.parent===file &&
            n.parent.name===n && spell(n.parent.type)==="trigger" && !n.parent.initializer);
        const event=uses.find(n=>call(n.parent)==="TriggerAddEventMapInit" && n.parent.arguments.length===1 &&
            tag(n.parent.parent)==="ExpressionStatement" && n.parent.parent.parent===block);
        if (!decl || uses.length!==3 || !startup(block.parent,chain)) continue;
        const body=fn.body.statements, locals=new Map();
        if (!event) {
            // The binder also has to find the tracked, one-shot clock.
            // A periodic or manually runnable callback is never exclusive.
            const elapsed=uses.find(n=>call(n.parent)==="TriggerAddEventTimeElapsed" &&
                n.parent.arguments.length===3 && n.parent.arguments[0]===n &&
                tag(n.parent.parent)==="ExpressionStatement" && n.parent.parent.parent===block);
            if(!elapsed || elapsed.pos<assign.end || defs.has("TriggerAddEventTimeElapsed") ||
               hiddenCalls.has("TriggerAddEventTimeElapsed")) continue;
            for(const loop of body) {
                if(tag(loop)!=="WhileStatement") continue;
                const seat=seatCursor(loop);
                if(seat) umsSeatWindow(loop,seat,chain,atomicWindows,{tag,spell,call,sdkUI,defs,
                    hiddenCalls,stockType,localNames,preset},true);
            }
            continue;
        }
        if(event.pos<assign.end) continue;
        slotOwners.set(fn.body,chain);
        umsStartupBackdrops(file,body,chain,startupCaptions,
            {tag,spell,call,defs,hiddenCalls,sdkUI,stockType,safeArguments,localNames,shadowedConstants});
        for(const s of body) {
            if (tag(s)==="VariableDeclaration" && spell(s.type)==="int" && !s.initializer)
                locals.set(spell(s.name),{decl:s.name,uses:[]});
        }
        // Follow direct, single-use setup helpers only. A second invocation
        // could overwrite the previous label while it remains visible.
        const queue=[[fn,chain,[]]];
        while(queue.length) {
            const [owner,route,suffix]=queue.pop();
            for(const stmt of owner.body.statements) {
                if(tag(stmt)!=="ExpressionStatement") continue;
                const id=call(stmt.expression),callee=defs.get(id);
                if(!callee || spell(callee.type)!=="void" || callee.parameters.length ||
                   hiddenCalls.has(id) || strings.has(id) || route.includes(id) ||
                   refs.get(id)?.length!==1 || refs.get(id)[0]!==stmt.expression.expression ||
                   stmt.expression.arguments.length) continue;
                const next=[id,...route];
                const tail=owner.body.statements.slice(owner.body.statements.indexOf(stmt)+1).concat(suffix);
                queue.push([callee,next,tail]);
                umsAtomicWindow(callee.body.statements,next,tail,atomicWindows,
                    {tag,spell,call,preset,sdkUI,localNames,stockType,defs,hiddenCalls});
                umsStartupCaptions(callee.body.statements,next,decl.parent.end,startupCaptions,
                    {tag,spell,call,sdkUI,stockType,safeArguments},true,()=>closes(tail));
            }
        }
        for(const loop of body) {
            if(tag(loop)!=="WhileStatement") continue;
            const recipient=broadcastCursor(loop);
            if(recipient) umsBroadcast(file,loop,recipient,chain,broadcasts,
                {tag,spell,call,sdkUI,stockType,localNames,preset,defs,hiddenCalls});
            const seat=seatCursor(loop);
            if(seat) umsSeatWindow(loop,seat,chain,atomicWindows,{tag,spell,call,sdkUI,defs,
                hiddenCalls,stockType,localNames,preset});
        }
        umsFixedWindows(body,chain,fixedWindows,eagerChildren,projectedRosters,boundedRosters,preset,fn.parameters[1].name,{tag,spell,call,localNames,safeArguments,stockType,sdkUI});
        umsFixedDecoration(body,chain,decl.parent.end,startupCaptions,fixedWindows,
            {tag,spell,call,sdkUI,stockType,hiddenCalls,defs,shadowedConstants});
        umsStartupPositions(file,body,chain,startupPositions,
            {positionIndex,tag,spell,call,sdkUI,defs,hiddenCalls,refs,localNames,shadowedConstants,strings});
        umsStartupWindows(file,body,chain,refs,startupWindows,
            {tag,spell,call,defs,hiddenCalls,sdkUI,stockType,shadowedConstants,localNames,strings});
        umsStartupCaptions(body,chain,decl.parent.end,startupCaptions,
            {tag,spell,call,sdkUI,stockType,safeArguments});
        result.push(...umsLoopAnchors(body,locals,chain,decl.parent.end,
            {tag,spell,call,sdkUI,defs,hiddenCalls,stockType,controlParent}));
        const work=[fn];
        while(work.length) {
            const n=work.pop();
            if(tag(n)==="Identifier") {
                const local=locals.get(spell(n));
                if(local && n!==local.decl) local.uses.push(n);
            }
            sdk_utils.forEachChild(n,c=>{work.push(c);});
        }
        umsLayoutGroups(body,locals,chain,decl.parent.end,layoutGroups,layoutRuns,
            {tag,spell,call,sdkUI,stockType,safeArguments,defs,hiddenCalls});
        for(const [id,local] of locals) {
            let claim=null, valid=true, linked=false;
            const positions=[];
            for(const use of local.uses.sort((a,b)=>a.pos-b.pos)) {
                const expr=use.parent, s=expr.parent;
                if(tag(s)!=="ExpressionStatement" || s.parent!==fn.body) {valid=false;break;}
                if(!claim && eq(expr) && expr.left===use) {
                    if(spell(expr.right)==="c_invalidDialogControlId") continue;
                    const i=body.indexOf(s);
                    let before=i-1;
                    while (before>=0) {
                        const setter=body[before].expression;
                        if (!["DialogControlSetVisible","DialogControlSetPositionRelative"].includes(call(setter)) ||
                            !sdkUI(setter) || call(setter.arguments[0])!=="DialogControlLastCreated" ||
                            !sdkUI(setter.arguments[0])) break;
                        if (tag(body[before])!=="ExpressionStatement" ||
                            claimTail([body[before]],0,use,new Set())!==1) break;
                        if (call(setter)==="DialogControlSetPositionRelative") linked=true;
                        before--;
                    }
                    if(call(expr.right)!=="DialogControlLastCreated" || !sdkUI(expr.right) ||
                        before<0 || tag(body[before])!=="ExpressionStatement" || !stockType(body[before].expression)) {valid=false;break;}
                    claim=use;
                    const next=body[i+1]?.expression;
                    linked=linked || (call(next)==="DialogControlSetPositionRelative" && sdkUI(next) &&
                        call(next.arguments[0])==="DialogControlLastCreated" && sdkUI(next.arguments[0]));
                } else if(claim && call(expr)==="DialogControlSetPositionRelative" &&
                        sdkUI(expr) && expr.arguments[3]===use) linked=true;
                else {valid=false;break;}
                positions.push(use.pos);
            }
            if(valid && claim && linked && decl.parent.end<claim.pos)
                result.push([chain,id,decl.parent.end,positions]);
        }
    }
    if(stockRecipes?.size) stockSlots.push(...umsStockSlots(file,stockRecipes,stockWriters,slotOwners,
        {tag,spell,defs,localNames,hiddenCalls,sdkUI,call,refs,strings,shadowedConstants}));
    if(stockSlots.length) stockParts.push(...umsStockParts(file,slotOwners,startupPositions,stockSlots,
        {tag,spell,defs,localNames,hiddenCalls,sdkUI,call,refs,strings,shadowedConstants,preservesLast,stockType,controlParent,safeArguments}));
    return result;
}

// A caption can be positioned against a named control without ever being
// assigned a variable. Capture its handle while it is still LastCreated.
// Never rerun the constructor, style setter, or the player's callback.
function umsStartupCaptions(body,chain,decl,output,{tag,spell,call,sdkUI,stockType,safeArguments},helper=false,closed=null) {
    const direct=(i,name)=>{
        const stmt=body[i], expr=stmt?.expression;
        return stmt && tag(stmt)==="ExpressionStatement" && tag(expr)==="CallExpression" &&
            call(expr)===name && sdkUI(expr) ? expr : null;
    };
    const usesLast=expr=>expr && call(expr.arguments[0])==="DialogControlLastCreated" &&
        sdkUI(expr.arguments[0]) && safeArguments(expr.arguments.slice(1));
    let labels=0,images=0;
    for(let i=0;i<body.length;i++) {
        const image=direct(i,"libNtve_gf_CreateDialogItemImage");
        const creator=image || direct(i,"libNtve_gf_CreateDialogItemLabel");
        if(!creator) continue;
        // Keep existing label keys stable when decorations are added.
        const ordinal=image ? "image"+(++images) : ++labels;
        if(decl>=body[i].end || !stockType(creator) || !safeArguments(creator.arguments)) continue;
        let j=i+1;
        const style=direct(j,"libNtve_gf_SetDialogItemStyle");
        if(style) {
            if(image || !usesLast(style) || tag(style.arguments[1])!=="StringLiteral") continue;
            j++;
        }
        const place=direct(j,"DialogControlSetPositionRelative");
        if(!usesLast(place)) continue;
        const ref=place.arguments[3];
        let base=ref;
        if(helper || image) while(tag(base)==="PropertyAccessExpression") base=base.expression;
        if(tag(base)!=="Identifier") continue;
        if(helper && !image) {
            // A sibling image may be aligned to the same button without
            // capturing the implicit label. No computed argument may run.
            const sibling=direct(j+1,"DialogControlSetPositionRelative");
            if(!sibling || spell(sibling.arguments[3])!==spell(ref) ||
               !safeArguments(sibling.arguments)) continue;
            let target=sibling.arguments[0];
            while(tag(target)==="PropertyAccessExpression") target=target.expression;
            if(tag(target)!=="Identifier" || spell(sibling.arguments[0])===spell(ref)) continue;
            j++;
        }
        // A later handoff could give the same handle two owners. Stop at
        // a fresh constructor whose arguments cannot access this label.
        const next=body[j+1];
        if(!next ? (image || !closed?.()) : (tag(next)!=="ExpressionStatement" || tag(next.expression)!=="CallExpression" ||
            !stockType(next.expression) || !safeArguments(next.expression.arguments))) continue;
        output.push({chain,ordinal,decl,stop:body[i].end,...(image?{image:true}:{})});
    }
}

// A field can escape through the implicit last-created cursor even when its
// explicit references are private. Prove both lifetimes before certification.
function umsDecorations(file,names,{tag,spell,call,sdkUI,localNames,defs,hiddenCalls,scalarHandoff}) {
    const uses=new Map(names.filter(n=>!localNames.has(n)).map(n=>[n,[]]));
    if (!uses.size) return [];
    const work=[file], result=[];
    while(work.length) {
        const node=work.pop();
        if(tag(node)==="Identifier") uses.get(spell(node))?.push(node);
        sdk_utils.forEachChild(node,c=>{work.push(c);});
    }
    const setters=new Set(["DialogControlSetVisible","DialogControlSetPositionRelative",
        "libNtve_gf_SetDialogItemText","libNtve_gf_SetDialogItemImage","libNtve_gf_SetDialogItemStyle"]);
    function safeUse(expr,node) {
        return sdkUI(expr) && setters.has(call(expr)) &&
            (expr.arguments[0]===node || (call(expr)==="DialogControlSetPositionRelative" && expr.arguments[3]===node));
    }
    function last(expr) {return call(expr)==="DialogControlLastCreated" && sdkUI(expr);}
    // A literal, or a single dominating assignment to a fixed local.
    // Computed durations may be negative and have no timestamp.
    function timedDuration(arg,block) {
        const valid=n=>/^\d+(?:\.\d+)?$/.test(spell(n)) && Number(spell(n))>=0;
        if(valid(arg)) return true;
        if(tag(arg)!=="Identifier" || tag(block.parent)!=="FunctionDeclaration") return false;
        const name=spell(arg);
        let declared=false, assigned=false, safe=true;
        function visit(n) {
            if(!safe || n.pos>=arg.pos) return;
            if(tag(n)==="Identifier" && spell(n)===name) {
                const p=n.parent;
                if(tag(p)==="VariableDeclaration" && p.name===n && !p.initializer &&
                   spell(p.type)==="fixed" && !declared) declared=true;
                else if(tag(p)==="BinaryExpression" && p.left===n &&
                        spell(p.operatorToken)==="=" && tag(p.parent)==="ExpressionStatement" &&
                        p.parent.parent===block && declared && !assigned && valid(p.right)) assigned=true;
                else if(!assigned || p.left===n || tag(p)==="PostfixUnaryExpression" ||
                        tag(p)==="PrefixUnaryExpression") safe=false;
            }
            sdk_utils.forEachChild(n,c=>{visit(c);});
        }
        visit(block);
        return safe && assigned;
    }
    function readsLast(n) {
        if(last(n)) return true;
        let found=false;
        sdk_utils.forEachChild(n,c=>{if(readsLast(c)) found=true;});
        return found;
    }
    for (const [name,nodes] of uses) {
        let claim, valid=true;
        const effects=new Set();
        for(const node of nodes) {
            const p=node.parent;
            if(tag(p)==="VariableDeclaration" && p.name===node && !p.initializer) continue;
            if(tag(p)==="BinaryExpression" && p.left===node && spell(p.operatorToken)==="=" &&
               tag(p.parent)==="ExpressionStatement") {
                if(spell(p.right)==="c_invalidDialogControlId") continue;
                if(!claim && last(p.right)) {claim=p.parent;continue;}
            }
            if(safeUse(p,node)) { effects.add(call(p)); continue; }
            valid=false;break;
        }
        if(!valid || !claim || tag(claim.parent)!=="Block") continue;
        const body=claim.parent.statements, at=body.indexOf(claim);
        function implicit(stmt) {
            const e=stmt?.expression;
            if(!e || !sdkUI(e) || !setters.has(call(e)) || !last(e.arguments[0]) ||
               e.arguments.slice(1).some(readsLast)) return false;
            effects.add(call(e));return true;
        }
        let i=at-1, j=at+1;
        while(i>=0 && implicit(body[i])) i--;
        while(j<body.length && implicit(body[j])) j++;
        const make=body[i]?.expression, next=body[j]?.expression;
        if(!make || !sdkUI(make)) continue;
        const image=call(make)==="libNtve_gf_CreateDialogItemImage";
        if(!image && !(call(make)==="libNtve_gf_CreateDialogItemLabel" && ["true","false"].includes(spell(make.arguments[8])))) continue;
        const direct=next && sdkUI(next) &&
            /^libNtve_gf_CreateDialogItem(Image|Button|Label|CheckBox)$/.test(call(next)) &&
            !next.arguments.some(readsLast);
        // A label can precede a grid. Use the same first-iteration and
        // no-escape proof as other scalar handoffs, including nested loops.
        if(!direct && (image || j>=body.length || tag(claim.parent.parent)!=="FunctionDeclaration" ||
            !scalarHandoff(body,j,claim.expression.left))) continue;
        if(image && spell(make.arguments[6])!=='StringToText("")') continue;
        const allowed=image ? ["libNtve_gf_SetDialogItemImage"] : ["libNtve_gf_SetDialogItemText"];
        if(!image) {
            // Prove the all-seat baseline before allowing any later change
            // to a style inherited from the layout.
            for(let k=i+1;k<j;k++){
                if(k===at) continue;
                const e=body[k].expression;
                if(call(e)!=="libNtve_gf_SetDialogItemStyle") continue;
                const group=e.arguments[2];
                if(call(group)==="PlayerGroupAll" && !group.arguments.length &&
                    !defs.has(call(group)) && !hiddenCalls.has(call(group)))
                    allowed.push(call(e));
            }
        }
        if([...effects].some(n=>n.startsWith("libNtve") && !allowed.includes(n))) continue;
        if(!image && spell(make.arguments[8])==="true") {
            effects.add("AnimatedWriteout");
            // An empty caption has no initial text to resume. Later captions
            // must all pass through the observed setter. No reads or aliases.
            if(spell(make.arguments[6])==='StringToText("")' &&
               make.arguments.length===10 && timedDuration(make.arguments[9],claim.parent) &&
               effects.has("libNtve_gf_SetDialogItemText") &&
               [...effects].every(op=>["AnimatedWriteout","DialogControlSetPositionRelative",
                   "libNtve_gf_SetDialogItemText"].includes(op)) &&
               !defs.has("StringToText") && !hiddenCalls.has("StringToText"))
                effects.add("CaptionClock");
        }
        result.push([name,image?"Image":"Label",[...effects].sort()]);
    }
    return result;
}

// Extract contiguous stock forms. Only constructor arguments are projected;
// calls after the form (bank access, player actions) never enter the recipe.
function umsStockForms(file,{tag,spell,call,argument,sdkUI,defs,hiddenCalls,localNames,containingFunction,shadowedConstants}) {
    const stack=[file], starts=[], uses=new Map(), listeners=[];
    if (["c_playerAny","c_invalidDialogControlId","c_triggerControlEventTypeChecked"].some(n=>shadowedConstants.has(n))) return [];
    const eq=n=>tag(n)==="BinaryExpression" && spell(n.operatorToken)==="=";
    while(stack.length) {
        const n=stack.pop();
        sdk_utils.forEachChild(n,c=>{stack.push(c);});
        if(tag(n)==="Identifier") {
            const id=spell(n);
            if(!uses.has(id)) uses.set(id,[]);
            uses.get(id).push(n);
        }
        if(tag(n)!=="CallExpression") continue;
        if(call(n)==="DialogCreate" && sdkUI(n) && tag(n.parent)==="ExpressionStatement" &&
           tag(n.parent.parent)==="Block") starts.push(n);
        if(call(n)==="TriggerAddEventDialogControl" && n.arguments.length===4 &&
           spell(n.arguments[1])==="c_playerAny" && spell(n.arguments[2])==="c_invalidDialogControlId" &&
           spell(n.arguments[3])==="c_triggerControlEventTypeChecked" && !defs.has(call(n)) &&
           !hiddenCalls.has(call(n))) listeners.push(spell(n.arguments[0]));
    }
    function constant(a) {
        if(tag(a)==="Identifier" && shadowedConstants.has(spell(a))) return null;
        if(call(a)==="StringExternal" && !defs.has(call(a)) && !hiddenCalls.has(call(a)) &&
            a.arguments.length===1 && tag(a.arguments[0])==="StringLiteral") return spell(a);
        return argument(a);
    }
    function claim(stmt,getter) {
        const e=stmt?.expression;
        if(!eq(e) || tag(e.left)!=="Identifier" || localNames.has(spell(e.left)) ||
           call(e.right)!==getter || !sdkUI(e.right)) return null;
        return spell(e.left);
    }
    function setter(n) {
        return call(n)==="libNtve_gf_SetDialogItemChecked" && n.arguments.length===3 &&
            !defs.has(call(n)) && !hiddenCalls.has(call(n));
    }
    function checkedAccess(n,ref) {
        if(tag(n)!=="CallExpression" || n.arguments[0]!==ref) return false;
        const name=call(n);
        return setter(n) || (name==="libNtve_gf_DialogItemIsChecked" &&
            n.arguments.length===2 && !defs.has(name) && !hiddenCalls.has(name));
    }
    // Helpers may persist a boolean to a profile. Prove that the handle
    // itself never escapes and keep every helper out of the replay recipe.
    const closedParameters=new Set();
    function accepts(n,ref,helpers,active=new Set()) {
        const name=call(n), fn=defs.get(name), pos=n.arguments.indexOf(ref);
        if(!fn?.body || pos<0 || hiddenCalls.has(name) || active.has(name) || active.size>=32 ||
           fn.parameters.length!==n.arguments.length || spell(fn.parameters[pos].type)!=="int") return false;
        const parameter=fn.parameters[pos];
        // Reuse a proof only within the current field so helper dependencies
        // are never omitted from the cross-library check.
        if(closedParameters.has(parameter)) return true;
        const id=spell(parameter.name), work=[fn.body];
        active.add(name);
        let count=0;
        while(work.length) {
            const x=work.pop();
            sdk_utils.forEachChild(x,c=>{work.push(c);});
            if(tag(x)==="Identifier" && spell(x)===id) {
                if(!checkedAccess(x.parent,x) && (tag(x.parent)!=="CallExpression" ||
                   !accepts(x.parent,x,helpers,active))) return false;
                helpers.add(call(x.parent));
                count++;
            }
        }
        active.delete(name);
        if(count>0) closedParameters.add(parameter);
        return count>0;
    }
    function checked(name,left) {
        closedParameters.clear();
        const events=[],helpers=new Set();
        for(const ref of uses.get(name)||[]) {
            const p=ref.parent;
            if(ref===left || (tag(p)==="VariableDeclaration" && p.name===ref && !p.initializer)) continue;
            if(eq(p) && p.left===ref && spell(p.right)==="c_invalidDialogControlId") continue;
            if(tag(p)==="BinaryExpression" && spell(p.operatorToken)==="==" && p.right===ref &&
                call(p.left)==="EventDialogControl" && !defs.has(call(p.left)) && !hiddenCalls.has(call(p.left))) {
                events.push(containingFunction(p));continue;
            }
            if(checkedAccess(p,ref)) {helpers.add(call(p));continue;}
            if(tag(p)==="CallExpression" && accepts(p,ref,helpers)) {helpers.add(call(p));continue;}
            return null;
        }
        return {events,helpers:[...helpers]};
    }
    const forms=[];
    for(const start of starts) {
        const body=start.parent.parent.statements;
        let i=body.indexOf(start.parent)+1;
        const owner=claim(body[i++],"DialogLastCreated");
        if(!owner) continue;
        const args=start.arguments.map(constant);
        if(args.includes(null)) continue;
        const children=[], checks=[];
        let valid=true;
        while(i<body.length) {
            const make=body[i].expression, type=call(make);
            if(!/^libNtve_gf_CreateDialogItem(Label|CheckBox|Button)$/.test(type)) break;
            if(!sdkUI(make) || call(make.arguments[0])!=="DialogLastCreated" || !sdkUI(make.arguments[0])) {valid=false;break;}
            const values=make.arguments.slice(1).map(constant);
            if(values.includes(null) || (type.endsWith("Label") && values[7]!=="false")) {valid=false;break;}
            i++;
            const name=claim(body[i],"DialogControlLastCreated");
            if(!name && !type.endsWith("Label")) {valid=false;break;}
            if(name && type.endsWith("CheckBox") && values[5]==='StringToText("")') {
                const facts=checked(name,body[i].expression.left);
                if(facts) checks.push([name,facts]);
            }
            if(name) i++;
            children.push([type,values,name]);
        }
        if(valid && checks.length && children.at(-1)?.[2]) forms.push({owner,args,children,checks,listeners});
    }
    return forms;
}

// A trailing decoration under a fixed array cell has no field of its own.
// Publish only after the final setter. This preserves the implicit cursor
// and lets the ordinary stock codec verify both child and parent.
function umsFixedDecoration(body,chain,decl,output,sites,{tag,spell,call,sdkUI,stockType,hiddenCalls,defs,shadowedConstants}) {
    const end=body.length-1;
    if(!sites || end<3 || tag(body[end])!=="ReturnStatement" || tag(body[end].expression)!=="TrueKeyword") return;
    const setter=body[end-1].expression, make=body[end-2].expression, bind=body[end-3].expression;
    if(!body.slice(end-3,end).every(s=>tag(s)==="ExpressionStatement")) return;
    if(tag(bind)!=="BinaryExpression" || tag(bind.left)!=="ElementAccessExpression" ||
       !sites.some(([path,route,,pos])=>route===chain && pos===bind.pos && path===spell(bind.left))) return;
    if(tag(make)!=="CallExpression" || !["c_triggerControlTypeLabel","c_triggerControlTypeImage"].includes(stockType(make)) ||
       !["libNtve_gf_CreateDialogItemLabel","libNtve_gf_CreateDialogItemImage"].includes(call(make)) ||
       call(make.arguments[0])!=="DialogLastCreated" || !sdkUI(make.arguments[0])) return;
    if(call(setter)!=="DialogControlSetVisible" || !sdkUI(setter)) return;
    const [handle,group,value]=setter.arguments;
    if(call(handle)!=="DialogControlLastCreated" || !sdkUI(handle) ||
       call(group)!=="PlayerGroupAll" || group.arguments.length ||
       !["TrueKeyword","FalseKeyword"].includes(tag(value))) return;
    const deps=new Set(["DialogLastCreated","DialogControlLastCreated","PlayerGroupAll",call(setter),call(make)]);
    const pure=new Map([["StringExternal",1],["StringToText",1],["Color",3],["ColorWithAlpha",4]]);
    const literal=n=>{
        if(tag(n)==="Identifier" && spell(n).startsWith("c_") && !shadowedConstants.has(spell(n))) {
            deps.add(spell(n));
            return true;
        }
        if(tag(n)==="CallExpression" && pure.get(call(n))===n.arguments.length) {
            deps.add(call(n));
            return n.arguments.every(literal);
        }
        return ["NumericLiteral","StringLiteral","TrueKeyword","FalseKeyword"].includes(tag(n));
    };
    if(!make.arguments.slice(1).every(literal) || [...deps].some(n=>defs.has(n)||hiddenCalls.has(n))) return;
    if(decl<body[end-1].end) output.push({chain,ordinal:"fixed-decoration",decl,stop:body[end-1].end,
        dependencies:[...deps].sort()});
}
