// Single-shot dispatch through a branch can preserve at-most-once creation.
// Every node still needs an independent permanent-registration certificate.
function umsStartupEdges(file,tag,spell,local) {
    const handles=new Set(), callbacks=new Set(), owners=new Map(), unsafe=new Set();
    const incoming=new Map(), referenced=new Set(), literals=new Map();
    for(const stmt of file.statements) {
        if(tag(stmt)==="VariableDeclaration" && spell(stmt.type)==="trigger" && !stmt.initializer)
            handles.add(spell(stmt.name));
        if(tag(stmt)==="FunctionDeclaration" && stmt.body) callbacks.add(spell(stmt.name));
    }
    const api=(node,name,n)=>tag(node)==="CallExpression" && tag(node.expression)==="Identifier" &&
        spell(node.expression)===name && node.arguments.length===n && !local.has(name);
    const stack=[file];
    while(stack.length) {
        const node=stack.pop();
        sdk_utils.forEachChild(node,c=>{stack.push(c);});
        if(tag(node)==="StringLiteral") {
            const text=spell(node).slice(1,-1);
            if(callbacks.has(text)) literals.set(text,(literals.get(text)||0)+1);
        }
        if(tag(node)!=="Identifier") continue;
        const id=spell(node), p=node.parent;
        if(callbacks.has(id) && !(tag(p)==="FunctionDeclaration" && p.name===node)) referenced.add(id);
        if(!handles.has(id)) continue;
        if(tag(p)==="VariableDeclaration" && p.name===node && p.parent===file) continue;
        if(tag(p)==="BinaryExpression" && p.left===node && spell(p.operatorToken)==="=" &&
           api(p.right,"TriggerCreate",1) && tag(p.right.arguments[0])==="StringLiteral" && !owners.has(id)) {
            owners.set(id,spell(p.right.arguments[0]).slice(1,-1));
            continue;
        }
        if(tag(p)==="CallExpression" && p.arguments[0]===node) {
            if(api(p,"TriggerAddEventMapInit",1) || api(p,"TriggerEnable",2)) continue;
            if(api(p,"TriggerExecute",3) && tag(p.parent)==="ExpressionStatement" && !incoming.has(id)) {
                let scope=p.parent.parent;
                while(tag(scope)==="Block" || tag(scope)==="IfStatement") scope=scope.parent;
                if(tag(scope)==="FunctionDeclaration") {
                    incoming.set(id,spell(scope.name));
                    continue;
                }
            }
        }
        unsafe.add(id);
    }
    const edges=[];
    for(const [handle,fn] of owners)
        if(!unsafe.has(handle) && callbacks.has(fn) && !referenced.has(fn) && literals.get(fn)===1)
            edges.push([handle,fn,incoming.get(handle)||""]);
    return edges;
}
