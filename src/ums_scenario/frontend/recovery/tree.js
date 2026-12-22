function umsTree(text, full) {
    const file = new sdk_parser.Parser().parseFile('input.galaxy', text);
    const functions = [], calls = [], nodes = [], triggers = [];
    const spell = node => text.slice(node.pos, node.end).trim();
    function visit(n, parent, owner) {
        const kind = sdk_utils.getKindName(n.kind);
        if (kind === 'FunctionDeclaration' && n.body && n.name) {
            owner = functions.length;
            functions.push([n.name.pos, n.body.end, spell(n.name)]);
        }
        if (kind === 'CallExpression' && n.expression && n.arguments.length) {
            const name = spell(n.expression);
            if (name === 'TriggerCreate' || name.startsWith('TriggerAddEvent')) {
                const target = n.arguments[0];
                const parentNode = n.parent;
                const handle = name !== 'TriggerCreate' ? target :
                    parentNode?.right === n ? parentNode.left :
                    parentNode?.initializer === n ? parentNode.name : null;
                const callback = name === 'TriggerCreate' && sdk_utils.getKindName(target.kind) === 'StringLiteral'
                    ? spell(target).slice(1,-1) : null;
                triggers.push({owner, name, line:n.line+1, handle:handle ? spell(handle) : null,
                    callback, args:n.arguments.map(spell)});
            }
        }
        if (kind === 'CallExpression' && n.expression && owner >= 0) {
            calls.push([n.expression.pos, n.end, owner, spell(n.expression), n.arguments.length]);
        }
        if (full) {
            const id = nodes.length;
            nodes.push([n.pos, n.end, parent, kind, owner, n.line + 1]);
            parent = id;
        }
        sdk_utils.forEachChild(n, c => { visit(c, parent, owner); });
    }
    visit(file, -1, -1);
    const errors = [...file.parseDiagnostics, ...file.additionalSyntacticDiagnostics]
        .map(d => String(d.messageText ?? d.message));
    return JSON.stringify({functions, calls, nodes, triggers, errors});
}
