// Trace DialogLastCreated through a direct void helper. A function reference,
// competing call site or unknown operation invalidates the borrowed cursor.
function umsCallerDialog(file,{tag,spell,call,defs,hiddenCalls,keepsDialog,ownerOf}) {
    const sites=new Map(), unsafe=new Set(), candidates=new Set();
    for(const [name,fn] of defs) {
        if(fn && spell(fn.type)==="void" && !fn.parameters.length && !hiddenCalls.has(name) &&
           name!=="InitMap") candidates.add(name);
    }
    const todo=[file];
    while(todo.length) {
        const node=todo.pop();
        sdk_utils.forEachChild(node,c=>{todo.push(c);});
        if(tag(node)==="StringLiteral") unsafe.add(spell(node).slice(1,-1));
        if(tag(node)!=="Identifier") continue;
        const id=spell(node), p=node.parent;
        if(!candidates.has(id) || (tag(p)==="FunctionDeclaration" && p.name===node)) continue;
        if(sites.has(id) || tag(p)!=="CallExpression" || p.expression!==node ||
           p.arguments.length || tag(p.parent)!=="ExpressionStatement" ||
           tag(p.parent.parent)!=="Block" || tag(p.parent.parent.parent)!=="FunctionDeclaration") {
            unsafe.add(id);
            continue;
        }
        sites.set(id,p.parent);
    }
    function owner(list,index) {
        const fn=list[index].parent.parent;
        if(tag(fn)!=="FunctionDeclaration" || defs.get(spell(fn.name))!==fn) return null;
        const name=spell(fn.name), invoke=sites.get(name);
        if(!invoke || unsafe.has(name) || invoke.parent.parent===fn ||
           !list.slice(0,index).every(n=>keepsDialog(n,true))) return null;
        const caller=invoke.parent.statements;
        const parent=ownerOf(caller,caller.indexOf(invoke));
        return parent.startsWith("#")?[parent,name]:null;
    }
    function closes(fn,proof) {
        const seen=new Set(),tail=[];
        while(fn && tag(fn)==="FunctionDeclaration" && !seen.has(fn)) {
            seen.add(fn);
            const name=spell(fn.name), invoke=sites.get(name);
            if(!invoke || unsafe.has(name) || defs.get(name)!==fn) break;
            const list=invoke.parent.statements;
            tail.push(...list.slice(list.indexOf(invoke)+1));
            fn=invoke.parent.parent;
        }
        return proof(tail);
    }
    return {owner,closes};
}
