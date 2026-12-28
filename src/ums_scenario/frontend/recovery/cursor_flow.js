// Track one implicit DialogControlLastCreated value after publication.
// The analysis runs only on unresolved sites. An exit bit means the OLD
// cursor may still be observable there. A checked unconditional allocation
// removes that path. Nothing from this walk is a reconstruction recipe.
function umsCursorFlow(file,{controlParent,tag,spell,call,defs,hiddenCalls,stockType,sdkUI,localNames,shadowedConstants}) {
    const NEXT=1, RET=2, BREAK=4, AGAIN=8, BAD=16;
    // Keep diagnostics separate from the proof bits. Cache the original
    // failing callee so later fields report the same cause as the first.
    let failure=null;
    function rejected(node,reason) {
        if(failure) return;
        let fn=node;
        while(fn && tag(fn)!=="FunctionDeclaration") fn=fn.parent;
        failure={reason, owner:fn?spell(fn.name):"", operation:call(node)||tag(node)};
    }
    const calls=new Map([...umsControlArguments,...umsControlTail,...umsDialogNeutral,
        ...umsUnitCursorTail,...umsDispatchCursorTail,...umsDimensionReads,
        ...umsCursorIndependent,...umsGameplayCursor,...umsFlowCalls]);
    // Even calls already known to the older flow tables need the same
    // external shadow check as a newly reviewed cursor-independent native.
    const reviewed=new Map(umsCursorNatives);
    const swarm=file.statements.some(d=>tag(d)==="IncludeStatement" &&
        d.path?.value==="TriggerLibs/SwarmLib");
    const globals=new Map(), refs=new Map(), callbacks=new Map();
    const cache=new Map(), triggerArrays=new Map();
    const idOf=n=>tag(n)==="Identifier"?spell(n):null;
    for(const d of file.statements) {
        if(tag(d)==="VariableDeclaration" && !d.initializer && /^trigger(?:\s*\[\s*\d+\s*\])+$/.test(spell(d.type))) {
            const name=spell(d.name);
            triggerArrays.set(name,triggerArrays.has(name)?null:d);
        }
        if(tag(d)==="VariableDeclaration" && spell(d.type)==="trigger" &&
           (!d.initializer || spell(d.initializer)==="null")) {
            const name=spell(d.name);
            globals.set(name, globals.has(name) ? null : d);
        }
    }
    // Called by the existing ownership scan. This index needs no
    // extra whole-map traversal and is discarded with the syntax tree.
    function reference(n,name) {
        if(!defs.has(name) && !globals.has(name) && !triggerArrays.has(name)) return;
        if(!refs.has(name)) refs.set(name,[]);
        refs.get(name).push(n);
    }
    function literal(n,name) {
        if(defs.has(name)) callbacks.set(name,!callbacks.has(name) &&
            call(n.parent)==="TriggerCreate" && n.parent.arguments.length===1 &&
            !defs.has("TriggerCreate") && !hiddenCalls.has("TriggerCreate"));
    }
    // A by-value registry may retain the callback to toggle it later. It
    // must not expose the handle for execution, replacement or destruction.
    function toggleRegistry(site,node,ctx) {
        const name=call(site), fn=defs.get(name);
        if(!fn?.body || hiddenCalls.has(name) || fn.parameters.length!==1 ||
           site.arguments.length!==1 || site.arguments[0]!==node || spell(fn.parameters[0].type)!=="trigger" ||
           defs.has("TriggerEnable") || hiddenCalls.has("TriggerEnable")) return false;
        const param=spell(fn.parameters[0].name);
        const statements=fn.body.statements;
        const assign=statements.at(-1)?.expression;
        if(tag(assign)!=="BinaryExpression" || spell(assign.operatorToken)!=="=" ||
           idOf(assign.right)!==param || tag(assign.left)!=="ElementAccessExpression") return false;
        const array=idOf(assign.left.expression), decl=triggerArrays.get(array);
        if(!decl || localNames.has(array) || !umsEveryNode(fn.body,n=>
            tag(n)!=="Identifier" || spell(n)!==param || n===assign.right)) return false;
        let stored=false;
        for(const ref of refs.get(array)||[]) {
            if(ref===decl.name) continue;
            const cell=ref.parent, use=cell.parent;
            if(tag(cell)!=="ElementAccessExpression" || cell.expression!==ref) return false;
            if(cell===assign.left) { stored=true; continue; }
            if(tag(use)==="BinaryExpression" && use.left===cell && spell(use.right)==="null" &&
               ["==","!="].includes(spell(use.operatorToken))) continue;
            if(call(use)!=="TriggerEnable" || use.arguments.length!==2 || use.arguments[0]!==cell) return false;
        }
        if(!stored) return false;
        for(const dep of [name,array,"TriggerEnable"]) ctx.add(dep);
        return true;
    }
    // A direct publication into an enable-only grid cannot replace the
    // originating global. Check all axes and every consumer of the grid.
    const directGrids = new Map();
    function directToggle(assign, node, ctx) {
        if(tag(assign)!=="BinaryExpression" || assign.right!==node ||
           spell(assign.operatorToken)!=="=" || tag(assign.parent)!=="ExpressionStatement" ||
           defs.has("TriggerEnable") || hiddenCalls.has("TriggerEnable")) return false;
        let base=assign.left;
        while(tag(base)==="ElementAccessExpression") base=base.expression;
        const name=idOf(base), decl=triggerArrays.get(name);
        if(!decl || localNames.has(name)) return false;
        if(!directGrids.has(name)) {
            const rank=spell(decl.type).split("[").length-1;
            const valid=(refs.get(name)||[]).every(ref=>{
                if(ref===decl.name) return true;
                let cell=ref;
                for(let i=0;i<rank;i++) {
                    if(tag(cell.parent)!=="ElementAccessExpression" || cell.parent.expression!==cell) return false;
                    cell=cell.parent;
                }
                const use=cell.parent;
                if(tag(use)==="BinaryExpression" && use.left===cell) {
                    const op=spell(use.operatorToken);
                    if(op==="=" && tag(use.parent)==="ExpressionStatement") {
                        const writer=idOf(use.right);
                        return !!globals.get(writer) && !localNames.has(writer);
                    }
                    return (op==="==" || op==="!=") && spell(use.right)==="null";
                }
                return call(use)==="TriggerEnable" && use.arguments.length===2 && use.arguments[0]===cell;
            });
            directGrids.set(name,valid);
        }
        if(!directGrids.get(name) || !refs.get(name)?.includes(base)) return false;
        ctx.add(name);
        ctx.add("TriggerEnable");
        return true;
    }
    function target(id,ctx) {
        const d=globals.get(id);
        if(!d || localNames.has(id)) return null;
        let result=null, guard=null, assignment=null;
        const uses=[];
        for(const node of refs.get(id)||[]) {
            if(node===d.name) continue;
            const p=node.parent;
            if(tag(p)==="BinaryExpression" && spell(p.operatorToken)==="=" && p.left===node &&
               call(p.right)==="TriggerCreate" && p.right.arguments.length===1 && !result &&
               tag(p.right.arguments[0])==="StringLiteral") {
                if(tag(p.parent)!=="ExpressionStatement" || p.parent.expression!==p) return null;
                assignment=p.parent;
                result=spell(p.right.arguments[0]).slice(1,-1);
                continue;
            }
            if(tag(p)==="BinaryExpression" && spell(p.operatorToken)==="==" && !guard &&
               p.left===node && spell(p.right)==="null") {
                guard=p;
                while(tag(guard.parent)==="ParenthesizedExpression") guard=guard.parent;
                if(tag(guard.parent)!=="IfStatement" || guard.parent.expression!==guard) return null;
                guard=guard.parent;
                continue;
            }
            if(toggleRegistry(p,node,ctx) || directToggle(p,node,ctx)) continue;
            if(call(p)==="TriggerStop" && p.arguments.length===1 && p.arguments[0]===node &&
               reviewed.get("TriggerStop")===1 && !defs.has("TriggerStop") && !hiddenCalls.has("TriggerStop")) {
                ctx.add("TriggerStop");
                continue;
            }
            if(!["TriggerExecute","TriggerEnable"].includes(call(p)) || p.arguments[0]!==node ||
               defs.has(call(p)) || hiddenCalls.has(call(p)) || calls.get(call(p))!==p.arguments.length)
                return null;
            if(call(p)==="TriggerExecute") uses.push(p);
        }
        if(!assignment || !uses.length) return null;
        if(guard) {
            const stmts=guard.parent.statements;
            if(guard.elseStatement || guard.thenStatement.statements?.length!==1 ||
               guard.thenStatement.statements[0]!==assignment || !stmts ||
               uses.length!==1 || stmts[stmts.indexOf(guard)+1]?.expression!==uses[0]) return null;
        } else if(tag(assignment.parent.parent)!=="FunctionDeclaration") return null;
        return callbacks.get(result) ? result : null;
    }
    // A summary is context-independent. Check the actual arguments on
    // every invocation, and reject recursion while a proof is in progress.
    function summarize(name,nargs,ctx,depth) {
        const fn=defs.get(name);
        if(!fn?.body || hiddenCalls.has(name) || fn.parameters.length!==nargs || depth>32 ||
           calls.has(name) || reviewed.has(name) || umsCursorHelpers.has(name) || umsUIArities.has(name) || umsControlArities.has(name)) return BAD;
        let row=cache.get(name);
        if(!row) {
            cache.set(name,{exit:BAD,dependencies:[]});
            const symbols=new Set([name]);
            const prior=failure;
            failure=null;
            const exits=block(fn.body.statements,0,symbols,depth+1);
            row={exit:exits&(BAD|BREAK|AGAIN)?BAD:exits?NEXT:0,dependencies:[...symbols],failure};
            failure=prior;
            cache.set(name,row);
        }
        if(row.exit===BAD && !failure && row.failure) failure=row.failure;
        for(const symbol of row.dependencies) ctx.add(symbol);
        return row.exit;
    }
    function safe(root,ctx,depth) {
        if(!root) return true;
        return umsEveryNode(root,n=>{
            if(tag(n)!=="CallExpression") return true;
            const name=call(n);
            if(!name || hiddenCalls.has(name) || name==="DialogControlLastCreated" ||
               name==="TriggerExecute" || name==="Wait") return false;
            if(defs.has(name)) return summarize(name,n.arguments.length,ctx,depth)!==BAD;
            if(umsCursorHelpers.has(name)) {
                const [arity, dependencies]=umsCursorHelpers.get(name);
                if(arity!==n.arguments.length) return false;
                for(const dependency of dependencies) {
                    if(hiddenCalls.has(dependency) || defs.has(dependency)) return false;
                    ctx.add(dependency);
                }
                return true;
            }
            if(reviewed.has(name)) {
                if(reviewed.get(name)!==n.arguments.length) return false;
                ctx.add(name);
                return true;
            }
            if(name==="TriggerCreate" && tag(n.arguments[0])!=="StringLiteral") return false;
            // The lifetime proof depends on these being the native calls.
            // A sibling implementation could read the cursor itself.
            if (name==="DialogDestroy" || name==="RegionContainsPoint" ||
                name==="CinematicFade" || name.startsWith("TextTag")) ctx.add(name);
            return calls.get(name)===n.arguments.length || (sdkUI(n) &&
                /^(Dialog(Control)?(Set|Get|Is|Fade)|libNtve_gf_(Get|Set)DialogItem)/.test(name));
        });
    }
    function action(e,ctx,depth) {
        const name=call(e);
        if(!name) return safe(e,ctx,depth) ? NEXT : BAD;
        if(hiddenCalls.has(name) || !e.arguments.every(a=>safe(a,ctx,depth))) return BAD;
        // Imported actions are allowed only as statements. Never infer a
        // replacement cursor from another thread or replay its side effects.
        if(swarm && umsSwarmActions.has(name)) {
            const [arity, deps]=umsSwarmActions.get(name);
            if(e.arguments.length!==arity || deps.some(d=>defs.has(d) || hiddenCalls.has(d))) return BAD;
            for(const dep of deps) ctx.add(dep);
            return NEXT;
        }
        if(defs.has(name)) {
            // A standalone, unconditional typed factory replaces the cursor.
            // Never use this shortcut in a short-circuited argument or when
            // the caller supplies an unresolved control kind.
            if(!calls.has(name) && !reviewed.has(name) && !umsCursorHelpers.has(name)) {
                const chain=new Set(), factory=controlParent(e,chain);
                if(factory?.kind && umsUIConstants.has(factory.kind) && !shadowedConstants.has(factory.kind)) {
                    for(const dependency of chain) ctx.add(dependency);
                    ctx.add(factory.kind);
                    return 0;
                }
            }
            return summarize(name,e.arguments.length,ctx,depth);
        }
        // Only a standalone constructor can dominate a later read.
        // Include controls like progress bars which need a different
        // property codec but still own LastCreated after allocation.
        // A stock frame hookup and an allocation inside a panel take the
        // implicit cursor just like a dialog allocation. Dynamic layout paths
        // are not evidence of a resolved frame. Inspect arguments first.
        if (sdkUI(e) && (name==="DialogControlHookupStandard" || name==="DialogControlCreateInPanel")) {
            const hook=name==="DialogControlHookupStandard";
            const type=e.arguments[hook?0:1], kind=spell(type);
            const literal=tag(e.arguments[1])==="StringLiteral" && /^"[$a-zA-Z0-9_./-]+"$/.test(spell(e.arguments[1]));
            if (tag(type)!=="Identifier" || hiddenCalls.has(kind) || shadowedConstants.has(kind)) return BAD;
            ctx.add(name);
            ctx.add(kind);
            if (hook ? literal && ["c_triggerControlTypePanel","c_triggerControlTypeButton"].includes(kind)
                     : ["c_triggerControlTypeImage","c_triggerControlTypeLabel"].includes(kind)) return 0;
            return BAD;
        }
        if(stockType(e) || (name==="DialogControlCreate" && sdkUI(e) &&
           umsUIConstants.has(spell(e.arguments[1])) &&
           /^c_triggerControlType(ProgressBar|EditBox|ListBox|Pulldown|Panel)$/.test(spell(e.arguments[1])) &&
           !hiddenCalls.has(spell(e.arguments[1])))) return 0;
        if(name==="Wait" && calls.get(name)===e.arguments.length) {
            const clock=spell(e.arguments[1]);
            if(!["c_timeGame","c_timeReal"].includes(clock) || hiddenCalls.has(clock) ||
               shadowedConstants.has(clock)) return BAD;
            if(clock==="c_timeReal") ctx.add(clock);
            ctx.add(name);
            return NEXT;
        }
        if(name==="TriggerExecute" && calls.get(name)===e.arguments.length) {
            const id=idOf(e.arguments[0]), callback=target(id,ctx);
            if(!callback) { rejected(e,"unresolved-dispatch"); return BAD; }
            if(summarize(callback,2,ctx,depth)===BAD) return BAD;
            ctx.add(id);
            // The callback may not run. Its allocation can never be used
            // to justify a caller-side read, even for a blocking dispatch.
            return NEXT;
        }
        return safe(e,ctx,depth) ? NEXT : BAD;
    }
    function step(s,ctx,depth) {
        const bits=inspectStep(s,ctx,depth);
        if(bits&BAD) rejected(s.expression||s,"unproven-statement");
        return bits;
    }
    function inspectStep(s,ctx,depth) {
        if(depth>48) return BAD;
        switch(tag(s)) {
            case "EmptyStatement": return NEXT;
            case "Block": return block(s.statements,0,ctx,depth+1);
            case "ExpressionStatement": return action(s.expression,ctx,depth);
            case "VariableDeclaration": return safe(s.initializer,ctx,depth)?NEXT:BAD;
            case "ReturnStatement": return safe(s.expression,ctx,depth)?RET:BAD;
            case "ContinueStatement": return AGAIN;
            case "BreakStatement": return BREAK;
            case "IfStatement":
                if(!safe(s.expression,ctx,depth)) return BAD;
                return step(s.thenStatement,ctx,depth+1) |
                       (s.elseStatement ? step(s.elseStatement,ctx,depth+1) : NEXT);
            case "ForStatement": case "WhileStatement": {
                if(tag(s)==="WhileStatement" && !(s.expression || s.condition)) return BAD;
                if(!safe(s.initializer,ctx,depth) || !safe(s.condition||s.expression,ctx,depth)) return BAD;
                const body=step(s.statement,ctx,depth+1);
                if((body&(NEXT|AGAIN)) && !safe(s.incrementor,ctx,depth)) return BAD;
                // Any number of trips through a cursor-preserving back
                // edge gives the same input. Also retain zero iterations.
                return NEXT | (body&(BAD|RET));
            }
            default: return BAD;
        }
    }
    function block(list,start,ctx,depth) {
        let exits=NEXT;
        for(let i=start;i<list.length && (exits&NEXT) && !(exits&BAD);i++)
            exits=(exits&~NEXT) | step(list[i],ctx,depth);
        return exits;
    }
    // A helper returning with the old cursor must be safe at every call
    // site. A name exported as a function reference is deliberately opaque.
    function onward(scope,start,ctx,active,depth) {
        if(depth>32 || tag(scope)!=="Block" || start<0) return false;
        let exits=block(scope.statements,start,ctx,0);
        while(exits && !(exits&BAD)) {
            let outer=scope.parent;
            if(tag(outer)==="FunctionDeclaration") {
                const name=spell(outer.name);
                if(exits&(BREAK|AGAIN) || active.has(name) || defs.get(name)!==outer || hiddenCalls.has(name)) return false;
                const sites=refs.get(name)||[];
                ctx.add(name);
                if(callbacks.has(name)) return callbacks.get(name) && !sites.length;
                if(!sites.length) return false;
                active.add(name);
                for(const site of sites) {
                    const e=site.parent, stmt=e.parent, parent=stmt.parent;
                    if(call(e)!==name || e.expression!==site || e.arguments.length!==outer.parameters.length ||
                       tag(stmt)!=="ExpressionStatement" || tag(parent)!=="Block" ||
                       !onward(parent,parent.statements.indexOf(stmt)+1,ctx,active,depth+1)) return false;
                }
                active.delete(name);
                return true;
            }
            if(tag(outer)==="IfStatement") {
                while(tag(outer.parent)==="IfStatement" && outer.parent.elseStatement===outer) outer=outer.parent;
            } else if(["ForStatement","WhileStatement"].includes(tag(outer)) && outer.statement===scope) {
                if(exits&(AGAIN|NEXT)) {
                    if(!safe(outer.incrementor,ctx,0)) return false;
                    exits |= step(outer,ctx,0);
                }
                exits=(exits&(BAD|RET)) | ((exits&(NEXT|AGAIN|BREAK))?NEXT:0);
            } else return false;
            scope=outer.parent;
            if(tag(scope)!=="Block") return false;
            const pos=scope.statements.indexOf(outer);
            if(pos<0) return false;
            if(exits&NEXT) exits=(exits&~NEXT) | block(scope.statements,pos+1,ctx,0);
        }
        return !exits;
    }
    function triggerEntry(node,ctx,active) {
        while(node && tag(node)!=="FunctionDeclaration") node=node.parent;
        if(!node || active.size>=32) return false;
        const name=spell(node.name);
        if(active.has(name) || hiddenCalls.has(name) || defs.get(name)!==node) return false;
        ctx.add(name);
        const sites=refs.get(name)||[];
        if(callbacks.has(name)) return callbacks.get(name) && !sites.length;
        if(!sites.length) return false;
        active.add(name);
        for(const ref of sites) {
            const e=ref.parent;
            if(call(e)!==name || e.expression!==ref || e.arguments.length!==node.parameters.length ||
               tag(e.parent)!=="ExpressionStatement" || !triggerEntry(e.parent,ctx,active)) return false;
        }
        active.delete(name);
        return true;
    }
    // A branch that edits LastCreated must preserve the *same* cursor.
    // The usual flow summary also accepts replacements and is too weak here.
    function decorations(branch,keepsControlAxis,ctx) {
        const active=new Set(), proven=new Set();
        function predicate(node) {
            const name=call(node);
            if(!name || hiddenCalls.has(name) || active.has(name)) return false;
            const fn=defs.get(name);
            if(!fn) {
                if(!["PlayerHandle","PlayerStatus","PlayerType","PlayerRace","PlayerGetColorIndex"].includes(name) ||
                   calls.get(name)!==node.arguments.length) return false;
                ctx.add(name);
                return true;
            }
            if(!fn.body || active.size>=24 || calls.has(name) || umsUIArities.has(name) ||
               umsControlArities.has(name) || fn.parameters.length!==node.arguments.length) return false;
            if(proven.has(name)) return true;
            active.add(name);
            const ok=umsEveryNode(fn.body,n=>{
                switch(tag(n)) {
                    case "CallExpression": return predicate(n);
                    case "BinaryExpression":
                        return ["==","!=",">","<",">=","<=","&&","||","+","-","*"].includes(spell(n.operatorToken));
                    case "Block": case "IfStatement": case "ReturnStatement":
                    case "ParenthesizedExpression": case "PropertyAccessExpression":
                    case "ElementAccessExpression": case "NumericLiteral": case "StringLiteral":
                    case "TrueKeyword": case "FalseKeyword": case "Identifier": return true;
                    default: return tag(n.parent)==="BinaryExpression" && n.parent.operatorToken===n;
                }
            });
            active.delete(name);
            if(ok) { proven.add(name); ctx.add(name); }
            return ok;
        }
        const writes=umsDecoratesControl(branch,{tag,spell,call,defs,hiddenCalls,keepsControlAxis,predicate});
        return writes && writes.length &&
            writes.every(op=>op==="DialogControlSetEnabled" || op==="DialogControlSetVisible") ? writes : null;
    }
    function proof(list,start,ctx=new Set()) {
        failure=null;
        if(!list.length || start>list.length || defs.has("DialogControlLastCreated") || hiddenCalls.has("DialogControlLastCreated")) return null;
        const scope=list[Math.min(start,list.length-1)].parent;
        if(!onward(scope,start,ctx,new Set(),0)) return null;
        // A suspension must originate in an identifiable trigger. A
        // standalone builder cannot prove the identity of its resumed frame.
        if(ctx.delete("Wait") && !triggerEntry(scope,ctx,new Set())) return null;
        return [...ctx].sort();
    }
    return {reference,literal,proof,decorations,diagnostic:()=>failure};
}
