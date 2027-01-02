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
            if (key===umsStartupSymbols(file,tag,spell).entry) return !callers.has(key);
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
    const visibility="libNtve_gf_ShowHideLeaderboard";
    const allowed=new Set([visibility,"BoardSetName","BoardItemSetBackgroundColor","BoardDestroy","BoardItemSetSortValue","BoardItemSetText",
        "BoardItemSetIcon","BoardItemSetFontSize","BoardItemSetTextColor","BoardSetState",
        "BoardMinimizeSetState","BoardSort","BoardSetAnchor","BoardItemSetAlignment","BoardMinimizeSetColor","BoardSetColumnWidth"]);
    const slots=new Set(), rejected=new Set(), assigned=new Set(), calls=[], bindings=[];
    const pure=new Set(["Color","StringToText","StringExternal","IntToText","PlayerGroupSingle","PlayerGroupAll"]);
    let creator,fn;
    const creators=[], resets=[], shadows=new Set();
    for(const n of file.statements) {
        const name=spell(n.name);
        if(tag(n)==="FunctionDeclaration" && n.body) shadows.add(name);
        if(tag(n)==="FunctionDeclaration" && n.body && (pure.has(name)||name===visibility||name.startsWith("Board"))) return "[]";
        if(tag(n)==="VariableDeclaration" && spell(n.type)==="int" &&
            ["","0","c_boardNone"].includes(spell(n.initializer))) slots.add(name);
    }
    const queue=[file];
    while(queue.length) {
        const n=queue.pop(),p=n.parent;
        sdk_utils.forEachChild(n,c=>{queue.push(c);});
        if(call(n)) {
            const name=call(n);
            if(name==="BoardSetName" && (n.arguments.length!==3 ||
               n.arguments.slice(1).some(a=>tag(a)==="NullKeyword"))) return "[]";
            if(name==="BoardItemSetBackgroundColor" && n.arguments.length!==4) return "[]";
            if(name==="BoardCreate") {
                if(tag(p)!=="ExpressionStatement" || tag(p.parent?.parent)!=="FunctionDeclaration") return "[]";
                // Birth numbers can coincide in a new game. Only a fixed title and
                // color are safe to reuse without reading write-only properties.
                const [cols,rows,title,tint]=n.arguments;
                const count=call(rows)==="PlayerGroupCount" && rows.arguments.length===1 && tag(rows.arguments[0])==="Identifier" &&
                    !file.statements.some(x=>x.name && spell(x.name)==="PlayerGroupCount");
                if(n.arguments.length!==4 || !umsBoardColumns(n,{tag,spell}) || (!count && !["Identifier","NumericLiteral"].includes(tag(rows))) ||
                    !["StringToText","StringExternal"].includes(call(title)) || title.arguments.length!==1 ||
                    tag(title.arguments[0])!=="StringLiteral" || call(tint)!=="Color" ||
                    tint.arguments.length!==3 || tint.arguments.some(x=>tag(x)!=="NumericLiteral")) return "[]";
                creators.push(n); creator=n; fn=p.parent.parent;
            }
            if(name.startsWith("Board") && name!=="BoardCreate" && name!=="BoardLastCreated" && name!=="BoardShowAll" && !allowed.has(name)) return "[]";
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
            if(spell(p.operatorToken)==="=" && spell(p.right)==="c_boardNone" &&
                tag(p.parent)==="ExpressionStatement" && spell(p.parent.parent?.parent?.name)===umsStartupSymbols(file,tag,spell).globals) {
                resets.push(key); continue;
            }
            if(spell(p.operatorToken)==="=" && call(p.right)==="BoardLastCreated" &&
                tag(p.parent)==="ExpressionStatement") {assigned.add(key);bindings.push(p);continue;}
        }
        rejected.add(key);
    }
    if(creators.length>1) {
        return umsBoardCohort({file,creators,bindings,calls,rejected,resets,shadows,pure,tag,spell,call});
    }
    // One constructor, adjacent publication, no escaping cursor. Setters
    // need not be in the builder: their evaluated inputs are journaled.
    if(creator && bindings.length===1 && !calls.some(c=>call(c)==="BoardDestroy")) {
        const key=spell(bindings[0].left), list=fn.body.statements;
        const start=list.indexOf(creator.parent);
        const init=umsStartupSymbols(file,tag,spell);
        const roots=calls.filter(c=>call(c)===init.globals);
        const startup=!resets.includes(key) || (resets.filter(k=>k===key).length===1 && roots.length===1 &&
            tag(roots[0].parent)==="ExpressionStatement" && spell(roots[0].parent.parent?.parent?.name)===init.entry);
        const literalRows=tag(creator.arguments[1])==="NumericLiteral" || call(creator.arguments[1])==="PlayerGroupCount";
        const closed=calls.every(c=>{
            const name=call(c);
            if(name==="BoardShowAll")return c.arguments.length===2;
            if(name==="BoardLastCreated")return !c.arguments.length;
            if(!allowed.has(name))return true;
            const first=c.arguments[0];
            return (spell(first)===key || call(first)==="BoardLastCreated") &&
                (name!=="BoardSort" || (c.arguments.length===4 && tag(c.arguments[3])==="NumericLiteral"));
        });
        if(start>=0 && list[start+1]?.expression===bindings[0] && startup && literalRows && closed &&
            !rejected.has(key) && bindings[0].right.arguments.length===0) return JSON.stringify([key]);
    }
    if(creator && creator.arguments.slice(0,2).some(n=>tag(n)!=="NumericLiteral")) return "[]";
    if(calls.some(c=>call(c)==="BoardShowAll")) return "[]";
    for(const key of resets) rejected.add(key);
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

