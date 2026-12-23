// A single read-only syntax tree for adjacent semantic queries in the same VM.
// Queries return facts, never nodes. Do not bind symbols or annotate this tree.
// Project binding and generated worker verification use independent parsers.
let umsQuerySource=null;
let umsQueryTree=null;
function umsAnalysisFile(label,text) {
    if (umsQuerySource===text) return umsQueryTree;
    // Release the prior graph before another large parse. Small snippets and
    // unusually large maps should not retain an AST between calls.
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
