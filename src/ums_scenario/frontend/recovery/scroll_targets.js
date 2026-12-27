// Pin just the position target. Loop headers also execute after a yield,
// so a creator or user call there disqualifies the whole loop.
function umsScrollTargets(text, publish=false) {
    const file=new sdk_parser.Parser().parseFile("scroll.galaxy",text);
    if (file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return "[]";
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const call=n=>tag(n)==="CallExpression" && tag(n.expression)==="Identifier" && n.expression.name;
    // Only lift a free-standing label in the same basic block. Bind an
    // execution-local alias as well, so two live workers cannot redirect
    // one another by overwriting the public slot.
    function publication(loop, refs) {
        const list=loop.parent.statements, i=list.indexOf(loop);
        const fn=loop.parent.parent;
        if (tag(fn)!=="FunctionDeclaration" || tag(fn.parent)!=="SourceFile" ||
            tag(fn.type)!=="BoolKeyword" || i<7) return;
        const [make,assign,background,label,style,show,init]=list.slice(i-7,i).map(s=>
            tag(s)==="ExpressionStatement" && s.expression);
        const direct=(n,name,nargs)=>call(n)===name && n.arguments.length===nargs;
        const last=n=>direct(n,"DialogLastCreated",0);
        const field=n=>tag(n)==="Identifier" ? n.name :
            tag(n)==="PropertyAccessExpression" && tag(n.expression)==="Identifier" ?
            n.expression.name+"."+n.name.name : null;
        const binding=n=>tag(n)==="BinaryExpression" && tag(n.operatorToken)==="EqualsToken";
        if (!direct(make,"DialogCreate",6) || !binding(assign) || !last(assign.right) ||
            !field(assign.left) || !direct(background,"DialogSetImageVisible",2) ||
            !last(background.arguments[0]) || !direct(label,"libNtve_gf_CreateDialogItemLabel",10) ||
            !last(label.arguments[0]) || !direct(style,"libNtve_gf_SetDialogItemStyle",3) ||
            !direct(style.arguments[0],"DialogControlLastCreated",0) ||
            tag(style.arguments[1])!=="StringLiteral" || !direct(style.arguments[2],"PlayerGroupAll",0) ||
            !direct(show,"DialogSetVisible",3) || tag(show.arguments[2])!=="TrueKeyword" ||
            !(last(show.arguments[0]) || field(show.arguments[0])===field(assign.left)) ||
            !(direct(show.arguments[1],"PlayerGroupAll",0) || field(show.arguments[1])) ||
            !binding(init) || tag(init.left)!=="Identifier" || tag(init.right)!=="NumericLiteral") return;
        // Rehydrating the parent must not execute map logic in a
        // constructor argument or capture a different last-created dialog.
        const literal=n=>["NumericLiteral","StringLiteral","TrueKeyword","FalseKeyword"].includes(tag(n)) ||
            tag(n)==="Identifier" && n.name.startsWith("c_") ||
            (direct(n,"StringExternal",1) || direct(n,"StringToText",1) ||
             direct(n,"ColorWithAlpha",4) || direct(n,"Color",3)) && n.arguments.every(literal);
        if (!make.arguments.every(literal) || !literal(background.arguments[1]) ||
            !label.arguments.slice(1).every(literal)) return;
        // Publish after styling so the independent child factory inherits it.
        const semicolon=list[i-3].syntaxTokens.find(n=>tag(n)==="SemicolonToken");
        if (!semicolon) return;
        result.push([fn.name.name, field(assign.left), fn.pos, fn.body.statements[0].pos,
                     semicolon.pos+1, loop.pos, ...refs]);
    }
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
        if (waited && refs.length) {
            if (publish) publication(loop,refs);
            else result.push([loop.pos,...refs]);
        }
    }
    const result=[], stack=[file];
    while (stack.length) {
        const node=stack.pop();
        if (["ForStatement","WhileStatement"].includes(tag(node))) inspect(node);
        sdk_utils.forEachChild(node,child=>{stack.push(child);});
    }
    return JSON.stringify(result);
}
