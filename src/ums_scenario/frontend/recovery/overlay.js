// Bind one anonymous panel and its descending, dense run of images across a wait.
// Reject escapes: a numeric handle in arbitrary author code cannot be relocated.
function umsWaitOverlay(prefix,actions,initial) {
    const source=prefix+actions+"\n}";
    const file=umsAnalysisFile("overlay.galaxy",source);
    if (file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return "";
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>n ? source.slice(n.pos,n.end).trim() : "";
    const call=n=>tag(n)==="CallExpression" ? spell(n.expression) : "";
    const body=file.statements[0].body.statements;
    const locals=body.filter(n=>tag(n)==="VariableDeclaration");
    const local=name=>locals.find(n=>spell(n.name)===name);
    const scalar=n=>tag(n)==="Identifier" && spell(local(spell(n))?.type)==="int";
    const binary=(n,op)=>tag(n)==="BinaryExpression" && spell(n.operatorToken)===op;
    const literal=n=>tag(n)==="NumericLiteral" || tag(n)==="StringLiteral" ||
        ["true","false"].includes(spell(n)) || (tag(n)==="Identifier" && !local(spell(n)) &&
        /^c_(anchor|triggerImageType|triggerBlendMode)[A-Za-z]+$/.test(spell(n)));
    const stable=n=>literal(n) || (["Color","StringToText"].includes(call(n)) && n.arguments.every(literal));
    const creates=body.filter(n=>tag(n)==="ExpressionStatement" && call(n.expression)==="DialogCreate");
    if (creates.length!==1 || local("uwOverlay48")) return "";
    const first=creates[0], args=first.expression.arguments;
    if (args.length!==6 || !args.every(literal)) return "";
    let i=body.indexOf(first)+1;
    if (body.slice(i,i+2).some(n=>tag(n)!=="ExpressionStatement")) return "";
    const back=body[i++]?.expression, visible=body[i++]?.expression;
    if (call(back)!=="DialogSetImageVisible" || call(visible)!=="DialogSetVisible" ||
        back.arguments.length!==2 || visible.arguments.length!==3 ||
        spell(back.arguments[0])!=="DialogLastCreated()" || spell(visible.arguments[0])!=="DialogLastCreated()" ||
        spell(visible.arguments[1])!=="PlayerGroupAll()" ||
        ![back.arguments[1],visible.arguments[2]].every(n=>["true","false"].includes(spell(n)))) return "";
    while (i<body.length && call(body[i].expression)!=="Wait") {
        if (tag(body[i])!=="ExpressionStatement") return "";
        const e=body[i++].expression;
        if (!(binary(e,"=")||binary(e,"-=")||binary(e,"+=")) || !scalar(e.left) ||
            !(scalar(e.right)||tag(e.right)==="NumericLiteral")) return "";
    }
    const wait=body[i++], loop=body[i];
    if (call(wait?.expression)!=="Wait" || wait.expression.arguments.length!==2 || tag(wait.expression.arguments[0])!=="NumericLiteral" ||
        !["c_timeGame","c_timeReal"].includes(spell(wait.expression.arguments[1])) || tag(loop)!=="WhileStatement") return "";
    let test=loop.expression;
    while (tag(test)==="ParenthesizedExpression") test=test.expression;
    if (!binary(test,">") || !scalar(test.left) || spell(test.right)!=="0") return "";
    const index=spell(test.left), steps=loop.statement.statements;
    if (steps.length!==4 || steps.some(n=>tag(n)!=="ExpressionStatement")) return "";
    const [image,bind,next,move]=steps.map(n=>n.expression);
    if (call(image)!=="libNtve_gf_CreateDialogItemImage" || image.arguments.length!==12 ||
        spell(image.arguments[0])!=="DialogLastCreated()" || !scalar(image.arguments[4]) ||
        !image.arguments.every((n,j)=>j===0||j===4||stable(n))) return "";
    const x=spell(image.arguments[4]);
    if (x===index || !binary(next,"-=") || spell(next.left)!==index || spell(next.right)!=="1" ||
        !binary(move,"-=") || spell(move.left)!==x || tag(move.right)!=="NumericLiteral") return "";
    if (!binary(bind,"=") || spell(bind.right)!=="DialogControlLastCreated()" ||
        tag(bind.left)!=="ElementAccessExpression" || spell(bind.left.argumentExpression)!==index) return "";
    const name=spell(bind.left.expression), decl=local(name);
    if (!decl || tag(decl.type)!=="ArrayType" || spell(decl.type.elementType)!=="int" ||
        tag(decl.type.size)!=="NumericLiteral" || decl.initializer) return "";
    const size=Number(spell(decl.type.size));
    if (!(size>=2 && size<=64)) return "";
    // A nonempty entry array is observable even when the image loop is skipped.
    if (initial && initial.includes(name)) {
        const initSource=prefix+initial+"\n}";
        const initFile=umsAnalysisFile("overlay-init.galaxy",initSource);
        if (initFile.parseDiagnostics.length || initFile.additionalSyntacticDiagnostics.length) return "";
        const initText=n=>n && initSource.slice(n.pos,n.end).trim();
        const pending=[...initFile.statements[0].body.statements];
        while (pending.length) {
            const n=pending.pop();
            if (n.pos<prefix.length && tag(n)==="VariableDeclaration") continue;
            if (tag(n)==="Identifier" && initText(n)===name) {
                const access=n.parent, assignment=access.parent;
                if (tag(access)!=="ElementAccessExpression" || access.expression!==n ||
                    tag(assignment)!=="BinaryExpression" || assignment.left!==access ||
                    initText(assignment.operatorToken)!=="=" ||
                    !["0","c_invalidDialogControlId"].includes(initText(assignment.right))) return "";
            }
            sdk_utils.forEachChild(n,c=>{pending.push(c);});
        }
    }
    const edits=[[first.expression.pos,body[body.indexOf(first)+2].end,"uwOverlay48 = UMSW48_NewOverlay(@owner);"],
        [image.pos,steps[1].end,"UMSW48_AddImage(uwOverlay48, "+index+", "+x+");"]];
    const stack=[...body];
    while (stack.length) {
        const n=stack.pop();
        if (n===decl || n===bind) continue;
        if (n.pos<first.pos && ["Wait","TriggerWaitForTrigger","libNtve_gf_WaitForTimer"].includes(call(n))) return "";
        if (["DialogDestroyAll","DialogControlDestroyAll"].includes(call(n))) return "";
        if (n.pos>=loop.end && ["DialogLastCreated","DialogControlLastCreated"].includes(call(n))) return "";
        if (tag(n)==="Identifier" && spell(n)===name) {
            const a=n.parent, p=a.parent;
            if (n.pos<loop.end || tag(a)!=="ElementAccessExpression" || a.expression!==n ||
                tag(a.argumentExpression)!=="Identifier") return "";
            if (!(binary(p,"!=") && p.left===a && spell(p.right)==="c_invalidDialogControlId") &&
                !(call(p)==="DialogControlFadeTransparency" && p.arguments[0]===a)) return "";
            edits.push([a.pos,a.end,"UMSW48_OverlayItem(uwOverlay48, "+spell(a.argumentExpression)+")"]);
        }
        sdk_utils.forEachChild(n,c=>{stack.push(c);});
    }
    let text=actions;
    for (const [a,b,value] of edits.sort((a,b)=>b[0]-a[0]))
        text=text.slice(0,a-prefix.length)+value+text.slice(b-prefix.length);
    return JSON.stringify([text,{dialog:args.map(spell),back:spell(back.arguments[1]),
        visible:spell(visible.arguments[2]),image:image.arguments.map((n,j)=>j===0?"panel":j===4?"x":spell(n)),size}]);
}

// Source order is a review hint, never a proof of runtime reachability.
// Avoid flagging ordinary images built before a worker parks for the first time.
function umsOverlayReview(source) {
    const file=umsAnalysisFile("overlay-review.galaxy",source);
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const spell=n=>n ? source.slice(n.pos,n.end).trim() : "";
    const calls=[], pending=[file];
    while (pending.length) {
        const node=pending.pop();
        if (tag(node)==="CallExpression") calls.push(node);
        sdk_utils.forEachChild(node,c=>{pending.push(c);});
    }
    let parked=false;
    for (const n of calls.sort((a,b)=>a.pos-b.pos)) {
        const name=spell(n.expression);
        if (name==="UMSW_Park") parked=true;
        if (["DialogCreate","UMSL47_DialogCreate"].includes(name)) parked=false;
        // The archive contains the tracked calls inserted after worker planning.
        // Match the exact wrapper names and the whole first argument in both passes.
        if (!parked || !["libNtve_gf_CreateDialogItemImage","UMSX_libNtve_gf_CreateDialogItemImage"].includes(name)) continue;
        const parent=n.arguments[0];
        if (tag(parent)==="CallExpression" && !parent.arguments.length &&
            ["DialogLastCreated","UMSL47_DialogLastCreated"].includes(spell(parent.expression))) return true;
    }
    return false;
}
