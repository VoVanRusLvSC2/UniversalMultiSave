// Instrumentation of generated workers needs syntax positions only. Do not
// recompute dispatch targets, liveness and state inventories for this pass.
function umsCallSites(text, names, excludeLocal=false) {
    const file = umsAnalysisFile("calls.galaxy", text);
    if (file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return "null";
    const wanted = names===null ? null : new Set(JSON.parse(names)), sites = [], stack = [file];
    const defined = new Set();
    if (excludeLocal || !wanted) {
        for (const n of file.statements) {
            if (n.name && sdk_utils.getKindName(n.kind)==="FunctionDeclaration" && n.body)
                defined.add(text.slice(n.name.pos,n.name.end).trim());
        }
    }
    while (stack.length) {
        const node = stack.pop();
        if (sdk_utils.getKindName(node.kind) === "CallExpression" &&
            sdk_utils.getKindName(node.expression.kind) === "Identifier") {
            const id = node.expression, name = text.slice(id.pos,id.end).trim();
            if (!wanted || (wanted.has(name) && !defined.has(name))) sites.push([id.pos,id.end,name]);
        }
        sdk_utils.forEachChild(node, child => {stack.push(child);});
    }
    return JSON.stringify(wanted ? sites : [[...defined],sites]);
}
