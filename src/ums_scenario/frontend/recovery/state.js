// Gather typed declaration and allocation facts from the same parsed project.
// No map functions are evaluated. Never infer ownership from a field's label.
function umsState(file, text) {
    const tag = n => n && sdk_utils.getKindName(n.kind);
    const spell = n => text.slice(n.pos,n.end).trim();
    const globals = [], aliases = [], records = [], locals = Object.create(null);
    function declaration(n) {
        let t = n.type;
        const dims = [];
        while (tag(t)==="ArrayType") {
            dims.unshift(spell(t.size));
            t = t.elementType;
        }
        return [spell(n.name),spell(t),dims,n.line+1];
    }
    for (const n of file.statements) {
        switch (tag(n)) {
            case "TypedefDeclaration": aliases.push(declaration(n)); break;
            case "StructDeclaration": records.push([spell(n.name),n.members.map(declaration)]); break;
            case "VariableDeclaration":
                if (!n.modifiers?.some(m=>tag(m)==="ConstKeyword")) globals.push(declaration(n));
                break;
            case "FunctionDeclaration":
                for (const v of [...n.parameters,...(n.body?.statements || [])]) {
                    if (tag(v)!=="ParameterDeclaration" && tag(v)!=="VariableDeclaration") continue;
                    const [,type]=declaration(v);
                    locals[type]=(locals[type] || 0)+1;
                }
        }
    }
    return {globals,aliases,records,locals};
}

// Limit this additional traversal to projects that actually destroy UI.
function umsWidgets(file,text) {
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>text.slice(n.pos,n.end).trim();
    const call=n=>tag(n)==="CallExpression" ? spell(n.expression) : "";
    const path=n=>{
        if (tag(n)==="Identifier") return spell(n);
        if (tag(n)==="ElementAccessExpression") return path(n.expression)+"[]";
        if (tag(n)==="PropertyAccessExpression") return path(n.expression)+"."+spell(n.name);
        return "?";
    };
    const late=[], made=[], escaped=new Set(), destroyed=new Set(), shadows=new Set();
    let all=false;
    const pending=[file];
    while (pending.length) {
        const node=pending.pop();
        sdk_utils.forEachChild(node, c=>{pending.push(c);});
        if (tag(node)==="CallExpression" && /^Dialog(?:Control)?Destroy(?:All)?$/.test(call(node))) {
            const arg=node.arguments[0];
            if (call(node)==="DialogDestroy" && call(arg)==="DialogLastCreated"
                    && node.arguments.length===1 && !arg.arguments.length
                    && tag(node.parent)==="ExpressionStatement" && tag(node.parent.parent)==="Block") {
                late.push(node.expression.pos);
            } else if (call(node).endsWith("All") || !arg || path(arg).includes("?")) all=true;
            else destroyed.add(path(arg));
        }
        if (tag(node)!=="Identifier" || !/^(?:lib\w+_)?gv_/.test(spell(node))) continue;
        let n=node, p=n.parent;
        if (tag(p)==="PropertyAccessExpression" && p.name===n) continue;
        if ((tag(p)==="VariableDeclaration" || tag(p)==="ParameterDeclaration") && p.name===n) {
            if (p.parent!==file) shadows.add(spell(n));
            if (p.initializer && !/^(?:0|c_invalidDialog(?:Control)?Id)$/.test(spell(p.initializer))) escaped.add(spell(n));
            continue;
        }
        while (["ElementAccessExpression","PropertyAccessExpression"].includes(tag(p)) && p.expression===n) {
            n=p;
            p=p.parent;
        }
        const id=path(n);
        if (tag(p)==="BinaryExpression") {
            const op=tag(p.operatorToken);
            if (["EqualsEqualsToken","ExclamationEqualsToken","GreaterThanToken","LessThanToken"].includes(op)) continue;
            if (p.left===n && op==="EqualsToken") {
                if (/^(?:0|c_invalidDialog(?:Control)?Id)$/.test(spell(p.right))) continue;
                const origin=call(p.right);
                const stmt=p.parent, seq=stmt.parent?.statements;
                const at=seq?.indexOf(stmt) ?? -1;
                const prev=at>0 ? seq[at-1].expression : null;
                if (origin==="DialogLastCreated" && call(prev)==="DialogCreate") {
                    made.push([id,"Dialog",""]);continue;
                }
                if (origin==="DialogControlLastCreated" && prev?.arguments?.length &&
                        /^(?:DialogControlCreate|libNtve_gf_CreateDialogItem(?:Image|Label|Button|CheckBox))$/.test(call(prev))) {
                    made.push([id,"Control",path(prev.arguments[0])]);continue;
                }
            }
        }
        if (tag(p)==="CallExpression" && p.arguments[0]===n &&
            /^(?:Dialog(?:Control)?(?:Is|Set|Get|Fade|Show|Hide|ControlCreate)|libNtve_gf_(?:SetDialogItem|GetDialogItem|CreateDialogItem))/.test(call(p))) continue;
        escaped.add(id);
    }
    return {made,late,escaped:[...escaped,...shadows],destroyed:[...destroyed],all};
}
