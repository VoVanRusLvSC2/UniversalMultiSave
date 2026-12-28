// Certify a field only when its sole observations are cursor writes and
// destruction. A stale handle is then observationally equivalent to null.
function umsVisionIds(source, spec) {
    const file=new sdk_parser.Parser().parseFile("vision.galaxy",source);
    if(file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return "[]";
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const text=n=>source.slice(n.pos,n.end).trim();
    const call=n=>tag(n)==="CallExpression" && tag(n.expression)==="Identifier" ? text(n.expression) : "";
    const names=new Set(["RegionFromId","VisRevealerCreate","VisRevealerLastCreated",
                         "VisRevealerDestroy","UnitGetOwner","EventUnit"]);
    const stack=[file], refs=new Map(), globals=new Set(), shadows=new Set();
    const members=new Map(), initializers=new Set();
    while(stack.length) {
        const n=stack.pop();
        sdk_utils.forEachChild(n,c=>{stack.push(c);});
        if(tag(n)==="PropertyDeclaration") {
            const member=text(n.name);
            if(n.initializer) initializers.add(member);
            if(/^revealer(?:\s*\[|$)/.test(text(n.type))) members.set(member,(members.get(member)||0)+1);
        }
        if(n.name && ["VariableDeclaration","Parameter","ParameterDeclaration","FunctionDeclaration"].includes(tag(n))){
            const key=text(n.name);
            if(names.has(key)) return "[]";
            if(n.parent===file && tag(n)==="VariableDeclaration" && !n.initializer && !globals.has(key))
                globals.add(key);
            else shadows.add(key);
        }
        if(tag(n)!=="Identifier") continue;
        const key=text(n);
        if(names.has(key) && n.parent.expression!==n) return "[]";
        if(/^Region(?:Set|Add|Remove|Attach|Detach|Offset|Move|FromName|Replace|Clear|Destroy)/.test(key)) return "[]";
        if(n.parent.name===n) continue;
        if(!refs.has(key)) refs.set(key,[]);
        refs.get(key).push(n);
    }
    function pure(n) {
        return ["NumericLiteral","Identifier"].includes(tag(n)) ||
            (call(n)==="UnitGetOwner" && n.arguments.length===1 &&
             call(n.arguments[0])==="EventUnit" && !n.arguments[0].arguments.length);
    }
    const result=[];
    fields: for(const path of JSON.parse(spec)) {
        const root=path.split(/[.\[]/)[0];
        if(!globals.has(root)||shadows.has(root)) continue;
        const sites=[];
        let observed=false;
        for(const ref of refs.get(root)||[]) {
            let item=ref, key=root, safe=true;
            while(item.parent.expression===item) {
                const p=item.parent;
                if(tag(p)==="ElementAccessExpression") {
                    key+="[]";
                    safe=safe&&pure(p.argumentExpression);
                } else if(tag(p)==="PropertyAccessExpression") key+="."+text(p.name);
                else break;
                item=p;
            }
            if(key!==path) {
                if(path.startsWith(key+".")||path.startsWith(key+"[")||
                   key.startsWith(path+".")||key.startsWith(path+"[")) continue fields;
                continue;
            }
            observed=true;
            const e=item.parent, stmt=e.parent, list=stmt.parent?.statements;
            if(!safe||!list||tag(stmt)!=="ExpressionStatement"||stmt.expression!==e) continue fields;
            if(call(e)==="VisRevealerDestroy"&&e.arguments.length===1&&e.arguments[0]===item) continue;
            if(tag(e)!=="BinaryExpression"||text(e.operatorToken)!=="="||e.left!==item) continue fields;
            if(text(e.right)==="null") continue;
            const prev=list[list.indexOf(stmt)-1], make=prev?.expression;
            if(tag(prev)!=="ExpressionStatement"||call(make)!=="VisRevealerCreate"||
               make.arguments.length!==2||!pure(make.arguments[0])||
               call(e.right)!=="VisRevealerLastCreated"||e.right.arguments.length) continue fields;
            const region=make.arguments[1];
            if(call(region)!=="RegionFromId"||region.arguments.length!==1||
               !/^[1-9][0-9]*$/.test(text(region.arguments[0]))) continue fields;
            sites.push(Number(text(region.arguments[0])));
        }
        // For a direct struct member the root is uninitialized and every
        // access was to a sibling. A whole-record escape rejected it above.
        const parts=path.replaceAll("[]","").split(".");
        if(!observed && parts.length===2 && members.get(parts[1])===1 && !initializers.has(parts[1]))
            result.push([path,[]]);
        if(new Set(sites).size===1) result.push([path,sites]);
    }
    return JSON.stringify(result);
}
