// Count a then/else pair as one publication only when the two branches
// target the same immutable player cursor and are direct children of its loop.
function umsExclusiveSeats({tag,spell,call,defs,hiddenCalls}) {
    const loops=new WeakMap(), seen=new Map(), pairs=[];
    const native=(node,name,size)=>call(node)===name && node.arguments.length===size &&
        !defs.has(name) && !hiddenCalls.has(name);
    function assigns(stmt) {
        const e=stmt?.expression;
        return tag(stmt)==="ExpressionStatement" && tag(e)==="BinaryExpression" &&
            spell(e.operatorToken)==="=" && tag(e.left)==="Identifier" && spell(e.left);
    }
    function cursor(loop) {
        if(loops.has(loop)) return loops.get(loop);
        loops.set(loop,null);
        const outer=loop.parent?.statements, at=outer?.indexOf(loop);
        const list=loop.statement?.statements || loop.body?.statements;
        if(!(at>=2) || !list || list.length<3 || tag(loop.expression)!=="TrueKeyword" ||
           tag(loop.parent.parent)!=="FunctionDeclaration") return null;
        const group=assigns(outer[at-2]), seat=assigns(outer[at-1]);
        if(!group || !seat || group===seat || !native(outer[at-2].expression.right,"PlayerGroupActive",0) ||
           spell(outer[at-1].expression.right)!=="-1" || assigns(list[0])!==seat) return null;
        const next=list[0].expression.right, guard=list[1], test=guard.expression;
        if(!native(next,"PlayerGroupNextPlayer",2) || spell(next.arguments[0])!==group ||
           spell(next.arguments[1])!==seat || tag(guard)!=="IfStatement" || guard.elseStatement ||
           guard.thenStatement.statements?.length!==1 || tag(guard.thenStatement.statements[0])!=="BreakStatement" ||
           tag(test)!=="BinaryExpression" || spell(test.left)!==seat ||
           spell(test.operatorToken)!=="<" || spell(test.right)!=="0") return null;
        for(const [name,type] of [[seat,"int"],[group,"playergroup"]]) {
            const locals=outer.slice(0,at-2).filter(n=>tag(n)==="VariableDeclaration" && spell(n.name)===name);
            if(locals.length!==1 || spell(locals[0].type)!==type) return null;
        }
        // The group must not escape to another helper that could change it.
        const stack=list.slice(2);
        while(stack.length) {
            const n=stack.pop();
            if(tag(n)==="Identifier" && spell(n)===group) return null;
            if(tag(n)==="Identifier" && spell(n)===seat) {
                const p=n.parent;
                if(tag(p)==="VariableDeclaration" ||
                   (tag(p)==="BinaryExpression" && p.left===n &&
                    !["==","!=","<",">","<=",">="].includes(spell(p.operatorToken))) ||
                   ["PrefixUnaryExpression","PostfixUnaryExpression"].includes(tag(p))) return null;
            }
            sdk_utils.forEachChild(n,c=>{stack.push(c);});
        }
        loops.set(loop,seat);
        return seat;
    }
    function record(site,n,creator) {
        const arm=n.parent?.parent, branch=arm?.parent, loop=branch?.parent?.parent;
        if(tag(branch)!=="IfStatement" || tag(loop)!=="WhileStatement" ||
           tag(arm)!=="Block" || creator.parent?.parent!==arm ||
           tag(n.left)!=="ElementAccessExpression" || tag(n.left.expression)!=="Identifier" ||
           tag(n.left.argumentExpression)!=="Identifier" ||
           spell(n.left.argumentExpression)!==cursor(loop)) return;
        const key=branch.pos+":"+spell(n.left);
        if(!seen.has(key)) seen.set(key,[]);
        const writers=seen.get(key);
        writers.push([site,arm]);
        if(writers.length===2 && writers.some(x=>x[1]===branch.thenStatement) &&
           writers.some(x=>x[1]===branch.elseStatement)) pairs.push(writers.map(x=>x[0]));
    }
    return {record,pairs};
}
