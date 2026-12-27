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
        return groupCursor(loop, "PlayerGroupActive", loops);
    }
    const allPlayers=new WeakMap();
    function broadcast(loop) {
        return cursor(loop) || groupCursor(loop, "PlayerGroupAll", allPlayers);
    }
    function groupCursor(loop, source, cache) {
        if(cache.has(loop)) return cache.get(loop);
        cache.set(loop,null);
        const outer=loop.parent?.statements, at=outer?.indexOf(loop);
        const list=loop.statement?.statements || loop.body?.statements;
        if(!(at>=2) || !list || list.length<3 || tag(loop.expression)!=="TrueKeyword" ||
           tag(loop.parent.parent)!=="FunctionDeclaration") return null;
        const group=assigns(outer[at-2]), seat=assigns(outer[at-1]);
        if(!group || !seat || group===seat || !native(outer[at-2].expression.right,source,0) ||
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
        cache.set(loop,seat);
        return seat;
    }
    // A counted loop has the same one-publication property as the
    // player iterator when a local index advances by a constant unit step.
    function counted(loop) {
        if(loops.has(loop)) return loops.get(loop);
        loops.set(loop,null);
        const outer=loop.parent?.statements, at=outer?.indexOf(loop);
        if(!(at>0) || tag(loop.parent.parent)!=="FunctionDeclaration" ||
           loop.initializer || !loop.condition || !loop.incrementor) return null;
        const id=assigns(outer[at-1]), step=loop.incrementor;
        if(!id || tag(step)!=="BinaryExpression" || spell(step.operatorToken)!=="+=" ||
           spell(step.left)!==id || tag(outer[at-1].expression.right)!=="NumericLiteral") return null;
        const local=name=>outer.filter(s=>tag(s)==="VariableDeclaration" &&
            spell(s.name)===name && spell(s.type)==="int");
        if(local(id).length!==1) return null;
        if(spell(step.right)!=="1") {
            const delta=local(spell(step.right));
            if(delta.length!==1 || !delta[0].modifiers?.some(t=>tag(t)==="ConstKeyword") ||
               !delta[0].initializer || spell(delta[0].initializer)!=="1") return null;
        }
        const work=[loop.condition,loop.statement];
        while(work.length) {
            const node=work.pop();
            if(tag(node)==="Identifier" && spell(node)===id) {
                const p=node.parent;
                if(tag(p)==="VariableDeclaration" || tag(p)==="ParameterDeclaration" ||
                   (tag(p)==="BinaryExpression" && p.left===node &&
                    /^(?:=|[+*/%&|^-]=|<<=|>>=)$/.test(spell(p.operatorToken))) ||
                   ["PrefixUnaryExpression","PostfixUnaryExpression"].includes(tag(p))) return null;
            }
            sdk_utils.forEachChild(node,c=>{work.push(c);});
        }
        loops.set(loop,id);
        return id;
    }
    function record(site,n,creator) {
        const arm=n.parent?.parent, branch=arm?.parent, loop=branch?.parent?.parent;
        if(tag(branch)!=="IfStatement" || !["WhileStatement","ForStatement"].includes(tag(loop)) ||
           tag(arm)!=="Block" || creator.parent?.parent!==arm ||
           tag(n.left)!=="ElementAccessExpression" ||
           tag(n.left.argumentExpression)!=="Identifier" ||
           spell(n.left.argumentExpression)!==(tag(loop)==="ForStatement"?counted(loop):cursor(loop))) return;
        let root=n.left.expression;
        while(tag(root)==="PropertyAccessExpression") root=root.expression;
        if(tag(root)!=="Identifier") return;
        const key=branch.pos+":"+spell(n.left);
        if(!seen.has(key)) seen.set(key,[]);
        const writers=seen.get(key);
        writers.push([site,arm]);
        if(writers.length===2 && writers.some(x=>x[1]===branch.thenStatement) &&
           writers.some(x=>x[1]===branch.elseStatement)) pairs.push(writers.map(x=>x[0]));
    }
    return {record,pairs,cursor,broadcast};
}
