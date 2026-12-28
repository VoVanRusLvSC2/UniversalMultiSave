// A local rectangle can outlive its stack through one event. Use the actual
// registered shape, never replay the author's coordinate expressions.
function umsLocalListeners(source) {
    const file=umsAnalysisFile("local-listeners.galaxy",source);
    if(file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return "[]";
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const word=n=>n?source.slice(n.pos,n.end).trim():"";
    const unwrap=n=>tag(n)==="ParenthesizedExpression"?unwrap(n.expression):n;
    const call=n=>tag(n)==="CallExpression" && word(n.expression);
    const assign=n=>tag(n)==="BinaryExpression" && word(n.operatorToken)==="=";
    const refs=new Map(), stack=[file], found=[];
    const global=umsStartupSymbols(file,tag,word).globals;
    const reserved=new Set(["RegionRect","TriggerAddEventUnitRegion","EventUnitRegion",
        "TriggerCreate","TriggerDestroy","RegionGetCenter"]);
    // Index only names that can reach a registration. Most includes have
    // no such block and need no walk over all identifier references.
    const candidates=[];
    for(const fn of file.statements) {
        if(tag(fn)!=="FunctionDeclaration" || !fn.body) continue;
        for(const branch of fn.body.statements) {
            if(tag(branch)!=="IfStatement" || branch.elseStatement) continue;
            const test=unwrap(branch.expression), block=branch.thenStatement;
            if(tag(test)!=="BinaryExpression" || word(test.operatorToken)!=="==" ||
               tag(test.left)!=="Identifier" || tag(test.right)!=="TrueKeyword" ||
               tag(block)!=="Block" || block.statements.length!==3 ||
               block.statements.some(n=>tag(n)!=="ExpressionStatement")) continue;
            const [set,op,clear]=block.statements.map(n=>n.expression);
            if(!assign(set) || tag(set.left)!=="Identifier" || call(set.right)!=="RegionRect" ||
               set.right.arguments.length!==4 || call(op)!=="TriggerAddEventUnitRegion" ||
               op.arguments.length!==4 || !assign(clear) || word(clear.left)!==word(test.left) ||
               tag(clear.right)!=="FalseKeyword") continue;
            const [target,filter,area,enter]=op.arguments;
            if(tag(target)!=="Identifier" || tag(filter)!=="NullKeyword" ||
               word(area)!==word(set.left) || !["TrueKeyword","FalseKeyword"].includes(tag(enter))) continue;
            const guard=word(test.left);
            refs.set(guard,[]);
            refs.set(word(area),[]);
            candidates.push({fn,branch,test,set,op,clear,target,area,enter,guard});
        }
    }
    if(!candidates.length) return "[]";
    while(stack.length) {
        const node=stack.pop();
        sdk_utils.forEachChild(node,c=>{stack.push(c);});
        if(tag(node)==="FunctionDeclaration" && reserved.has(word(node.name))) return "[]";
        if(tag(node)==="Identifier") {
            refs.get(word(node))?.push(node);
        }
        if(call(node)==="EventUnitRegion") {
            const c=node.parent;
            if(tag(c)==="BinaryExpression" && ["==","!="].includes(word(c.operatorToken))) continue;
            if(call(c)!=="RegionGetCenter" || c.arguments.length!==1) return "[]";
        }
    }
    for(const {fn,branch,test,set,op,clear,target,area,enter,guard} of candidates) {
        const locals=refs.get(word(area)).filter(n=>n.pos>=fn.pos && n.end<=fn.end && n!==area && n!==set.left);
        const decl=locals[0]?.parent;
        if(locals.length!==1 || tag(decl)!=="VariableDeclaration" || decl.name!==locals[0] ||
           word(decl.type)!=="region" || decl.initializer || decl.parent!==fn.body || decl.pos>branch.pos) continue;
        const rest=refs.get(guard).filter(n=>n!==test.left && n!==clear.left);
        const declaration=rest.find(n=>tag(n.parent)==="VariableDeclaration" && n.parent.parent===file &&
            n.parent.name===n && word(n.parent.type)==="bool" && !n.parent.initializer);
        const init=rest.find(n=>assign(n.parent) && n.parent.left===n &&
            tag(n.parent.right)==="TrueKeyword" && tag(n.parent.parent)==="ExpressionStatement" &&
            tag(n.parent.parent.parent.parent)==="FunctionDeclaration" &&
            word(n.parent.parent.parent.parent.name)===global);
        if(!declaration || !init || rest.length!==2) continue;
        found.push([guard,word(target),word(area),word(enter),op.parent.pos,op.parent.end]);
    }
    return JSON.stringify(found);
}
