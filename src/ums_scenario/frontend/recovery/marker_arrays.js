// A set of literal cells is closed only when there are no other accesses
// through the array, the containing record, or the implicit ping cursor.
function umsStaticMarkers(file,recipes,unsafe,{tag,spell,call}) {
    const families=new Map(), reserved=new Set(["PingCreate","PlayerGroupAll","PingLastCreated",
        "PingSetTooltip","PingDestroy","PingDestroyAll","libVCMI_gf_CreateObjectivePing","c_invalidPingId"]);
    for(const field of recipes.keys()) {
        const match=/^(\w+)(?:\.(\w+))?\[\d+\]$/.exec(field);
        if(!match) continue;
        const key=field.slice(0,field.lastIndexOf("["));
        if(!families.has(key)) families.set(key,{root:match[1],member:match[2],cells:new Set()});
        families.get(key).cells.add(field);
    }
    if(!families.size) return [];
    const refs=new Map(), stack=[file];
    while(stack.length) {
        const n=stack.pop();
        sdk_utils.forEachChild(n,c=>{stack.push(c);});
        if(n.name && reserved.has(spell(n.name)) && tag(n)!=="PropertyAccessExpression") return [];
        if(call(n)==="PingDestroyAll") return [];
        if(call(n)==="PingLastCreated") {
            const p=n.parent;
            if(n.arguments.length) return [];
            if(tag(p)==="BinaryExpression" && p.right===n && recipes.has(spell(p.left)) &&
               recipes.get(spell(p.left))[1]===p.pos) continue;
            if(call(p)==="PingSetTooltip" && p.arguments[0]===n && p.arguments.length===2 &&
               tag(p.parent)==="ExpressionStatement" && call(p.arguments[1])==="StringExternal" &&
               p.arguments[1].arguments.length===1 && tag(p.arguments[1].arguments[0])==="StringLiteral") continue;
            return [];
        }
        if(tag(n)==="Identifier") {
            const name=spell(n);
            if(!refs.has(name)) refs.set(name,[]);
            refs.get(name).push(n);
        }
    }
    function closed({root,member,cells}) {
        let declared=false;
        for(const ref of refs.get(root)||[]) {
            let at=ref.parent;
            if(tag(at)==="VariableDeclaration" && at.parent===file && at.name===ref &&
               !at.initializer && !declared) {declared=true;continue;}
            if(member) {
                if(tag(at)!=="PropertyAccessExpression" || at.expression!==ref) return false;
                if(spell(at.name)!==member) continue;
                at=at.parent;
            }
            if(tag(at)!=="ElementAccessExpression" || at.expression!==(member?ref.parent:ref)) return false;
            const p=at.parent, field=spell(at);
            if(tag(p)==="BinaryExpression" && p.left===at && spell(p.operatorToken)==="=") {
                if(spell(p.right)==="c_invalidPingId") {
                    let fn=p;
                    while(fn && tag(fn)!=="FunctionDeclaration") fn=fn.parent;
                    if(fn && ["InitGlobals","umsSourceInitGlobals"].includes(spell(fn.name))) continue;
                }
                if(cells.has(field) && !unsafe.has(field) && recipes.get(field)[1]===p.pos &&
                   tag(p.parent)==="ExpressionStatement") continue;
            }
            if(call(p)==="PingDestroy" && p.arguments.length===1 && cells.has(field) &&
               tag(p.parent)==="ExpressionStatement") continue;
            return false;
        }
        return declared;
    }
    return [...families.values()].filter(closed).flatMap(f=>[...f.cells]);
}
