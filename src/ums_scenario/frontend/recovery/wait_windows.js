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

// A map-init worker may yield between allocating a bare dialog and publishing
// its ID. Only visibility may consume that ID outside the owning callback.
function umsParkedWindows(source,requested) {
    const file=umsAnalysisFile("parked-windows.galaxy",source);
    if(file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return "[]";
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const text=n=>n ? source.slice(n.pos,n.end).trim() : "";
    const entries=new Map(JSON.parse(requested).map(k=>[k,[]]));
    const apis=new Set(["DialogCreate","DialogLastCreated","DialogSetVisible","Wait",
        "c_invalidDialogId","c_timeGame","DialogDestroyAll"]);
    function invoke(e,name,count) {
        return tag(e)==="CallExpression" && tag(e.expression)==="Identifier" &&
            text(e.expression)===name && e.arguments.length===count;
    }
    const expr=s=>tag(s)==="ExpressionStatement" ? s.expression : null;
    let starts=0;
    const queue=[file];
    while(queue.length) {
        const node=queue.pop();
        sdk_utils.forEachChild(node,c=>{queue.push(c);});
        if(invoke(node,"DialogDestroyAll",0)) return "[]";
        if(tag(node)!=="Identifier") continue;
        const id=text(node), parent=node.parent;
        if(id==="InitGlobals") {
            if(tag(parent)==="FunctionDeclaration" && parent.name===node) continue;
            const stmt=parent.parent, body=stmt?.parent;
            if(!invoke(parent,id,0) || expr(stmt)!==parent || body?.parent?.body!==body ||
               text(body.parent.name)!=="InitMap") return "[]";
            starts++;
        }
        if(parent.name===node && apis.has(id)) return "[]";
        if(entries.has(id)) entries.get(id).push(node);
    }
    if(starts!==1) return "[]";
    function prove(nodes) {
        let decl=0, init=0, site=null;
        for(const n of nodes) {
            const p=n.parent;
            if(tag(p)==="VariableDeclaration" && p.name===n && text(p.type)==="int" &&
                p.parent===file && !p.initializer) {decl++;continue;}
            if(invoke(p,"DialogSetVisible",3) && p.arguments[0]===n) continue;
            if(tag(p)!=="BinaryExpression" || p.left!==n || text(p.operatorToken)!=="=" ||
               expr(p.parent)!==p) return;
            const block=p.parent.parent, fn=block.parent;
            if(tag(fn)!=="FunctionDeclaration" || fn.body!==block) return;
            if(text(fn.name)==="InitGlobals" && text(p.right)==="c_invalidDialogId") {
                init++;
                continue;
            }
            if(site || !invoke(p.right,"DialogLastCreated",0) || fn.parameters.length!==2) return;
            const stmts=block.statements, at=stmts.indexOf(p.parent);
            const ctor=expr(stmts[at-2]), pause=expr(stmts[at-1]);
            if(!invoke(ctor,"DialogCreate",6) || !invoke(pause,"Wait",2) ||
               tag(pause.arguments[0])!=="NumericLiteral" || Number(text(pause.arguments[0]))!==0 ||
               text(pause.arguments[1])!=="c_timeGame") return;
            const [w,h,anchor,x,y,modal]=ctor.arguments;
            if(![w,h,x,y].every(a=>/^-?\d+$/.test(text(a))) ||
               Number(text(w))<=0 || Number(text(h))<=0 || !/^c_anchor\w+$/.test(text(anchor)) ||
               !["TrueKeyword","FalseKeyword"].includes(tag(modal))) return;
            let step=1;
            for(let i=0;i<stmts.length;i++) {
                const s=stmts[i], e=expr(s);
                if(i>=at-2 && i<=at) continue;
                if(i===0 && tag(s)==="IfStatement" && !s.elseStatement &&
                   tag(s.expression)==="PrefixUnaryExpression" && text(s.expression.operator)==="!" &&
                   text(s.expression.operand)===text(fn.parameters[1].name) &&
                   s.thenStatement.statements?.length===1 &&
                   tag(s.thenStatement.statements[0])==="ReturnStatement" &&
                   tag(s.thenStatement.statements[0].expression)==="TrueKeyword") continue;
                if(i===stmts.length-1 && tag(s)==="ReturnStatement" && tag(s.expression)==="TrueKeyword") continue;
                if(!invoke(e,"Wait",2) || tag(e.arguments[0])!=="NumericLiteral" ||
                    text(e.arguments[1])!=="c_timeGame") return;
                if(i<at) step++;
            }
            site=[text(fn.name),step,"DialogCreate("+ctor.arguments.map(text).join(",")+")"];
        }
        if(decl===1 && init===1) return site;
    }
    const result=[];
    for(const [name,nodes] of entries) {
        const site=prove(nodes);
        if(site) result.push([name,...site]);
    }
    return JSON.stringify(result);
}
