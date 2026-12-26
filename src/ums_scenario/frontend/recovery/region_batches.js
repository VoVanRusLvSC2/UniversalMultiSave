// A region may be shared by multiple subscribers. Keep constructor,
// union and subscription order together, including enter/leave polarity.
// This is an inventory of a block, not a proof of lifetime or isolation.
function umsRegionBatches(source, sealed=false) {
    const file=umsAnalysisFile("MapScript.galaxy",source);
    if(file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return "[]";
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const text=n=>n ? source.slice(n.pos,n.end).trim() : "";
    const call=n=>tag(n)==="CallExpression" ? text(n.expression) : "";
    const unwrap=n=>tag(n)==="ParenthesizedExpression" ? unwrap(n.expression) : n;
    const field=n=>tag(n)==="Identifier" ||
        (tag(n)==="PropertyAccessExpression" && field(n.expression));
    const literal=n=>tag(n)==="NumericLiteral" ||
        (tag(n)==="PrefixUnaryExpression" && text(n.operator)==="-" && tag(n.operand)==="NumericLiteral");
    function shape(n) {
        const a=n?.arguments;
        if(call(n)==="RegionRect" && a.length===4 && a.every(literal)) return ["rect",...a.map(text)];
        if(call(n)==="RegionCircle" && a.length===2 && call(a[0])==="Point" &&
           a[0].arguments.length===2 && a[0].arguments.every(literal) && literal(a[1]))
            return ["circle",...a[0].arguments.map(text),text(a[1])];
    }
    function batch(n) {
        const test=unwrap(n.expression);
        if(n.elseStatement || tag(n.thenStatement)!=="Block" || tag(test)!=="BinaryExpression" ||
           text(test.operatorToken)!=="==" || !field(test.left) || tag(test.right)!=="TrueKeyword") return;
        const guard=text(test.left), ops=[], made=new Set(), listeners=new Set();
        for(const stmt of n.thenStatement.statements) {
            if(tag(stmt)!=="ExpressionStatement") return;
            const x=stmt.expression, a=x.arguments;
            if(tag(x)==="BinaryExpression" && text(x.operatorToken)==="=" && field(x.left)) {
                const key=text(x.left);
                if((!ops.length || stmt===n.thenStatement.statements.at(-1)) && key===guard && tag(x.right)==="FalseKeyword") {
                    ops.push(["clear",key]);
                    continue;
                }
                const recipe=shape(x.right);
                if(!recipe || made.has(key) || key===guard) return;
                made.add(key);
                ops.push(["create",key,...recipe]);
            } else if(call(x)==="RegionAddRegion" && a.length===2 && made.has(text(a[0])) && shape(a[1])) {
                ops.push(["union",text(a[0]),...shape(a[1])]);
            } else if(call(x)==="TriggerAddEventUnitRegion" && a.length===4 &&
                    tag(a[0])==="Identifier" && tag(a[1])==="NullKeyword" && made.has(text(a[2])) &&
                    ["FalseKeyword","TrueKeyword"].includes(tag(a[3]))) {
                listeners.add(text(a[2]));
                ops.push(["bind",text(a[2]),text(a[0]),text(a[3])]);
            } else return;
        }
        if(listeners.size && made.size===listeners.size && ops.filter(op=>op[0]==="clear").length===1) return ops;
    }
    function isolated(branch,ops) {
        const fields=new Set(ops.map(o=>o[1])), guard=ops.find(o=>o[0]==="clear")[1];
        const base=guard.split(".")[0];
        if([...fields].some(k=>!k.startsWith(base+".") || k.split(".").length!==2)) return false;
        const stack=[file];
        let init=0, declarations=0;
        while(stack.length) {
            const node=stack.pop();
            if(node===branch) continue;
            sdk_utils.forEachChild(node,c=>{stack.push(c);});
            if(tag(node)!=="Identifier" || text(node)!==base) continue;
            const member=node.parent, use=member.parent;
            if(tag(member)==="VariableDeclaration" && member.name===node && use===file && !member.initializer) {
                declarations++;
                continue;
            }
            if(tag(member)!=="PropertyAccessExpression" || member.expression!==node) return false;
            const key=text(member);
            if(!fields.has(key)) continue;
            if(key===guard) {
                if(tag(use)!=="BinaryExpression" || use.left!==member || text(use.operatorToken)!=="=" ||
                   tag(use.right)!=="TrueKeyword" || tag(use.parent)!=="ExpressionStatement" ||
                   tag(use.parent.parent?.parent)!=="FunctionDeclaration" ||
                   !["InitGlobals","umsSourceInitGlobals"].includes(text(use.parent.parent.parent.name))) return false;
                init++;
                continue;
            }
            if(call(use)==="RegionContainsPoint" && use.arguments[0]===member) continue;
            if(tag(use)==="BinaryExpression" && ["==","!="].includes(text(use.operatorToken)) &&
               call(use.left===member?use.right:use.left)==="EventUnitRegion") continue;
            return false;
        }
        return init===1 && declarations===1;
    }
    const result=[];
    for(const fn of file.statements) {
        if(tag(fn)!=="FunctionDeclaration" || !fn.body) continue;
        for(const n of fn.body.statements) {
            if(tag(n)!=="IfStatement") continue;
            const ops=batch(n);
            if(sealed && ops && isolated(n,ops)) {
                result.push([text(fn.name),source.slice(0,n.expression.pos).split("\n").length,ops,
                    source.slice(0,n.thenStatement.pos)+"{}"+source.slice(n.thenStatement.end)]);
            } else if(!sealed && ops) result.push([text(fn.name),source.slice(0,n.expression.pos).split("\n").length,ops]);
        }
    }
    return JSON.stringify(result);
}