// A dynamic row count is safe when a distinct fixed column count
// identifies each constructor. Recover a local literal only if that local
// has no other reads or writes, including calls through references.
function umsBoardColumns(create,{tag,spell}) {
    const value=create.arguments[0];
    const valid=n=>tag(n)==="NumericLiteral" && /^[1-9][0-9]{0,8}$/.test(spell(n));
    if(valid(value)) return spell(value);
    if(tag(value)!=="Identifier") return null;
    const block=create.parent.parent, id=spell(value);
    let seed=null, decl=null;
    for(const stmt of block.statements) {
        if(stmt===create.parent) break;
        if(tag(stmt)==="VariableDeclaration" && spell(stmt.name)===id &&
           spell(stmt.type)==="int" && !stmt.initializer) decl=stmt.name;
        const expr=stmt.expression;
        if(decl && tag(stmt)==="ExpressionStatement" && tag(expr)==="BinaryExpression" &&
           spell(expr.left)===id && spell(expr.operatorToken)==="=" && valid(expr.right))
            seed=expr;
    }
    if(!seed || !umsEveryNode(block,n=>tag(n)!=="Identifier" || spell(n)!==id ||
        n===decl || n===seed.left || n===value)) return null;
    return spell(seed.right);
}

// A board cursor belongs to the uninterrupted prefix of one builder.
// Later callbacks may write cells only through their saved field.
function umsBoardCohort({file,creators,bindings,calls,rejected,resets,shadows,pure,tag,spell,call}) {
    const values=new Set([...pure,"PlayerStatus","PlayerHandle","PlayerGroupActive","PlayerGroupNextPlayer","PlayerName",
        "PlayerGetColorIndex","TextWithColor","libNtve_gf_ConvertPlayerColorToColor"]);
    const updates=new Set(["BoardSetName","BoardItemSetBackgroundColor","BoardItemSetText","BoardItemSetFontSize","BoardItemSetTextColor",
        "BoardItemSetIcon","BoardSetAnchor"]);
    const shapes=[], owners=new Set(), cursors=new Set();
    if(creators.length>128 || creators.length!==bindings.length ||
       [...values].some(n=>shadows.has(n))) return "[]";
    if(resets.length) {
        const init=calls.filter(n=>call(n)===umsStartupSymbols(file,tag,spell).globals);
        if(init.length!==1 || tag(init[0].parent)!=="ExpressionStatement" ||
           spell(init[0].parent.parent?.parent?.name)!==umsStartupSymbols(file,tag,spell).entry) return "[]";
    }
    const pending=new Set(bindings);
    for(const create of creators) {
        const list=create.parent.parent.statements;
        const start=list.indexOf(create.parent);
        let at=start+1;
        const anchor=list[at]?.expression;
        if(call(anchor)==="BoardSetAnchor" && call(anchor.arguments[0])==="BoardLastCreated" &&
           !anchor.arguments[0].arguments.length && anchor.arguments.length===4 &&
           anchor.arguments.slice(1).every(n=>["Identifier","NumericLiteral"].includes(tag(n)))) {
            cursors.add(anchor.arguments[0]);
            at++;
        }
        const binding=list[at]?.expression;
        if(!pending.delete(binding) || binding.right.arguments.length) return "[]";
        const key=spell(binding.left);
        if(owners.has(key) || rejected.has(key) || resets.filter(k=>k===key).length>1) return "[]";
        owners.add(key);
        cursors.add(binding.right);
        // Birth counters restart between games. A slot reused by a different
        // builder must differ in dimensions or have the same title.
        const cols=umsBoardColumns(create,{tag,spell});
        const rows=tag(create.arguments[1])==="Identifier" ? null : spell(create.arguments[1]);
        const title=spell(create.arguments[2]);
        if(!cols || (rows!==null && !/^[1-9][0-9]{0,8}$/.test(rows))) return "[]";
        if(shapes.some(([c,r,t])=>c===cols && (rows===null || r===null || r===rows) && t!==title))
            return "[]";
        shapes.push([cols,rows,title]);
        const show=list.slice(at+1).find(s=>call(s.expression)==="BoardShowAll" ||
            (call(s.expression)==="BoardMinimizeSetState" && call(s.expression.arguments[0])==="BoardLastCreated"));
        if(!show) return "[]";
        if(call(show.expression)==="BoardMinimizeSetState") {
            const [cursor,group,flag]=show.expression.arguments;
            if(show.expression.arguments.length!==3 || cursor.arguments.length ||
               call(group)!=="PlayerGroupAll" || group.arguments.length ||
               !["TrueKeyword","FalseKeyword"].includes(tag(flag))) return "[]";
            cursors.add(cursor);
        }
        const stack=list.slice(at+1,list.indexOf(show));
        while(stack.length) {
            const n=stack.pop();
            if(tag(n)==="ReturnStatement") return "[]";
            if(tag(n)==="CallExpression") {
                const name=call(n);
                if(name==="BoardLastCreated") {
                    if(!updates.has(call(n.parent)) || n.parent.arguments[0]!==n || n.arguments.length) return "[]";
                    cursors.add(n);
                } else if(!values.has(name) && !updates.has(name)) return "[]";
            }
            sdk_utils.forEachChild(n,c=>{stack.push(c);});
        }
    }
    for(const n of calls) {
        const name=call(n);
        if(!name.startsWith("Board") || name==="BoardCreate") continue;
        if(name==="BoardLastCreated" && cursors.has(n)) continue;
        const [arg,group]=n.arguments;
        if(name==="BoardShowAll" && n.arguments.length===2 && call(group)==="PlayerGroupAll" &&
           !group.arguments.length && ["TrueKeyword","FalseKeyword"].includes(tag(arg))) continue;
        if(name==="BoardMinimizeSetState" && cursors.has(arg)) continue;
        if(updates.has(name) && (owners.has(spell(arg)) || cursors.has(arg))) continue;
        return "[]";
    }
    return JSON.stringify([...owners]);
}

