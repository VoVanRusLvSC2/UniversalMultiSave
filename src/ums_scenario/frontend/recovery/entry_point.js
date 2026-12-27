// Before instrumentation only the insertion points matter. Leave project
// binding and ownership analysis to the compiler on the instrumented source.
function umsEntryPoint(source) {
    const file = new sdk_parser.Parser().parseFile("entry.galaxy", source);
    if (file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return null;
    const matches = file.statements.filter(node =>
        sdk_utils.getKindName(node.kind) === "FunctionDeclaration" && node.body && node.name &&
        source.slice(node.name.pos, node.name.end).trim() === "InitMap");
    if (matches.length !== 1) return null;
    const fn = matches[0];
    return JSON.stringify([fn.type.pos, fn.body.pos, fn.body.end]);
}
