// A destroy followed by a fresh allocation of exactly the same column is
// an update. Prove dominance on the original AST, before identity wrappers
// are injected. Do not equate two dynamic indices or cross a suspension.
function umsColumnUpdates({tag,spell,call,defs,hiddenCalls,sdkUI,stockType,retirement}) {
    const reads=new Map(umsControlArguments);
    for(const id of ["PlayerGetPropertyInt","PlayerGetPropertyFixed"]) {
        if(umsFlowCalls.get(id)===2) reads.set(id,2);
    }
    const value=n=>umsControlValue(n,{tag,spell,call,defs,hiddenCalls,reads});
    const last=n=>call(n)==="DialogControlLastCreated" && sdkUI(n);
    const column=n=>tag(n)==="ElementAccessExpression" && tag(n.expression)==="Identifier" &&
        tag(n.argumentExpression)==="Identifier";
    const destroy=expr=>(!!retirement.hidden(expr) || call(expr)==="DialogControlDestroy" && expr.arguments.length===1 &&
        umsFlowCalls.get("DialogControlDestroy")===1 && !defs.has("DialogControlDestroy") &&
        !hiddenCalls.has("DialogControlDestroy")) && column(expr.arguments[0]);
    const allocation=n=>stockType(n) && n.arguments.every(value);
    function condition(n) {
        while(tag(n)==="ParenthesizedExpression") n=n.expression;
        return tag(n)==="BinaryExpression" && ["==","!=","<",">","<=",">="].includes(spell(n.operatorToken)) &&
            value(n.left) && value(n.right);
    }
    function replaced(assign,creator) {
        const lhs=assign.left;
        if(!column(lhs) || !last(assign.right) || !allocation(creator)) return false;
        const axis=spell(lhs.argumentExpression), root=spell(lhs.expression);
        let fn=assign;
        while(fn && tag(fn)!=="FunctionDeclaration") fn=fn.parent;
        if(!fn?.body) return false;
        const locals=[...fn.parameters,...fn.body.statements.filter(s=>tag(s)==="VariableDeclaration")];
        if(locals.some(d=>spell(d.name)===root) ||
           !locals.some(d=>spell(d.type)==="int" && spell(d.name)===axis && d.pos<creator.pos)) return false;
        // Interleaved updates to a different array may occupy either arm.
        // No write may change the cursor or the array being paired.
        let budget=96;
        function independent(stmt) {
            if(!stmt || --budget<0) return false;
            if(tag(stmt)==="Block") return stmt.statements.every(independent);
            if(tag(stmt)==="IfStatement") return condition(stmt.expression) &&
                independent(stmt.thenStatement) && (!stmt.elseStatement || independent(stmt.elseStatement));
            if(tag(stmt)!=="ExpressionStatement") return false;
            const expr=stmt.expression;
            if(destroy(expr)) return spell(expr.arguments[0].expression)!==root;
            if(call(expr)) return !!allocation(expr);
            return tag(expr)==="BinaryExpression" && spell(expr.operatorToken)==="=" &&
                column(expr.left) && spell(expr.left.expression)!==root &&
                (last(expr.right) || value(expr.right));
        }
        let stmt=creator.parent, body=stmt?.parent;
        if(tag(stmt)!=="ExpressionStatement" || tag(body)!=="Block" ||
            body.statements[body.statements.indexOf(stmt)+1]!==assign.parent) return false;
        while(tag(body)==="Block") {
            for(let i=body.statements.indexOf(stmt)-1;i>=0;i--) {
                const prior=body.statements[i];
                if(tag(prior)==="ExpressionStatement" && destroy(prior.expression) &&
                   spell(prior.expression.arguments[0])===spell(lhs)) return true;
                if(!independent(prior)) return false;
            }
            // Only a dominating destruction outside the conditional can
            // cover both arms. Never borrow a destroy in a sibling branch.
            stmt=body.parent;
            if(tag(stmt)!=="IfStatement" || !condition(stmt.expression) || --budget<0) break;
            body=stmt.parent;
        }
        return false;
    }
    return replaced;
}
