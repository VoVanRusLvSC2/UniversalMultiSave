// A shape may be extended many times by one source statement. A second
// subscription at that site still has to be replayed, even for equal bounds.
function umsUnionListeners(source, paths) {
    const file=umsAnalysisFile("union.galaxy",source);
    if(file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return "[]";
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const word=n=>n?source.slice(n.pos,n.end).trim():"";
    const call=n=>tag(n)==="CallExpression" && word(n.expression);
    const wanted=new Set(JSON.parse(paths)), stack=[file], matches=new Map(), unsafe=new Set();
    const byRoot=new Map();
    for(const path of wanted) {
        const root=path.split(".")[0];
        if(!byRoot.has(root)) byRoot.set(root,[]);
        byRoot.get(root).push(path);
    }
    const reserved=new Set(["EventUnitRegion","RegionGetCenter","RegionRect","RegionCircle","Point","RegionAddRegion","TriggerAddEventUnitRegion"]);
    while(stack.length) {
        const node=stack.pop();
        sdk_utils.forEachChild(node,c=>{stack.push(c);});
        if(tag(node)==="FunctionDeclaration" && reserved.has(word(node.name))) return "[]";
        if(["ParameterDeclaration","VariableDeclaration"].includes(tag(node)) && node.parent!==file)
            for(const path of byRoot.get(word(node.name)) || []) unsafe.add(path);
        if(!call(node)) continue;
        // An event can leak the same object without reading the global.
        if(call(node)==="EventUnitRegion") {
            const consumer=node.parent;
            if(tag(consumer)==="BinaryExpression" && ["==","!="].includes(word(consumer.operatorToken))) continue;
            if(call(consumer)==="RegionGetCenter" && consumer.arguments.length===1) continue;
            return "[]";
        }
        if(call(node)==="RegionRandomPoint") unsafe.add(word(node.arguments[0]));
        if(call(node)!=="RegionAddRegion") continue;
        const key=word(node.arguments[0]);
        if(!wanted.has(key)) continue;
        const stmt=node.parent, rows=stmt.parent?.statements;
        const next=rows?.[rows.indexOf(stmt)+1], op=next?.expression;
        const extra=umsUnionOperand(node.arguments[1],tag,word);
        if(matches.has(key) || !extra || tag(stmt)!=="ExpressionStatement" ||
           tag(next)!=="ExpressionStatement" || call(op)!=="TriggerAddEventUnitRegion" ||
           op.arguments.length!==4 || tag(op.arguments[0])!=="Identifier" ||
           word(op.arguments[1])!=="null" || word(op.arguments[2])!==key ||
           !["TrueKeyword","FalseKeyword"].includes(tag(op.arguments[3]))) {
            unsafe.add(key);
            continue;
        }
        matches.set(key,[key,extra[0],word(op.arguments[0]),word(op.arguments[3]),next.pos,next.end]);
    }
    return JSON.stringify([...matches.values()].filter(row=>!unsafe.has(row[0])));
}
