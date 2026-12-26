// An integer spill can hold a local dialog. Certify the generated worker
// before replacing its raw numeric codec. A pair of independently claimed
// children witnesses the live window; neither global alone identifies it.
function umsWaitWindow(text) {
    const file=umsAnalysisFile("wait-window.galaxy",text);
    if(file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return "";
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const word=n=>n && text.slice(n.pos,n.end).trim();
    const call=n=>tag(n)==="CallExpression" ? word(n.expression) : "";
    const assign=n=>tag(n)==="BinaryExpression" && word(n.operatorToken)==="=";
    const functions=file.statements.filter(s=>tag(s)==="FunctionDeclaration" && s.body);
    if(functions.length!==1) return "";
    const body=functions[0].body;
    const stack=[body], nodes=[];
    while(stack.length) {
        const node=stack.pop();
        nodes.push(node);
        sdk_utils.forEachChild(node,c=>{stack.push(c);});
    }
    const writes=nodes.filter(assign);
    const decls=nodes.filter(n=>tag(n)==="VariableDeclaration");
    const writesOf=id=>writes.filter(n=>word(n.left)===id);
    const plans=[];
    for(const entry of writes) {
        if(call(entry.right)!=="DialogLastCreated" || entry.right.arguments.length ||
           tag(entry.left)!=="Identifier" || tag(entry.parent)!=="ExpressionStatement") continue;
        const id=word(entry.left), block=entry.parent.parent, list=block.statements;
        if(!list || tag(block.parent)!=="IfStatement" || block.parent.parent!==body ||
           block.parent.thenStatement!==block || word(block.parent.expression).replace(/\s/g,"")!=="uwPc==0") continue;
        const start=list.indexOf(entry.parent), create=list[start-1]?.expression;
        if(call(create)!=="DialogCreate" || create.arguments.length!==6) continue;
        const declared=decls.filter(d=>word(d.name)===id);
        if(declared.length!==1 || word(declared[0].type)!=="int" || declared[0].initializer) continue;
        const owners=writesOf(id), reads=owners.filter(n=>/^uwDataint[1-9]\d*\[uwSlot\]$/.test(word(n.right)));
        if(reads.length!==1 || reads[0].pos>=entry.pos || owners.some(n=>n!==entry && n!==reads[0] &&
           (n.pos>=entry.pos || word(n.right)!=="c_invalidDialogId"))) continue;
        const cell=word(reads[0].right), stores=writesOf(cell);
        const drops=nodes.filter(n=>call(n)==="UMSL47_DialogDestroy" && word(n.arguments[0])===id);
        if(!stores.length || drops.length!==1 || stores.some(n=>word(n.right)!==id ||
           n.pos<=block.end || n.pos>=drops[0].pos)) continue;
        // Do not infer identity through mutations or an opaque reference.
        if(nodes.some(n=>tag(n)==="Identifier" && word(n)===id &&
           (["PrefixUnaryExpression","PostfixUnaryExpression"].includes(tag(n.parent)) ||
           (tag(n.parent)==="BinaryExpression" && n.parent.left===n && !assign(n.parent))))) continue;
        const keys=[];
        for(let i=start+1;i+1<list.length;i++) {
            const maker=list[i].expression, bind=list[i+1].expression;
            if(!/^(?:UMSX_)?libNtve_gf_CreateDialogItem(?:Image|Label|Button)$/.test(call(maker)) ||
               word(maker.arguments[0])!==id || !assign(bind) || tag(bind.left)!=="Identifier" ||
               writesOf(word(bind.left)).length!==1 || call(bind.right)!=="UMSL47_Claim") continue;
            const [key,control,get]=bind.right.arguments;
            if(bind.right.arguments.length!==3 || !/^"A[a-f0-9]{16}"$/.test(word(key)) ||
               tag(control)!=="TrueKeyword" || call(get)!=="UMSL47_DialogControlLastCreated" ||
               get.arguments.length) continue;
            keys.push([word(key).slice(1,-1),word(bind.left)]);
        }
        if(keys.length!==2 || keys[0][0]===keys[1][0]) continue;
        plans.push([id,cell.split("[")[0],entry.parent.end,...keys]);
    }
    return plans.length===1 ? JSON.stringify(plans[0]) : "";
}
