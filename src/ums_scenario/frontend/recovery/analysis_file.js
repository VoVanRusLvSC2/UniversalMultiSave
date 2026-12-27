// A single read-only syntax tree for adjacent semantic queries in the same VM.
// Queries return facts, never nodes. Do not bind symbols or annotate this tree.
// Project binding and generated worker verification use independent parsers.
let umsQuerySource=null;
let umsQueryTree=null;
function umsAnalysisFile(label,text) {
    if (umsQuerySource===text) return umsQueryTree;
    // A one-off expression between two map queries must not evict the
    // expensive map tree. Snippets themselves are never retained.
    if (text.length<8192) return new sdk_parser.Parser().parseFile(label,text);
    // Drop the prior graph before parsing another large source.
    umsQueryTree=null;
    umsQuerySource=null;
    const file=new sdk_parser.Parser().parseFile(label,text);
    if (text.length>=8192 && text.length<=2621440 &&
        !file.parseDiagnostics.length && !file.additionalSyntacticDiagnostics.length) {
        umsQueryTree=file;
        umsQuerySource=text;
    }
    return file;
}

// Rewritten registration batches only need the functions shadowing SDK
// names. Reuse this same read-only tree for the subsequent listener proof.
function umsDefinedFunctions(text) {
    const file=umsAnalysisFile("source.galaxy",text);
    if (file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length)
        return null;
    const names=new Set();
    umsEveryNode(file,n=>{
        if (n.kind===sdk_types.SyntaxKind.FunctionDeclaration && n.body && n.name)
            names.add(text.slice(n.name.pos,n.name.end).trim());
        return true;
    });
    return JSON.stringify([...names]);
}
