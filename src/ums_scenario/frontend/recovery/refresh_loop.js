// A final seat loop may derive captions and meter values from gameplay data.
// Only the preceding construction belongs in a replay recipe. Inspect both
// branches of the helper and all nested arguments without executing it.
function umsRefreshLoop(functions,external,{tag,text,call,expr,binary}) {
    const helpers=new Map();
    for(const fn of functions) {
        const name=text(fn.name);
        helpers.set(name,helpers.has(name) ? null : fn);
    }
    const writes=new Set(["Text","Tooltip","CurrentValue"].map(s=>"libNtve_gf_SetDialogItem"+s));
    const queries=new Map([["PlayerStatus",1],["PlayerType",1],["PlayerGroupHasPlayer",2],
        ["PlayerGroupSingle",1],["IntToText",1],["StringExternal",1],["StringToText",1]]);
    return function refresh(original,locals) {
        const ret=original.at(-1), loop=original.at(-2);
        if(tag(ret)!=="ReturnStatement" || !["TrueKeyword","FalseKeyword"].includes(tag(ret.expression)) ||
           tag(loop)!=="ForStatement" || tag(loop.statement)!=="Block" ||
           loop.statement.statements.length!==1) return null;
        const invoke=expr(loop.statement.statements[0]), name=call(invoke), fn=helpers.get(name);
        if(!fn || locals.has(name) || external.has(name) || text(fn.type)!=="void" ||
           fn.parameters.length!==1 || text(fn.parameters[0].type)!=="int" ||
           invoke.arguments.length!==1 || tag(invoke.arguments[0])!=="Identifier" ||
           !locals.has(text(invoke.arguments[0]))) return null;
        // The updater must receive the local induction variable. A header
        // that writes another slot could change control ownership.
        const axis=text(invoke.arguments[0]), step=loop.incrementor;
        if(loop.initializer || binary(step)!=="+=" || text(step.left)!==axis ||
           tag(step.right)!=="NumericLiteral" || text(step.right)!=="1" ||
           !["<","<="].includes(binary(loop.condition)) || text(loop.condition.left)!==axis ||
           !["Identifier","NumericLiteral"].includes(tag(loop.condition.right))) return null;
        const names=new Set([text(fn.parameters[0].name)]);
        for(const s of fn.body.statements) if(tag(s)==="VariableDeclaration") names.add(text(s.name));
        const fields=new Set();
        const safe=umsEveryNode(fn.body,n=>{
            if(tag(n)==="PostfixUnaryExpression" ||
               (tag(n)==="PrefixUnaryExpression" && ["++","--"].includes(text(n.operator)))) return false;
            if(tag(n)==="BinaryExpression" && binary(n).endsWith("=") &&
               !["==","!=","<=",">="].includes(binary(n)))
                return tag(n.left)==="Identifier" && names.has(text(n.left));
            if(tag(n)!=="CallExpression") return true;
            const key=call(n);
            if(!key || names.has(key) || helpers.has(key) || external.has(key)) return false;
            if(queries.has(key)) return n.arguments.length===queries.get(key);
            if(!writes.has(key) || n.arguments.length!==3 || tag(n.parent)!=="ExpressionStatement") return false;
            const [target,,group]=n.arguments;
            if(tag(target)!=="Identifier" || names.has(text(target)) ||
               call(group)!=="PlayerGroupSingle" || group.arguments.length!==1 || text(group.arguments[0])!==text(fn.parameters[0].name)) return false;
            fields.add(text(target));
            return true;
        });
        if(!safe || !fields.size || !umsEveryNode(loop,n=>tag(n)!=="CallExpression" || n===invoke)) return null;
        return {loop,fields};
    };
}
