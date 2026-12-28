// A named region is stable only if no other lookup can lend it to a
// mutator. Require a closed owner grid and direct paired cursor writes.
function umsVisionGrid(source, catalog) {
    const file=new sdk_parser.Parser().parseFile("vision.galaxy",source);
    if(file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return "[]";
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const text=n=>source.slice(n.pos,n.end).trim();
    const call=n=>tag(n)==="CallExpression" && tag(n.expression)==="Identifier" ? text(n.expression) : "";
    const known=new Set(JSON.parse(catalog));
    const native=new Set(["RegionFromName","VisRevealerCreate","VisRevealerDestroy","VisRevealerLastCreated"]);
    const fields=new Set(), shadow=new Set(), refs=new Map(), actions=new Set();
    const published=new Set(), borrowed=new Set(), stack=[file];
    while(stack.length) {
        const n=stack.pop();
        sdk_utils.forEachChild(n,c=>{stack.push(c);});
        if(n.name && ["VariableDeclaration","Parameter","ParameterDeclaration","FunctionDeclaration"].includes(tag(n))) {
            const name=text(n.name);
            if(native.has(name)) return "[]";
            if(n.parent===file && tag(n)==="VariableDeclaration" && /^revealer\s*\[/.test(text(n.type)) && !n.initializer) {
                if(fields.has(name)) return "[]";
                fields.add(name);
            } else shadow.add(name);
        }
        if(tag(n)==="Identifier"){
            const name=text(n);
            if(native.has(name) && n.parent.expression!==n) return "[]";
            if(!refs.has(name)) refs.set(name,[]);
            refs.get(name).push(n);
        }
        if(call(n)==="RegionFromId") return "[]";
        if(call(n)==="RegionFromName"){
            if(n.arguments.length!==1 || tag(n.arguments[0])!=="StringLiteral") return "[]";
            const key=text(n.arguments[0]).slice(1,-1);
            if(key.includes("\\")) return "[]";
            if(call(n.parent)!=="VisRevealerCreate" || n.parent.arguments[1]!==n) borrowed.add(key.toLowerCase());
        }
        if(native.has(call(n)) && call(n)!=="RegionFromName") actions.add(n);
    }
    const result=[];
    function pure(n) {
        if(["Identifier","NumericLiteral"].includes(tag(n))) return true;
        return tag(n)==="ElementAccessExpression" && pure(n.expression) && pure(n.argumentExpression);
    }
    function assignment(e) {
        return tag(e)==="BinaryExpression" && text(e.operatorToken)==="=";
    }
    for(const field of fields) {
        if(shadow.has(field)) continue;
        const labels=[];
        for(const ref of refs.get(field)||[]) {
            if(ref.parent.name===ref) continue;
            let item=ref;
            while(tag(item.parent)==="ElementAccessExpression" && item.parent.expression===item) item=item.parent;
            if(item===ref || !pure(item)) return "[]";
            const e=item.parent, statement=e.parent, list=statement.parent?.statements;
            if(!list || tag(statement)!=="ExpressionStatement" || statement.expression!==e) return "[]";
            const at=list.indexOf(statement);
            if(call(e)==="VisRevealerDestroy" && e.arguments.length===1 && e.arguments[0]===item) {
                const reset=list[at+1]?.expression;
                if(tag(list[at+1])!=="ExpressionStatement" || !assignment(reset) ||
                   text(reset.left)!==text(item) || text(reset.right)!=="null") return "[]";
                published.add(e);
                continue;
            }
            if(!assignment(e) || e.left!==item) return "[]";
            if(text(e.right)==="null") continue;
            const make=list[at-1]?.expression;
            if(tag(list[at-1])!=="ExpressionStatement" || call(make)!=="VisRevealerCreate" ||
               make.arguments.length!==2 || !pure(make.arguments[0]) ||
               call(make.arguments[1])!=="RegionFromName" ||
               call(e.right)!=="VisRevealerLastCreated" || e.right.arguments.length) return "[]";
            const label=text(make.arguments[1].arguments[0]).slice(1,-1);
            if(!known.has(label) || borrowed.has(label.toLowerCase())) return "[]";
            labels.push(label);
            published.add(make);
            published.add(e.right);
        }
        if(labels.length) result.push([field,labels.sort()]);
    }
    if([...actions].some(n=>!published.has(n))) return "[]";
    return JSON.stringify(result);
}
