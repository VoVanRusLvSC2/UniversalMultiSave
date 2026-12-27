// An unclaimed image may be the first member of a staged startup window.
// Keep the original suspension. Its existing worker handoff supplies the
// handle when the hidden field is assigned after the zero-tick wait.
function umsStartupBackdrops(file,body,chain,out,{tag,spell,call,defs,hiddenCalls,sdkUI,stockType,safeArguments,localNames,shadowedConstants}) {
    const entryNames=umsStartupSymbols(file,tag,spell);
    const init=defs.get(entryNames.globals);
    if(!init?.body || hiddenCalls.has(entryNames.globals) ||
       ["c_triggerControlTypeImage","c_timeGame","c_invalidDialogId","c_invalidDialogControlId"]
         .some(k=>shadowedConstants.has(k))) return;
    function direct(i,name) {
        const node=body[i]?.expression;
        return node && tag(body[i])==="ExpressionStatement" && call(node)===name && sdkUI(node) && node;
    }
    function tick(i) {
        const node=body[i]?.expression;
        return node && tag(body[i])==="ExpressionStatement" && call(node)==="Wait" &&
            !defs.has("Wait") && !hiddenCalls.has("Wait") && node.arguments.length===2 &&
            ["0","0.0"].includes(spell(node.arguments[0])) && spell(node.arguments[1])==="c_timeGame";
    }
    function assignment(stmt) {
        const e=stmt?.expression;
        return e && tag(stmt)==="ExpressionStatement" && tag(e)==="BinaryExpression" &&
            tag(e.operatorToken)==="EqualsToken" && tag(e.left)==="Identifier" && e;
    }
    for(let i=3;i+4<body.length;i++) {
        const image=direct(i,"DialogControlCreate");
        if(!image || spell(image.arguments[1])!=="c_triggerControlTypeImage" ||
           !direct(i-3,"DialogCreate") || !tick(i-2) || !tick(i+1)) continue;
        const bind=assignment(body[i-1]);
        if(!bind || call(bind.right)!=="DialogLastCreated" || !sdkUI(bind.right)) continue;
        const parent=spell(bind.left), flag=direct(i+2,"DialogSetImageVisible");
        if(localNames.has(parent) || spell(image.arguments[0])!==parent || !flag ||
           spell(flag.arguments[0])!==parent || !["true","false"].includes(spell(flag.arguments[1])) ||
           !tick(i+3)) continue;
        const next=body[i+4].expression;
        if(!next || tag(body[i+4])!=="ExpressionStatement" || !stockType(next) ||
           spell(next.arguments[0])!==parent || !safeArguments(next.arguments)) continue;
        const decl=file.statements.filter(s=>tag(s)==="VariableDeclaration" &&
            spell(s.name)===parent && spell(s.type)==="int" && !s.initializer);
        const clears=init.body.statements.filter(s=>{
            const e=assignment(s);
            return e && spell(e.left)===parent && spell(e.right)==="c_invalidDialogId";
        });
        if(decl.length!==1 || clears.length!==1 || decl[0].end>=clears[0].pos || decl[0].end>=image.pos) continue;
        out.push({chain,ordinal:"backdrop:"+parent,decl:decl[0].end,stop:body[i+1].end,
                  reset:clears[0].end,image:true,parent});
    }
}
