// A caller may cache the owning dialog in a function-local integer.
// Keep this proof separate from constructors: it permits checking a live
// control's parent, never re-running the helper or restoring a local ID.
function umsDialogAliases(tag,spell,call,sdkUI,ownerOf) {
    const cache=new WeakMap();
    function analyze(fn) {
        const locals=new Map(), writes=new Map(), invalid=new Set();
        const stack=[fn.body,...fn.parameters];
        while (stack.length) {
            const node=stack.pop(), type=tag(node);
            sdk_utils.forEachChild(node,c=>{stack.push(c);});
            if (["VariableDeclaration","Parameter","ParameterDeclaration"].includes(type)) {
                const id=spell(node.name);
                if (locals.has(id) || node.parent!==fn.body || spell(node.type)!=="int")
                    invalid.add(id);
                locals.set(id,node);
                if (node.initializer) record(id,node,node.initializer);
            } else if (type==="BinaryExpression" && tag(node.left)==="Identifier") {
                const op=spell(node.operatorToken), id=spell(node.left);
                if (op==="=" && tag(node.parent)==="ExpressionStatement")
                    record(id,node.parent,node.right);
                else if (op.endsWith("=") && !["==","!=","<=",">="].includes(op))
                    invalid.add(id);
            } else if (["PrefixUnaryExpression","PostfixUnaryExpression"].includes(type)
                       && ["++","--"].includes(spell(node.operator))) {
                invalid.add(spell(node.operand));
            }
        }
        function record(id,stmt,rhs) {
            if (!writes.has(id)) writes.set(id,[]);
            writes.get(id).push([stmt,rhs]);
        }
        const origins=new Map();
        for (const [id,values] of writes) {
            const decl=locals.get(id);
            if (!decl || invalid.has(id)) continue;
            const list=fn.body.statements;
            values.sort((a,b)=>a[0].pos-b[0].pos);
            if (values.length===2 && values[0][0].parent===fn.body &&
                ["0","c_invalidDialogId"].includes(spell(values[0][1]))) values.shift();
            if (values.length!==1) continue;
            const [stmt,rhs]=values[0];
            if (stmt.parent!==fn.body || stmt.pos<decl.pos) continue;
            let target;
            if (call(rhs)==="DialogLastCreated" && sdkUI(rhs)) {
                target=ownerOf(list,list.indexOf(stmt));
            } else {
                let base=rhs;
                if (tag(base)==="ElementAccessExpression") {
                    if (tag(base.argumentExpression)!=="NumericLiteral" ||
                        !/^(0|[1-9]\d{0,8})$/.test(spell(base.argumentExpression))) continue;
                    base=base.expression;
                }
                while (tag(base)==="PropertyAccessExpression") base=base.expression;
                if (tag(base)!=="Identifier" || locals.has(spell(base))) continue;
                target=spell(rhs);
            }
            if (target && target!=="?") origins.set(id,[stmt.end,target]);
        }
        return origins;
    }
    return arg=>{
        if (tag(arg)!=="Identifier") return null;
        let fn=arg.parent;
        while (fn && tag(fn)!=="FunctionDeclaration") fn=fn.parent;
        if (!fn?.body) return null;
        if (!cache.has(fn)) cache.set(fn,analyze(fn));
        const source=cache.get(fn).get(spell(arg));
        return source && source[0]<=arg.pos ? source[1] : null;
    };
}
