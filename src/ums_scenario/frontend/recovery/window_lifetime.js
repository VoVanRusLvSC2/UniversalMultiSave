// A window may be retired only when no other handle observes it. This
// proof concerns ownership; the constructor and clock are checked separately.
function umsOwnedWindows(text, requested) {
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
    const stack=[file];
    while(stack.length && candidates.size) {
        const n=stack.pop();
        sdk_utils.forEachChild(n,c=>{stack.push(c);});
        if(tag(n)==="CallExpression") {
            const fn=call(n);
            if(fn==="TimerWindowDestroyAll" || fn.startsWith("TimerWindow") && shadow.has(fn)) return "[]";
            if(fn===last) {
                const p=n.parent;
                if(!ownedCursor(n) || n.arguments.length) return "[]";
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
            if(call(use.right)===last) { entry.sites++;continue; }
            if(spell(use.right)==="c_timerWindowNone") { entry.clear++;continue; }
        }
        if(call(use)==="TimerWindowDestroy" && indexed &&
           !["Identifier","NumericLiteral"].includes(tag(ref.argumentExpression))) {
            candidates.delete(name); continue;
        }
        if(["TimerWindowShow","TimerWindowShowBorder","TimerWindowDestroy","TimerWindowVisible"].includes(call(use))
           && use.arguments[0]===ref) continue;
        candidates.delete(name);
    }
    return JSON.stringify([...candidates.values()].filter(e=>e.declared && e.sites===1 && e.clear<=1).map(e=>e.path));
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
