// Gather typed declaration and allocation facts from the same parsed project.
// No map functions are evaluated. Never infer ownership from a field's label.
function umsState(file, text) {
    const tag = n => n && sdk_utils.getKindName(n.kind);
    const spell = n => text.slice(n.pos,n.end).trim();
    const globals = [], aliases = [], records = [], locals = Object.create(null);
    function declaration(n) {
        let t = n.type;
        const dims = [];
        while (tag(t)==="ArrayType") {
            dims.unshift(spell(t.size));
            t = t.elementType;
        }
        return [spell(n.name),spell(t),dims,n.line+1];
    }
    for (const n of file.statements) {
        switch (tag(n)) {
            case "TypedefDeclaration": aliases.push(declaration(n)); break;
            case "StructDeclaration": records.push([spell(n.name),n.members.map(declaration)]); break;
            case "VariableDeclaration":
                if (!n.modifiers?.some(m=>tag(m)==="ConstKeyword")) globals.push(declaration(n));
                break;
            case "FunctionDeclaration":
                for (const v of [...n.parameters,...(n.body?.statements || [])]) {
                    if (tag(v)!=="ParameterDeclaration" && tag(v)!=="VariableDeclaration") continue;
                    const [,type]=declaration(v);
                    locals[type]=(locals[type] || 0)+1;
                }
        }
    }
    const literalHandles = umsLiteralHandles(file,text,globals);
    return {globals,aliases,records,locals,literalHandles,dispatch:umsDispatch(file,text,globals),unitHandles:umsUnitHandles(file,text,globals)};
}
