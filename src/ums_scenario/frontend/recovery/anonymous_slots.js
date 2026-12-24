// Own the return value of each anonymous constructor. The original expression
// still executes exactly once and LastCreated remains available to setters.
function umsAnonymousSlots(left,file,{tag,spell,call,path,argument,sdkUI,keepsDialog}) {
    if (tag(left.expression)!=="Identifier" || tag(left.argumentExpression)!=="Identifier") return null;
    const owner=path(left), index=spell(left.argumentExpression);
    const decl=file.statements.find(v=>tag(v)==="VariableDeclaration" && spell(v.name)===spell(left.expression));
    if (!decl || !decl.type.size || tag(decl.type)!=="ArrayType" || spell(decl.type.elementType)!=="int") return null;
    const statement=left.parent.parent, list=statement.parent.statements;
    let fn=statement;
    while (fn && tag(fn)!=="FunctionDeclaration") fn=fn.parent;
    if (!fn || ![...fn.parameters,...fn.body.statements.filter(s=>tag(s)==="VariableDeclaration")]
            .some(v=>spell(v.type)==="int" && spell(v.name)===index)) return null;
    if (!list || !list.includes(statement)) return null;
    const sites=[];
    // A branch or setter may use the index, but never mutate it between
    // registering the dialog and assigning the control to the same slot.
    function stable(node) {
        const kind=tag(node);
        if (kind==="CallExpression" && tag(node.parent)!=="ExpressionStatement" &&
            (!/^(?:DialogLastCreated|DialogControlLastCreated|Color|ColorWithAlpha|StringToText|PlayerGroupAll|PlayerGroupSingle)$/.test(call(node)))) return false;
        if (kind==="BinaryExpression" && !["==","!=","<",">","<=",">=","&&","||","+","-","*","/","%"].includes(spell(node.operatorToken))) return false;
        if (kind==="PostfixUnaryExpression" || (kind==="PrefixUnaryExpression" && /^[+-]{2}/.test(spell(node)))) return false;
        let ok=true;
        sdk_utils.forEachChild(node,child=>{if (!stable(child)) ok=false;});
        return ok;
    }
    function visit(stmt) {
        if (!stable(stmt)) return false;
        if (tag(stmt)==="Block") return stmt.statements.every(visit);
        if (tag(stmt)==="IfStatement") {
            if (!keepsDialog(stmt.expression) || tag(stmt.thenStatement)!=="Block" ||
                (stmt.elseStatement && !["Block","IfStatement"].includes(tag(stmt.elseStatement)))) return false;
            return visit(stmt.thenStatement) && (!stmt.elseStatement || visit(stmt.elseStatement));
        }
        if (tag(stmt)!=="ExpressionStatement") return false;
        const expr=stmt.expression, name=call(expr);
        if (!sdkUI(expr)) return false;
        if (/^libNtve_gf_CreateDialogItem(Image|Button|CheckBox|Label)$/.test(name)) {
            const parent=expr.arguments[0];
            if (call(parent)!=="DialogLastCreated" || !sdkUI(parent)) return false;
            const args=expr.arguments.slice(1).map(argument);
            if (args.includes(null)) return false;
            if (name.endsWith("Label") && args[7]!=="false") return false;
            sites.push([name,args,expr.expression.pos,expr.end,stmt.end]);
            return true;
        }
        // Assignments, waits, aliases and unproven calls can invalidate the
        // array index or expose a second owner. Do not copy their behavior.
        return /^(DialogSet|DialogControlSet|DialogControlFade|libNtve_gf_SetDialogItem)/.test(name) &&
            keepsDialog(stmt);
    }
    for (const stmt of list.slice(list.indexOf(statement)+1)) {
        if (call(stmt.expression)==="DialogCreate" && sdkUI(stmt.expression)) break;
        if (!visit(stmt)) return null;
    }
    return sites.length ? [owner,index,decl.end,spell(decl.type.size),sites] : null;
}
