// Pin just the position target. Loop headers also execute after a yield,
// so a creator or user call there disqualifies the whole loop.
function umsScrollTargets(text) {
    const file=new sdk_parser.Parser().parseFile("scroll.galaxy",text);
    if (file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return "[]";
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const call=n=>tag(n)==="CallExpression" && tag(n.expression)==="Identifier" && n.expression.name;
    function inspect(loop) {
        if (tag(loop.parent)!=="Block" || tag(loop.statement)!=="Block") return;
        const refs=[], pending=[loop];
        let waited=false;
        while (pending.length) {
            const node=pending.pop();
            if (node!==loop && ["ForStatement","WhileStatement","DoStatement"].includes(tag(node))) return;
            if (tag(node)==="CallExpression") {
                const name=call(node), parent=node.parent;
                const direct=tag(parent)==="ExpressionStatement" && parent.parent===loop.statement;
                if (name==="Wait" && direct && node.arguments.length===2) waited=true;
                else if (name==="DialogControlLastCreated" && !node.arguments.length &&
                         tag(parent)==="CallExpression" && parent.arguments[0]===node &&
                         ["UMSX_DialogControlSetPosition","DialogControlSetPosition"].includes(call(parent))) {
                    refs.push(node.expression.pos);
                } else if (name==="PlayerGroupAll" && !node.arguments.length) {
                    // Reads the audience without changing the last control.
                } else if (!direct || !["UMSX_DialogControlSetPosition","DialogControlSetPosition"].includes(name) ||
                           node.arguments.length!==5 || call(node.arguments[0])!=="DialogControlLastCreated") return;
            }
            sdk_utils.forEachChild(node,child=>{pending.push(child);});
        }
        if (waited && refs.length) result.push([loop.pos,...refs]);
    }
    const result=[], stack=[file];
    while (stack.length) {
        const node=stack.pop();
        if (["ForStatement","WhileStatement"].includes(tag(node))) inspect(node);
        sdk_utils.forEachChild(node,child=>{stack.push(child);});
    }
    return JSON.stringify(result);
}
