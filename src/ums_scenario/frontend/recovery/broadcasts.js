// One constructor outside a player loop is a single object even when
// the map publishes it to every player's control array.
function umsBroadcast(file,loop,seat,chain,out,{tag,spell,call,sdkUI,stockType,localNames,preset,defs,hiddenCalls}) {
    const list=loop.parent.statements, at=list.indexOf(loop);
    const body=(loop.statement || loop.body).statements;
    if(at<3 || body.length<3 || tag(body[2])!=="ExpressionStatement") return;
    const set=body[2].expression;
    if(tag(set)!=="BinaryExpression" || spell(set.operatorToken)!=="=" ||
       tag(set.left)!=="ElementAccessExpression" || tag(set.left.expression)!=="Identifier" ||
       spell(set.left.argumentExpression)!==seat || !preset.api(set.right,"DialogControlLastCreated")) return;
    const name=spell(set.left.expression);
    if(localNames.has(name)) return;
    const decl=file.statements.filter(x=>tag(x)==="VariableDeclaration" && spell(x.name)===name);
    if(decl.length!==1 || decl[0].initializer) return;
    const pure=x=>umsEveryNode(x,n=>{
        if(tag(n)!=="CallExpression") return true;
        const id=call(n);
        return !defs.has(id) && !hiddenCalls.has(id) && (umsControlArguments.get(id)===n.arguments.length ||
            (id==="PlayerGroupSingle" && n.arguments.length===1 && spell(n.arguments[0])===seat) ||
            (id==="PlayerGroupAll" && !n.arguments.length));
    });
    function setter(stmt) {
        if(tag(stmt)!=="ExpressionStatement") return false;
        const e=stmt.expression;
        return sdkUI(e) && ["DialogControlSetPosition","DialogControlSetSize","DialogControlSetVisible",
            "libNtve_gf_SetDialogItemStyle","libNtve_gf_SetDialogItemText"].includes(call(e)) &&
            preset.api(e.arguments[0],"DialogControlLastCreated") && e.arguments.slice(1).every(pure);
    }
    if(!body.slice(3).every(setter)) return;
    let i=at-3;
    while(i>=0 && setter(list[i])) i--;
    const make=list[i]?.expression;
    if(i<0 || tag(list[i])!=="ExpressionStatement" || !stockType(make) ||
       !preset.api(make.arguments[0],"DialogLastCreated") || !make.arguments.slice(1).every(pure)) return;
    out.push({name,chain,kind:stockType(make),decl:decl[0].end,capture:list[at-3].end,
        start:set.right.expression.pos,stop:set.right.end});
}

// A per-player label loop and the following shared buttons use the same
// implicit window. Keep this evidence separate from complete shared-window
// recipes. The label's own reconstruction proof supplies the actual owner.
function umsAttachedButtons(list,out,{loops,unsafe,tag,spell,is,raw,args}) {
    const make="libNtve_gf_CreateDialogItemButton";
    const expr=s=>tag(s)==="ExpressionStatement" ? s.expression : null;
    for(let i=0;i<list.length;i++) {
        const loop=list[i];
        if(tag(loop)!=="WhileStatement" || tag(loop.statement)!=="Block" ||
           tag(loop.expression)!=="TrueKeyword") continue;
        const body=loop.statement.statements;
        if(body.length!==4) continue;
        const label=expr(body[2]), bind=expr(body[3]);
        if(!is(label,"libNtve_gf_CreateDialogItemLabel",10) || !is(label.arguments[0],"DialogLastCreated",0) ||
           tag(bind)!=="BinaryExpression" || spell(bind.operatorToken)!=="=" ||
           !is(bind.right,"DialogControlLastCreated",0) || tag(bind.left)!=="ElementAccessExpression" ||
           tag(bind.left.expression)!=="Identifier") continue;
        const children=[];
        let j=i+1;
        for(;j+3<list.length;j+=4) {
            const item=expr(list[j]), publish=list[j+3];
            const [name,kind,visible,style]=loops.get(publish)||[];
            if(!is(item,make,9) || !is(item.arguments[0],"DialogLastCreated",0) ||
               !args(item,raw[make],1) || !name || kind!=="Control" || unsafe.has(name) ||
               visible!==null || style || publish.statement.statements.length!==3) break;
            children.push([name,item.arguments.slice(1).map(spell)]);
        }
        // The next window ends this roster. Do not silently leave a gap
        // when a setter, suspension or an unknown sibling follows it.
        if(children.length && is(expr(list[j]),"DialogCreate",6))
            out.push([spell(bind.left.expression),children]);
    }
}
