// A player loop can publish one dialog to every active seat before a
// delay. Prove the loop and all uses of its array, then rewrite only
// constructor parents up to the next unconditional dialog creation.
function umsParkedParent(text, source, catalog) {
    const file = new sdk_parser.Parser().parseFile("worker.galaxy", text);
    if (file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return null;
    const tag = n => n && sdk_utils.getKindName(n.kind);
    const spell = n => n ? text.slice(n.pos,n.end).trim() : "";
    const call = n => tag(n)==="CallExpression" ? spell(n.expression) : "";
    const arities = new Map(JSON.parse(catalog));
    const valid = n => arities.get(call(n)) === n.arguments.length;
    const expr = s => tag(s)==="ExpressionStatement" ? s.expression : null;
    const assign = e => tag(e)==="BinaryExpression" && spell(e.operatorToken)==="=";
    const list = file.statements[0]?.body?.statements;
    if (!list || file.statements.length!==1) return null;
    const pause = list.findIndex(s=>call(expr(s))==="Wait");
    if (pause<4 || !valid(expr(list[pause]))) return null;
    const before = list.slice(0,pause);
    const start = before.map(s=>call(expr(s))).lastIndexOf("DialogCreate");
    if (start<0 || !valid(expr(list[start]))) return null;
    const names = new Set(["DialogCreate","Wait","DialogLastCreated"]);
    function check(root, visit) {
        const stack=[root];
        while(stack.length) {
            const n=stack.pop();
            if(!visit(n)) return false;
            sdk_utils.forEachChild(n,c=>{stack.push(c);});
        }
        return true;
    }
    function broadcast(i) {
        const loop=list[i], group=expr(list[i-2]), init=expr(list[i-1]);
        if(tag(loop)!=="WhileStatement" || tag(loop.expression)!=="TrueKeyword" ||
           !assign(group) || !assign(init) || call(group.right)!=="PlayerGroupActive" ||
           tag(group.left)!=="Identifier" || tag(init.left)!=="Identifier" || spell(init.right)!=="-1") return null;
        const steps=loop.statement?.statements;
        if(!steps || steps.length!==3) return null;
        const next=expr(steps[0]), exit=steps[1], bind=expr(steps[2]), seat=spell(init.left);
        if(!assign(next) || spell(next.left)!==seat || call(next.right)!=="PlayerGroupNextPlayer" ||
           spell(next.right.arguments[0])!==spell(group.left) || spell(next.right.arguments[1])!==seat ||
           tag(exit)!=="IfStatement" || exit.elseStatement || tag(exit.expression)!=="BinaryExpression" ||
           spell(exit.expression.left)!==seat || spell(exit.expression.operatorToken)!=="<" ||
           spell(exit.expression.right)!=="0" || exit.thenStatement?.statements?.length!==1 ||
           tag(exit.thenStatement.statements[0])!=="BreakStatement" || !assign(bind) ||
           tag(bind.left)!=="ElementAccessExpression" || tag(bind.left.expression)!=="Identifier" ||
           spell(bind.left.argumentExpression)!==seat || call(bind.right)!=="DialogLastCreated") return null;
        return spell(bind.left.expression);
    }
    const constructors = new Set(["DialogControlCreate","libNtve_gf_CreateDialogItemImage",
        "libNtve_gf_CreateDialogItemCheckBox","libNtve_gf_CreateDialogItemLabel","libNtve_gf_CreateDialogItemButton"]);
    let owner=null;
    const spans=[];
    for(let i=start+1;i<list.length;i++) {
        if(i===pause) continue;
        if(i>pause && tag(list[i])==="ReturnStatement" && tag(list[i].expression)==="TrueKeyword") break;
        if(i>pause && call(expr(list[i]))==="DialogCreate") break;
        if(i<pause && tag(list[i])==="WhileStatement") {
            const field=broadcast(i);
            if(field && owner) return null;
            if(field) owner=field;
        }
        if(!check(list[i],n=>{
            if(tag(n)!=="CallExpression") return true;
            const name=call(n);
            if(!valid(n) || name==="Wait" || name==="DialogCreate") return false;
            names.add(name);
            if(i>pause && name==="DialogLastCreated") {
                if(!constructors.has(call(n.parent)) || n.parent.arguments[0]!==n) return false;
                spans.push([n.expression.pos,n.end]);
            }
            return true;
        })) return null;
    }
    if(!check(list[start],n=>tag(n)!=="CallExpression" ||
            (valid(n) && (n===expr(list[start]) || !["Wait","DialogCreate"].includes(call(n)))))) return null;
    if(!check(expr(list[pause]),n=>tag(n)!=="CallExpression" || n===expr(list[pause]))) return null;
    if(!owner || !spans.length || !check(file,n=>{
        if(tag(n)!=="Identifier") return true;
        if(spell(n)===owner && n.parent.name===n) return false;
        return true;
    })) return null;
    if(!check(file,n=>tag(n)!=="CallExpression" || call(n)!=="Wait" || n===expr(list[pause]))) return null;
    const world=new sdk_parser.Parser().parseFile("map.galaxy",source);
    if(world.parseDiagnostics.length || world.additionalSyntacticDiagnostics.length) return null;
    const word=n=>n ? source.slice(n.pos,n.end).trim() : "";
    let size=0, writers=0;
    names.add("DialogSetVisible");
    names.add("c_invalidDialogId");
    if(!check(world,n=>{
        if(tag(n)!=="Identifier") return true;
        const id=word(n), p=n.parent;
        if(id==="DialogDestroyAll" || id==="UMSX_DialogDestroyAll") return false;
        if(names.has(id) && p.name===n && (tag(p)!=="FunctionDeclaration" || p.body)) return false;
        if(id!==owner) return true;
        if(tag(p)==="VariableDeclaration" && p.name===n && p.parent===world && !p.initializer && !size) {
            const m=/^int\[(\d+)\]$/.exec(word(p.type));
            if(!m) return false;
            size=Number(m[1]);
            return size>=16 && size<=256;
        }
        if(tag(p)!=="ElementAccessExpression" || p.expression!==n) return false;
        const q=p.parent;
        if(tag(q)==="CallExpression" && q.arguments[0]===p && word(q.expression)==="DialogSetVisible") return true;
        if(tag(q)!=="BinaryExpression" || q.left!==p || word(q.operatorToken)!=="=") return false;
        if(word(q.right)==="c_invalidDialogId") {
            let fn=q;
            while(fn && tag(fn)!=="FunctionDeclaration") fn=fn.parent;
            return word(fn?.name)==="InitGlobals";
        }
        if(tag(q.right)!=="CallExpression" || word(q.right.expression)!=="DialogLastCreated" ||
           q.right.arguments.length) return false;
        writers++;
        return true;
    }) || !size || writers!==1) return null;
    return JSON.stringify({owner,size,spans,pause:expr(list[pause]).expression.pos});
}
