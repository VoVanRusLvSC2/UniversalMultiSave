// A window may be retired only when no other handle observes it. This
// proof concerns ownership; the constructor and clock are checked separately.
function umsOwnedWindows(text, requested, external="[]") {
    const file=umsAnalysisFile("owned-windows.galaxy",text);
    if(file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return "[]";
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>n ? text.slice(n.pos,n.end).trim() : "";
    const call=n=>tag(n)==="CallExpression" ? spell(n.expression) : "";
    const shadow=new Set(file.statements.filter(n=>tag(n)==="FunctionDeclaration" && n.body).map(n=>spell(n.name)));
    const candidates=new Map();
    for(const path of JSON.parse(requested)) {
        const name=path.replace(/\[\]$/,"");
        if(!/^[a-zA-Z_]\w*$/.test(name)) continue;
        candidates.set(name,{path,sites:0,declared:false,clear:0});
    }
    const last="TimerWindowLastCreated";
    const claimed=new Set();
    // Only an unreferenced void helper can be isolated. Neither an entry
    // point, a string callback nor a function passed by reference qualifies.
    const referenced=new Set(JSON.parse(external));
    let dynamic=false;
    const pending=[file];
    while(pending.length) {
        const n=pending.pop();
        sdk_utils.forEachChild(n,c=>{pending.push(c);});
        if(["VariableDeclaration","Parameter","ParameterDeclaration"].includes(tag(n)) &&
           /^c_(anchor|timerWindowStyle)/.test(spell(n.name))) shadow.add(spell(n.name));
        if(tag(n)==="Identifier" && !(tag(n.parent)==="FunctionDeclaration" && n.parent.name===n))
            referenced.add(spell(n));
        if(tag(n)==="StringLiteral") referenced.add(spell(n).slice(1,-1));
        if(call(n)==="TriggerCreate" && tag(n.arguments[0])!=="StringLiteral") dynamic=true;
    }
    function isolatedRelease(node) {
        if(dynamic || call(node.parent)!=="TimerWindowDestroy" ||
           node.parent.arguments.length!==1 || tag(node.parent.parent)!=="ExpressionStatement") return false;
        let fn=node;
        while(fn && tag(fn)!=="FunctionDeclaration") fn=fn.parent;
        if(!fn || spell(fn.type)!=="void" || fn.parameters.length ||
           !spell(fn.name).startsWith("gf_") || referenced.has(spell(fn.name))) return false;
        // Never certify fields created in the helper itself.
        for(const [key] of candidates) {
            if(text.slice(fn.pos,fn.end).includes(key)) candidates.delete(key);
        }
        return true;
    }
    function layout(n) {
        const name=call(n);
        if(!["TimerWindowSetStyle","TimerWindowSetAnchor"].includes(name) || shadow.has(name) ||
           call(n.arguments[0])!==last || n.arguments[0].arguments.length) return false;
        const args=n.arguments;
        if(shadow.has(spell(args[1]))) return false;
        if(name==="TimerWindowSetStyle") return args.length===3 &&
            tag(args[1])==="Identifier" && /^c_timerWindowStyle\w+$/.test(spell(args[1])) &&
            ["TrueKeyword","FalseKeyword"].includes(tag(args[2]));
        return args.length===4 && tag(args[1])==="Identifier" && /^c_anchor\w+$/.test(spell(args[1])) &&
            args.slice(2).every(a=>/^-?\d+$/.test(spell(a)));
    }
    // Only the contiguous layout captured by the constructor template
    // may use the implicit ID. Later mutations require a separate journal.
    function pairedLayout(node) {
        if(!layout(node)) return false;
        const stmt=node.parent, list=stmt?.parent?.statements;
        if(!list || tag(stmt)!=="ExpressionStatement") return false;
        const index=list.indexOf(stmt)-(call(node)==="TimerWindowSetStyle" ? 1 : 3);
        if(index<0) return false;
        const make=list[index]?.expression, style=list[index+1]?.expression,
            bind=list[index+2]?.expression, anchor=list[index+3]?.expression;
        return call(make)==="TimerWindowCreate" && call(make.arguments[0])==="TimerLastStarted" &&
            call(style)==="TimerWindowSetStyle" && layout(style) &&
            tag(bind)==="BinaryExpression" && spell(bind.operatorToken)==="=" && call(bind.right)===last &&
            call(anchor)==="TimerWindowSetAnchor" && layout(anchor);
    }
    function ownedCursor(node) {
        let stmt=node.parent?.parent;
        if(tag(stmt)!=="ExpressionStatement") return false;
        // A visibility call may be the first statement of a conditional.
        // Ascend only across pure tests; never move an assignment across it.
        while(tag(node.parent)==="CallExpression" && stmt.parent?.statements?.[0]===stmt &&
              tag(stmt.parent.parent)==="IfStatement") {
            const branch=stmt.parent.parent;
            if(!umsEveryNode(branch.expression,n=>!["CallExpression","PostfixUnaryExpression",
                "PrefixUnaryExpression"].includes(tag(n)) && (tag(n)!=="BinaryExpression" ||
                ["==","!=","<",">","<=",">=","&&","||"].includes(spell(n.operatorToken))))) return false;
            stmt=branch;
        }
        const list=stmt.parent.statements;
        for(let i=(list?.indexOf(stmt)??0)-1;i>=0;i--) {
            const expr=list[i].expression,fn=call(expr);
            if(fn==="TimerWindowCreate") {
                if(tag(node.parent)==="BinaryExpression") {
                    if(claimed.has(expr)) return false;
                    claimed.add(expr);
                }
                return true;
            }
            if(pairedLayout(expr)) continue;
            if(fn==="TimerWindowShow" || fn==="TimerWindowShowBorder") {
                if(call(expr.arguments[0])!==last || expr.arguments.slice(1).some(arg=>!["TrueKeyword","FalseKeyword"].includes(tag(arg)) &&
                    !(call(arg)==="PlayerGroupAll" && !arg.arguments.length && !shadow.has("PlayerGroupAll")))) return false;
                continue;
            }
            if(tag(expr)==="BinaryExpression" && spell(expr.operatorToken)==="=" && call(expr.right)===last) continue;
            break;
        }
        return false;
    }
    // Only literal presentation flags and one stable startup timer may
    // use the checked path. Resolve LastStarted at its exact statement.
    function fixedClock(write) {
        const stmt=write.parent, list=stmt.parent.statements;
        let i=list?.indexOf(stmt)??-1;
        if(i>1 && pairedLayout(list[i-1].expression) && call(list[i-1].expression)==="TimerWindowSetStyle") i--;
        if(i<1 || shadow.has("StringExternal")) return "";
        const create=list[i-1].expression;
        if(call(create)!=="TimerWindowCreate" || create.arguments.length!==4) return "";
        const [ref,title,...flags]=create.arguments;
        if(call(title)!=="StringExternal" || title.arguments.length!==1 ||
           tag(title.arguments[0])!=="StringLiteral" ||
           !flags.every(n=>["TrueKeyword","FalseKeyword"].includes(tag(n)))) return "";
        let clock=ref;
        if(call(ref)==="TimerLastStarted") {
            if(i<2 || ref.arguments.length || shadow.has("TimerLastStarted") || shadow.has("TimerStart")) return "";
            const start=list[i-2].expression;
            if(call(start)!=="TimerStart" || start.arguments.length!==4) return "";
            clock=start.arguments[0];
        }
        if(tag(write.left)==="Identifier") return tag(clock)==="Identifier"?spell(clock):"";
        if(tag(clock)!=="ElementAccessExpression" || tag(clock.expression)!=="Identifier" ||
           spell(clock.argumentExpression)!==spell(write.left.argumentExpression)) return "";
        return spell(clock.expression)+"[i0]";
    }
    const stack=[file];
    while(stack.length && candidates.size) {
        const n=stack.pop();
        sdk_utils.forEachChild(n,c=>{stack.push(c);});
        if(tag(n)==="CallExpression") {
            const fn=call(n);
            if(fn==="TimerWindowDestroyAll" || fn.startsWith("TimerWindow") && shadow.has(fn)) return "[]";
            if(fn===last) {
                const p=n.parent;
                if(!n.arguments.length && isolatedRelease(n)) continue;
                if(!ownedCursor(n) || n.arguments.length) return "[]";
                if(pairedLayout(p)) continue;
                if(call(p)==="TimerWindowShow" || call(p)==="TimerWindowShowBorder") {
                    if(p.arguments[0]!==n) return "[]";
                } else if(tag(p)!=="BinaryExpression" || p.right!==n || spell(p.operatorToken)!=="=") return "[]";
            }
        }
        if(tag(n)!=="Identifier") continue;
        const name=spell(n), entry=candidates.get(name);
        if(!entry) continue;
        const indexed=entry.path!==name, ref=indexed?n.parent:n;
        if(tag(n.parent)==="VariableDeclaration" && n.parent.name===n && n.parent.parent===file &&
           !n.parent.initializer && !entry.declared && (indexed ? tag(n.parent.type)==="ArrayType" :
           spell(n.parent.type)==="int")) { entry.declared=true; continue; }
        if(indexed && (tag(ref)!=="ElementAccessExpression" || ref.expression!==n)) {
            candidates.delete(name); continue;
        }
        if(indexed) {
            const index=ref.argumentExpression;
            const event=call(index);
            if(!["Identifier","NumericLiteral"].includes(tag(index)) &&
               !(!shadow.has(event) && ((event==="EventPlayer" && !index.arguments.length) ||
                   (event==="EventPlayerEffectUsedUnitOwner" && index.arguments.length===1 &&
                    tag(index.arguments[0])==="Identifier")))) {
                candidates.delete(name); continue;
            }
        }
        const use=ref.parent;
        if(tag(use)==="BinaryExpression" && use.left===ref && spell(use.operatorToken)==="=" &&
           tag(use.parent)==="ExpressionStatement") {
            if(call(use.right)===last) { entry.sites++;entry.clock=fixedClock(use);continue; }
            if(spell(use.right)==="c_timerWindowNone") {
                let fn=use.parent;
                while(fn && tag(fn)!=="FunctionDeclaration") fn=fn.parent;
                if(spell(fn?.name)!=="InitGlobals") entry.uncertain=true;
                entry.clear++;continue;
            }
        }
        if(call(use)==="TimerWindowShowBorder") entry.uncertain=true;
        if(call(use)==="TimerWindowDestroy" && indexed &&
           !["Identifier","NumericLiteral"].includes(tag(ref.argumentExpression))) {
            candidates.delete(name); continue;
        }
        if(["TimerWindowShow","TimerWindowShowBorder","TimerWindowDestroy","TimerWindowVisible"].includes(call(use))
           && use.arguments[0]===ref) continue;
        candidates.delete(name);
    }
    return JSON.stringify([...candidates.values()].filter(e=>e.declared && e.sites===1 && e.clear<=1).map(e=>[e.path,e.uncertain?"":e.clock]));
}
// Action rewriting does not visit every helper or resumed callback. Close
// direct releases on the final game script as well. Never re-evaluate a call
// or a mutable expression to compute the address of a slot.
function umsWindowRetirements(text,requested) {
    const file=umsAnalysisFile("release-window.galaxy",text);
    if(file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return null;
    const paths=new Set(JSON.parse(requested)), result=[], stack=[file];
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>n ? text.slice(n.pos,n.end).trim() : "";
    while(stack.length) {
        const node=stack.pop();
        sdk_utils.forEachChild(node,c=>{stack.push(c);});
        if(tag(node)!=="CallExpression" || spell(node.expression)!=="TimerWindowDestroy") continue;
        const ref=node.arguments[0], indexed=tag(ref)==="ElementAccessExpression";
        const base=indexed?ref.expression:ref;
        if(tag(base)!=="Identifier" || !paths.has(spell(base)+(indexed?"[]":""))) continue;
        const stmt=node.parent;
        if(tag(stmt)!=="ExpressionStatement" || stmt.expression!==node ||
           node.arguments.length!==1 || indexed && !["Identifier","NumericLiteral"].includes(tag(ref.argumentExpression)))
            return null;
        const list=stmt.parent.statements;
        const next=list?.[list.indexOf(stmt)+1]?.expression;
        if(tag(next)==="BinaryExpression" && spell(next.operatorToken)==="=" &&
           spell(next.left)===spell(ref) && spell(next.right)==="0") continue;
        result.push([node.expression.pos,stmt.end,spell(ref)]);
    }
    return JSON.stringify(result);
}