// A provider can retain its native time base if every reader of a timestamp
// observes only its age. Reject whole arrays, aliases and foreign writers.
function umsClockAges(library,map,requested) {
    const source=library+"\n"+map;
    const file=umsAnalysisFile("clock-ages.galaxy",source);
    if(file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return "[]";
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const text=n=>source.slice(n.pos,n.end).trim();
    const clocks=new Set(JSON.parse(requested)), slots=new Map();
    function elapsed(n) {
        if(tag(n)!=="CallExpression" || tag(n.expression)!=="Identifier" ||
           text(n.expression)!=="TimerGetElapsed" || n.arguments.length!==1) return null;
        const name=text(n.arguments[0]);
        return clocks.has(name)?name:null;
    }
    for(const n of file.statements) {
        if(tag(n)!=="VariableDeclaration" || n.pos>=library.length || n.initializer) continue;
        if(!/^fixed\s*\[[^\[\]]+\]$/.test(text(n.type))) continue;
        slots.set(text(n.name),{decl:n,read:0,write:0,clock:null});
    }
    if(!slots.size) return "[]";
    const stack=[file];
    while(stack.length) {
        const node=stack.pop();
        sdk_utils.forEachChild(node,c=>{stack.push(c);});
        if(tag(node)!=="Identifier") continue;
        const name=text(node);
        if(clocks.has(name) && tag(node.parent)==="CallExpression") {
            const call=node.parent, op=text(call.expression);
            if(node.pos>=library.length && !["TimerGetElapsed","TimerGetDuration","TimerGetRemaining","TimerIsPaused"].includes(op))
                clocks.delete(name);
            if(op==="TimerStart" && (tag(call.arguments[2])!=="FalseKeyword" ||
               tag(call.arguments[1])!=="NumericLiteral" || Number(text(call.arguments[1]))<=0))
                clocks.delete(name);
        }
        const entry=slots.get(name);
        if(!entry || entry.decl.name===node) continue;
        const cell=node.parent, op=cell.parent;
        if(node.pos>=library.length || tag(cell)!=="ElementAccessExpression" ||
           cell.expression!==node || tag(op)!=="BinaryExpression") {
            slots.delete(name);
            continue;
        }
        let clock=null;
        if(op.left===cell && text(op.operatorToken)==="=" && tag(op.parent)==="ExpressionStatement") {
            clock=elapsed(op.right);
            entry.write++;
        } else if(op.right===cell && text(op.operatorToken)==="-") {
            clock=elapsed(op.left);
            entry.read++;
        }
        if(!clock || (entry.clock && clock!==entry.clock)) slots.delete(name);
        else entry.clock=clock;
    }
    return JSON.stringify([...slots].filter(([,v])=>v.read && v.write && clocks.has(v.clock))
        .map(([name,v])=>[name,v.clock,v.read,v.write]));
}
