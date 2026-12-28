// Only direct, unshadowed scalar assignments admitted by privateShapes.
// The realized region is retained without evaluating coordinates twice.
function umsRectangleSites(source, name) {
    const file=new sdk_parser.Parser().parseFile("rectangle-sites.galaxy",source);
    if(file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return "[]";
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const text=n=>source.slice(n.pos,n.end).trim();
    const stack=[file], sites=[];
    while(stack.length) {
        const node=stack.pop();
        sdk_utils.forEachChild(node,c=>{stack.push(c);});
        if(["VariableDeclaration","ParameterDeclaration"].includes(tag(node)) &&
           node.parent!==file && text(node.name)===name) return "[]";
        if(tag(node)!=="BinaryExpression" || tag(node.parent)!=="ExpressionStatement" ||
           text(node.operatorToken)!=="=" || tag(node.left)!=="Identifier" || text(node.left)!==name)
            continue;
        const rhs=node.right;
        if(tag(rhs)!=="CallExpression" || rhs.arguments.length!==4 ||
           !["RegionRect","UMSR47_RegionRect"].includes(text(rhs.expression))) continue;
        sites.push([rhs.expression.pos,rhs.end]);
    }
    return JSON.stringify(sites);
}
