// A retained menu can hide its previous button before storing a new ID.
// Prove this from the helper body, never from a name or the map's identity.
function umsControlReplacements({tag,spell,call,sdkUI,defs,visibilityOnly,localIndices,stableArguments}) {
    const hides=new Set();
    for (const name of visibilityOnly) {
        const guard=defs.get(name).body.statements[0];
        const setter=guard.thenStatement.statements[0].expression;
        if (call(setter)==="DialogControlSetVisible" && sdkUI(setter) &&
            tag(setter.arguments[2])==="FalseKeyword") hides.add(name);
    }
    function hidden(expr) {
        if (!hides.has(call(expr)) || expr.arguments.length!==1) return null;
        const target=expr.arguments[0];
        return localIndices(target)?.length ? spell(target) : null;
    }
    function replacement(list,creator,lhs) {
        const index=list.indexOf(creator.parent);
        if (index<=0 || !sdkUI(creator) || !stableArguments(creator)) return false;
        // Only local cursor reads in the destination. A computed getter,
        // mutation, intervening branch or yield invalidates this pairing.
        const axes=localIndices(lhs);
        if (!axes?.length) return false;
        let fn=creator;
        while (fn && tag(fn)!=="FunctionDeclaration") fn=fn.parent;
        if (!fn?.body) return false;
        const locals=[...fn.parameters,...fn.body.statements.filter(s=>tag(s)==="VariableDeclaration")];
        if (!axes.every(id=>locals.some(v=>spell(v.type)==="int" && spell(v.name)===id))) return false;
        for (let i=index-1;i>=0;i--) {
            if (tag(list[i])!=="ExpressionStatement") return false;
            const target=hidden(list[i].expression);
            if (!target) return false;
            if (target===spell(lhs)) return true;
        }
        return false;
    }
    return {hidden,replacement};
}
