// Script-only maps move the original entry point into a private include.
// Resolve the two names together, before running ownership proofs. Never
// rename the source string here: all edit spans still refer to the AST.
const umsStartupNames=new WeakMap();
function umsStartupSymbols(file,tag,word) {
    const seen=umsStartupNames.get(file);
    if(seen) return seen;
    const standard={entry:"InitMap",globals:"InitGlobals"};
    umsStartupNames.set(file,standard);
    const entry="umsSourceInit", globals="umsSourceInitGlobals";
    let main=null,init=null;
    for(const node of file.statements) {
        if(tag(node)!=="FunctionDeclaration" || !node.name) continue;
        const id=word(node.name);
        if(id===standard.entry || id===standard.globals) return standard;
        if(!node.body || (id!==entry && id!==globals)) continue;
        if(!node.type || word(node.type)!=="void" || node.parameters.length) return standard;
        if(id===entry) {
            if(main) return standard;
            main=node;
        } else {
            if(init) return standard;
            init=node;
        }
    }
    if(!main || !init) return standard;
    // Exactly one unconditional invocation of the initializer. Neither a
    // helper with the same spelling nor a subsequent reset can qualify.
    let sites=0;
    const pending=[file];
    while(pending.length) {
        const node=pending.pop();
        if(tag(node)==="Identifier") {
            const id=word(node);
            if(id!==globals && id!==entry) continue;
            const prev=node.parent;
            if(tag(prev)==="FunctionDeclaration" && prev.name===node) continue;
            if(id===entry || tag(prev)!=="CallExpression" || prev.expression!==node ||
               prev.arguments.length || tag(prev.parent)!=="ExpressionStatement" ||
               prev.parent.parent!==main.body || ++sites!==1) return standard;
        } else if(tag(node)==="StringLiteral") {
            const value=word(node).slice(1,-1);
            if(value===entry || value===globals) return standard;
        } else sdk_utils.forEachChild(node,child=>{pending.push(child);});
    }
    if(sites!==1) return standard;
    const installed={entry,globals};
    umsStartupNames.set(file,installed);
    return installed;
}
